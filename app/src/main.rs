#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

const NO_WINDOW: u32 = 0x0800_0000; // CREATE_NO_WINDOW: no console flash from Explorer
const VW: usize = 640; // preview/playback frame size
const VH: usize = 360;
const TW: usize = 160; // filmstrip thumb size
const TH: usize = 90;
const THUMBS: usize = 16;
// per-extension keys: SystemFileAssociations\video (PerceivedType) is ignored when an AppX app owns the type
const EXTS: [&str; 9] = ["mp4", "mkv", "mov", "avi", "webm", "m4v", "wmv", "flv", "ts"];
fn key(ext: &str) -> String {
    format!(r"HKCU\Software\Classes\SystemFileAssociations\{ext}\shell\TrimVideo")
}

/// Korean when the user's preferred language is Korean, English otherwise. TRIMMER_LANG=ko|en overrides.
fn ko() -> bool {
    static KO: OnceLock<bool> = OnceLock::new();
    *KO.get_or_init(|| match std::env::var("TRIMMER_LANG").as_deref() {
        Ok("ko") => true,
        Ok("en") => false,
        _ => prefers_korean(),
    })
}

/// first language in Settings > Time & language > Language order (what the user picked), else the display language
fn prefers_korean() -> bool {
    use windows::System::UserProfile::GlobalizationPreferences;
    GlobalizationPreferences::Languages()
        .and_then(|l| l.GetAt(0))
        .map(|s| String::from_utf16_lossy(&s).to_ascii_lowercase().starts_with("ko"))
        .unwrap_or_else(|_| (unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff) == 0x12)
}

fn tr(ko_s: &'static str, en: &'static str) -> &'static str {
    if ko() { ko_s } else { en }
}

fn cmd(exe: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(exe);
    c.creation_flags(NO_WINDOW);
    c
}

/// ffmpeg / ffprobe / ffplay: bundled next to trimmer.exe first, then PATH
fn tool(name: &str) -> PathBuf {
    std::env::current_exe().ok()
        .and_then(|p| Some(p.parent()?.join(format!("{name}.exe"))))
        .filter(|p| p.exists())
        .unwrap_or_else(|| name.into())
}

fn no_ffmpeg() -> String {
    tr("ffmpeg를 찾을 수 없습니다. 앱을 다시 설치해 주세요.", "ffmpeg was not found. Please reinstall the app.").into()
}

// ---------- ffmpeg helpers ----------

struct Info {
    dur: f64,
    w: u32,
    h: u32,
    bit_rate: u64,
}

fn probe(p: &Path) -> Result<Info, String> {
    let o = cmd(tool("ffprobe"))
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "format=duration,bit_rate:stream=width,height", "-of", "default=nw=1"])
        .arg(p)
        .output()
        .map_err(|_| no_ffmpeg())?;
    let s = String::from_utf8_lossy(&o.stdout);
    let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string());
    let dur = get("duration=").and_then(|v| v.parse().ok()).ok_or(tr("영상 정보를 읽지 못했습니다.", "Could not read the video."))?;
    let n = |k| get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    Ok(Info { dur, w: n("width=") as u32, h: n("height=") as u32, bit_rate: n("bit_rate=") })
}

/// -ss before -i = fast seek; then -t (duration), NOT -to (timestamps reset after input seek).
/// Accurate mode uses only LGPL-safe encoders: Windows Media Foundation H.264/AAC, VP9/Opus for webm.
fn trim_args(input: &Path, start: f64, end: f64, accurate: bool, bit_rate: u64, out: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = ["-y", "-v", "error", "-ss", &format!("{start:.3}")].map(Into::into).into();
    a.push("-i".into());
    a.push(input.into());
    a.push("-t".into());
    a.push(format!("{:.3}", end - start).into());
    let webm = out.extension().is_some_and(|e| e.eq_ignore_ascii_case("webm"));
    let br = if bit_rate > 0 { bit_rate } else { 8_000_000 }.to_string();
    let codec: Vec<&str> = match (accurate, webm) {
        (false, _) => vec!["-c", "copy", "-avoid_negative_ts", "make_zero"],
        (true, true) => vec!["-c:v", "libvpx-vp9", "-b:v", "0", "-crf", "32", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-c:a", "libopus"],
        (true, false) => vec!["-c:v", "h264_mf", "-b:v", &br, "-pix_fmt", "nv12", "-c:a", "aac_mf", "-b:a", "192k"],
    };
    a.extend(codec.into_iter().map(Into::into));
    a.push(out.into());
    a
}

fn sibling(input: &Path, suffix: &str) -> PathBuf {
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let ext = input.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    input.with_file_name(format!("{stem}{suffix}{ext}"))
}

/// name_trim.ext, or name_trim (2).ext ... if taken: never overwrite an earlier result
fn free_name(input: &Path) -> PathBuf {
    let mut p = sibling(input, "_trim");
    let mut n = 2;
    while p.exists() {
        p = sibling(input, &format!("_trim ({n})"));
        n += 1;
    }
    p
}

fn trim(input: &Path, start: f64, end: f64, accurate: bool, overwrite: bool) -> Result<PathBuf, String> {
    if !(end > start) {
        return Err(tr("끝 시간이 시작 시간보다 커야 합니다.", "The end must be after the start.").into());
    }
    let out = if overwrite { sibling(input, ".trimtmp") } else { free_name(input) };
    let bit_rate = if accurate { probe(input).map(|i| i.bit_rate).unwrap_or(0) } else { 0 };
    let o = cmd(tool("ffmpeg")).args(trim_args(input, start, end, accurate, bit_rate, &out)).output()
        .map_err(|_| no_ffmpeg())?;
    let ok = o.status.success() && std::fs::metadata(&out).map(|m| m.len() > 0).unwrap_or(false);
    if !ok {
        let _ = std::fs::remove_file(&out);
        return Err(format!("{}: {}", tr("ffmpeg 오류", "ffmpeg error"), String::from_utf8_lossy(&o.stderr).trim()));
    }
    if overwrite {
        // original replaced only after the new file exists and is non-empty
        std::fs::rename(&out, input).map_err(|e| format!("{}: {e}", tr("원본 파일을 교체하지 못했습니다", "Could not replace the original")))?;
        return Ok(input.to_path_buf());
    }
    Ok(out)
}

fn fit_vf(w: usize, h: usize) -> String {
    format!("scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2")
}

fn grab_frame(p: &Path, t: f64, w: usize, h: usize) -> Option<egui::ColorImage> {
    let o = cmd(tool("ffmpeg"))
        .args(["-v", "error", "-ss", &format!("{t:.3}"), "-i"]).arg(p)
        .args(["-frames:v", "1", "-vf", &fit_vf(w, h), "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .output().ok()?;
    (o.stdout.len() == w * h * 4).then(|| egui::ColorImage::from_rgba_unmultiplied([w, h], &o.stdout))
}

// ---------- playback: ffmpeg streams raw frames at native rate (-re), ffplay plays audio ----------

struct Play {
    video: Child,
    audio: Option<Child>,
    rx: Receiver<egui::ColorImage>,
    t0: f64,
    began: Instant,
}

impl Play {
    fn start(p: &Path, t0: f64, len: f64, ctx: egui::Context) -> Option<Play> {
        let (ss, tt) = (format!("{t0:.3}"), format!("{len:.3}"));
        let mut video = cmd(tool("ffmpeg"))
            .args(["-v", "error", "-re", "-ss", &ss, "-t", &tt, "-i"]).arg(p)
            .args(["-an", "-vf", &fit_vf(VW, VH), "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        // ponytail: audio is a separate ffplay process, A/V drift ~tens of ms; one decoder + cpal if it ever matters
        let audio = cmd(tool("ffplay"))
            .args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-ss", &ss, "-t", &tt]).arg(p)
            .stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
        let mut out = video.stdout.take()?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = vec![0u8; VW * VH * 4];
            while out.read_exact(&mut buf).is_ok() {
                if tx.send(egui::ColorImage::from_rgba_unmultiplied([VW, VH], &buf)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Some(Play { video, audio, rx, t0, began: Instant::now() })
    }
    fn now(&self) -> f64 {
        self.t0 + self.began.elapsed().as_secs_f64()
    }
}

impl Drop for Play {
    fn drop(&mut self) {
        // kill the whole tree: ffmpeg/ffplay may be launcher shims (e.g. Chocolatey) whose real
        // process outlives Child::kill and keeps playing audio
        for c in std::iter::once(&mut self.video).chain(self.audio.as_mut()) {
            let _ = cmd("taskkill").args(["/T", "/F", "/PID", &c.id().to_string()]).output();
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

// ---------- install: classic right-click entries pointing at this exe, wherever it lives ----------

fn reg(args: &[&str]) -> bool {
    cmd("reg").args(args).status().map(|s| s.success()).unwrap_or(false)
}

fn install() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_string_lossy();
    let command = format!("\"{exe}\" \"%1\"");
    reg(&["delete", &key("video"), "/f"]); // stale key from older versions
    let ok = EXTS.iter().all(|e| {
        let k = key(&format!(".{e}"));
        reg(&["add", &k, "/ve", "/d", tr("영상 자르기", "Trim video"), "/f"])
            && reg(&["add", &k, "/v", "Icon", "/d", &exe, "/f"])
            && reg(&["add", &format!(r"{k}\command"), "/ve", "/d", &command, "/f"])
    });
    if ok { Ok(format!("installed: {exe}")) } else { Err("registry write failed".into()) }
}

/// exe that the classic .mp4 entry currently launches (read via the registry API: non-ASCII user paths stay intact)
fn registered_exe() -> Option<String> {
    use windows::Win32::System::Registry::*;
    let sub = windows::core::HSTRING::from(r"Software\Classes\SystemFileAssociations\.mp4\shell\TrimVideo\command");
    let mut buf = [0u16; 2048];
    let mut len = (buf.len() * 2) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &sub, None, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}

fn msgbox(text: &str, ask: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let style = if ask { MB_YESNO | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    let (t, c) = (windows::core::HSTRING::from(text), windows::core::HSTRING::from(tr("영상 자르기", "Video Trimmer")));
    unsafe { MessageBoxW(None, &t, &c, style) == IDYES }
}

/// no file given: explain how to use it, offer to add the right-click entry if it isn't pointing here
fn welcome() {
    let me = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let how = tr(
        "영상 파일을 우클릭하고 '영상 자르기'를 선택하세요.\n(Windows 11에서는 이 항목이 '추가 옵션 표시' 안에 있습니다.)",
        "Right-click a video file and choose 'Trim video'.\n(On Windows 11 it is under 'Show more options'.)",
    );
    if registered_exe().is_some_and(|r| r.contains(&me)) {
        msgbox(how, false);
    } else if msgbox(tr("영상 파일의 우클릭 메뉴에 '영상 자르기' 항목을 추가할까요?", "Add 'Trim video' to the right-click menu for video files?"), true) {
        match install() {
            Ok(_) => msgbox(how, false),
            Err(e) => msgbox(&e, false),
        };
    }
}
fn uninstall() {
    reg(&["delete", &key("video"), "/f"]);
    for e in EXTS {
        reg(&["delete", &key(&format!(".{e}")), "/f"]);
    }
}

// ---------- UI (Fluent Design, dark) ----------

const fn wa(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a) // white at alpha a (premultiplied)
}
const fn ba(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(0, 0, 0, a)
}
const BASE: Color32 = Color32::from_rgb(32, 32, 32); // Mica fallback (SolidBackgroundFillColorBase)
const TEXT1: Color32 = Color32::WHITE;
const TEXT2: Color32 = wa(200); // TextFillColorSecondary
const TEXT3: Color32 = wa(139); // TextFillColorTertiary
const CARD: Color32 = wa(13); // CardBackgroundFillColorDefault
const CARD_STROKE: Color32 = wa(15);
const LAYER: Color32 = wa(8); // LayerFillColorDefault (side pane)
const VIDEO_BG: Color32 = Color32::from_rgb(12, 12, 12);

// Segoe Fluent Icons
const I_PLAY: &str = "\u{E768}";
const I_PAUSE: &str = "\u{E769}";
const I_BACK10: &str = "\u{ED3C}";
const I_FWD30: &str = "\u{ED3D}";
const I_CUT: &str = "\u{E8C6}";
const I_FOLDER: &str = "\u{ED25}";
const I_CROP: &str = "\u{E7A8}";
const I_SAVE: &str = "\u{E74E}";
const I_OK: &str = "\u{E73E}";
const I_ERR: &str = "\u{EA39}";

static ACCENT: std::sync::OnceLock<Color32> = std::sync::OnceLock::new();
fn accent() -> Color32 {
    *ACCENT.get_or_init(|| {
        use windows::UI::ViewManagement::{UIColorType, UISettings};
        UISettings::new()
            .and_then(|s| s.GetColorValue(UIColorType::AccentLight2))
            .map(|c| Color32::from_rgb(c.R, c.G, c.B))
            .unwrap_or(Color32::from_rgb(0x60, 0xCD, 0xFF))
    })
}

fn icons(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("icons".into()))
}
fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}
fn txt(s: impl Into<String>, size: f32, c: Color32) -> egui::RichText {
    egui::RichText::new(s).size(size).color(c)
}
fn strong(s: impl Into<String>, size: f32, c: Color32) -> egui::RichText {
    egui::RichText::new(s).font(semibold(size)).color(c)
}
fn ic(s: &str, size: f32, c: Color32) -> egui::RichText {
    egui::RichText::new(s).font(icons(size)).color(c)
}
/// icon + label in one button (two fonts → LayoutJob)
fn icon_label(icon: &str, label: &str, c: Color32) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::default();
    let fmt = |font| egui::TextFormat { font_id: font, color: c, valign: egui::Align::Center, ..Default::default() };
    j.append(icon, 0.0, fmt(icons(15.0)));
    j.append(label, 10.0, fmt(semibold(14.0)));
    j
}

fn fmt_t(s: f64) -> String {
    let s = s.max(0.0);
    format!("{:02}:{:05.2}", (s / 60.0) as u32, s % 60.0)
}

/// Fluent ToggleSwitch: 40x20 pill, knob grows on hover
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(40.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    let off_bg = if resp.hovered() { wa(15) } else { ba(26) };
    p.rect_filled(rect, CornerRadius::same(10), off_bg.lerp_to_gamma(accent(), t));
    if t < 1.0 {
        p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, TEXT2.gamma_multiply(1.0 - t)), StrokeKind::Inside);
    }
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    let r = if resp.hovered() { 7.0 } else { 6.0 };
    p.circle_filled(Pos2::new(x, rect.center().y), r, TEXT2.lerp_to_gamma(Color32::BLACK, t));
    resp
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0, CARD_STROKE)).corner_radius(8).inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Win11 Settings-style row: icon, title, description, toggle on the right
fn setting_row(ui: &mut egui::Ui, icon: &str, title: &str, desc: &str, on: &mut bool) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(ic(icon, 16.0, TEXT1));
            ui.add_space(10.0);
            // toggle first (right-aligned) so the text wraps in whatever width is left
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                toggle(ui, on);
                ui.label(txt(if *on { tr("켬", "On") } else { tr("끔", "Off") }, 14.0, TEXT1));
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(txt(title, 14.0, TEXT1));
                    ui.add(egui::Label::new(txt(desc, 12.0, TEXT2)).wrap());
                });
            });
        });
    });
}

/// Fluent InfoBar (success / error)
fn info_bar(ui: &mut egui::Ui, ok: bool, msg: &str) {
    let (bg, icon, ic_col) = if ok {
        (Color32::from_rgb(0x39, 0x3D, 0x1B), I_OK, Color32::from_rgb(0x6C, 0xCB, 0x5F))
    } else {
        (Color32::from_rgb(0x44, 0x27, 0x26), I_ERR, Color32::from_rgb(0xFF, 0x99, 0xA4))
    };
    egui::Frame::new().fill(bg).stroke(Stroke::new(1.0, ba(26))).corner_radius(4).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(ic(icon, 16.0, ic_col));
            ui.add(egui::Label::new(txt(msg, 13.0, TEXT1)).wrap());
        });
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Start,
    End,
    Head,
}

struct App {
    path: PathBuf,
    info: Info,
    size_mb: f64,
    start: f64,
    end: f64,
    head: f64,
    accurate: bool,
    overwrite: bool,
    mica: bool,
    frame: Option<egui::TextureHandle>,
    thumbs: Vec<Option<egui::TextureHandle>>,
    thumb_rx: Receiver<(usize, egui::ColorImage)>,
    seek_tx: Sender<f64>,
    seek_rx: Receiver<egui::ColorImage>,
    play: Option<Play>,
    drag: Option<Drag>,
    result: Option<Result<PathBuf, String>>,
    job: Option<Receiver<Result<PathBuf, String>>>,
}

impl App {
    fn new(ctx: &egui::Context, path: PathBuf, mica: bool) -> App {
        let (info, err) = match probe(&path) {
            Ok(i) => (i, None),
            Err(e) => (Info { dur: 0.0, w: 0, h: 0, bit_rate: 0 }, Some(Err(e))),
        };
        let size_mb = std::fs::metadata(&path).map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);

        // filmstrip: one fast-seek grab per thumb, in parallel
        let (ttx, thumb_rx) = mpsc::channel();
        for i in 0..THUMBS {
            let (tx, p, c) = (ttx.clone(), path.clone(), ctx.clone());
            let t = info.dur * (i as f64 + 0.5) / THUMBS as f64;
            std::thread::spawn(move || {
                if let Some(img) = grab_frame(&p, t, TW, TH) {
                    let _ = tx.send((i, img));
                    c.request_repaint();
                }
            });
        }

        // seek worker: always renders only the latest requested time
        let (seek_tx, req_rx) = mpsc::channel::<f64>();
        let (img_tx, seek_rx) = mpsc::channel();
        let (p, c, dur) = (path.clone(), ctx.clone(), info.dur);
        std::thread::spawn(move || {
            while let Ok(mut t) = req_rx.recv() {
                while let Ok(n) = req_rx.try_recv() {
                    t = n;
                }
                if let Some(img) = grab_frame(&p, t.min(dur - 0.05).max(0.0), VW, VH) {
                    if img_tx.send(img).is_err() {
                        break;
                    }
                    c.request_repaint();
                }
            }
        });
        let _ = seek_tx.send(0.0);

        App {
            result: err,
            end: info.dur,
            path, info, size_mb, start: 0.0, head: 0.0, accurate: false, overwrite: false, mica,
            frame: None, thumbs: (0..THUMBS).map(|_| None).collect(), thumb_rx, seek_tx, seek_rx,
            play: None, drag: None, job: None,
        }
    }

    fn seek(&mut self, t: f64) {
        self.play = None;
        self.head = t.clamp(0.0, self.info.dur);
        let _ = self.seek_tx.send(self.head);
    }

    fn toggle_play(&mut self, ctx: &egui::Context) {
        if self.play.take().is_some() {
            let _ = self.seek_tx.send(self.head);
            return;
        }
        if self.head < self.start || self.head >= self.end - 0.05 {
            self.head = self.start;
        }
        self.play = Play::start(&self.path, self.head, self.end - self.head, ctx.clone());
    }

    fn pump(&mut self, ctx: &egui::Context) {
        while let Ok((i, img)) = self.thumb_rx.try_recv() {
            self.thumbs[i] = Some(ctx.load_texture(format!("t{i}"), img, Default::default()));
        }
        let mut latest = None;
        if let Some(p) = &self.play {
            while let Ok(img) = p.rx.try_recv() {
                latest = Some(img);
            }
            self.head = p.now().min(self.end);
            if self.head >= self.end || p.video_done() {
                self.play = None;
            } else {
                ctx.request_repaint();
            }
        }
        while let Ok(img) = self.seek_rx.try_recv() {
            if self.play.is_none() {
                latest = Some(img);
            }
        }
        if let Some(img) = latest {
            match &mut self.frame {
                Some(t) => t.set(img, Default::default()),
                None => self.frame = Some(ctx.load_texture("frame", img, Default::default())),
            }
        }
        if let Some(rx) = &self.job {
            if let Ok(r) = rx.try_recv() {
                self.result = Some(r);
                self.job = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }

    /// media transport row: time | back10 play fwd30 | selection length
    fn transport(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let row = ui.allocate_space(Vec2::new(ui.available_width(), 48.0)).1;
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        left.label(txt(fmt_t(self.head), 14.0, TEXT1));
        left.label(txt(format!(" / {}", fmt_t(self.info.dur)), 14.0, TEXT3));
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        right.label(strong(fmt_t(self.end - self.start), 14.0, accent()));
        right.label(txt(tr("선택 구간", "Selection"), 14.0, TEXT2));

        // centered buttons, painted by hand so the play button can be a filled accent circle
        let c = row.center();
        let subtle = |ui: &mut egui::Ui, rect: Rect, icon: &str, tip: &str| -> bool {
            let resp = ui.interact(rect, ui.scope_id().with(icon), Sense::click()).on_hover_text(tip);
            let bg = if resp.is_pointer_button_down_on() { wa(10) } else if resp.hovered() { wa(15) } else { Color32::TRANSPARENT };
            ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, icon, icons(18.0), TEXT1);
            resp.clicked()
        };
        if subtle(ui, Rect::from_center_size(c - Vec2::new(60.0, 0.0), Vec2::splat(40.0)), I_BACK10, tr("10초 뒤로", "Back 10 s")) {
            self.seek(self.head - 10.0);
        }
        if subtle(ui, Rect::from_center_size(c + Vec2::new(60.0, 0.0), Vec2::splat(40.0)), I_FWD30, tr("30초 앞으로", "Forward 30 s")) {
            self.seek(self.head + 30.0);
        }
        let pr = Rect::from_center_size(c, Vec2::splat(44.0));
        let resp = ui.interact(pr, ui.scope_id().with("play"), Sense::click()).on_hover_text(tr("재생 / 일시정지 (Space)", "Play / Pause (Space)"));
        let fill = if resp.is_pointer_button_down_on() { accent().gamma_multiply(0.8) } else if resp.hovered() { accent().lerp_to_gamma(Color32::WHITE, 0.1) } else { accent() };
        ui.painter().circle_filled(c, 22.0, fill);
        let icon = if self.play.is_some() { I_PAUSE } else { I_PLAY };
        ui.painter().text(c + Vec2::new(if self.play.is_some() { 0.0 } else { 1.5 }, 0.0), egui::Align2::CENTER_CENTER, icon, icons(18.0), Color32::BLACK);
        if resp.clicked() {
            self.toggle_play(&ctx);
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let dur = self.info.dur.max(0.001);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 112.0), Sense::click_and_drag());
        let ruler = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 30.0));
        let strip = Rect::from_min_max(Pos2::new(rect.left() + 12.0, ruler.bottom() + 10.0), Pos2::new(rect.right() - 12.0, rect.bottom() - 6.0));
        let x_of = |t: f64| strip.left() + (t / dur) as f32 * strip.width();
        let t_of = |x: f32| (((x - strip.left()) / strip.width()) as f64).clamp(0.0, 1.0) * dur;

        // input
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.drag_started() || resp.clicked() {
                let (ds, de) = ((pos.x - x_of(self.start)).abs(), (pos.x - x_of(self.end)).abs());
                self.drag = Some(if pos.y > strip.top() && ds.min(de) < 14.0 {
                    if ds <= de { Drag::Start } else { Drag::End }
                } else {
                    Drag::Head
                });
            }
            let t = t_of(pos.x);
            match self.drag {
                Some(Drag::Start) => { self.start = t.min(self.end - 0.1).max(0.0); self.seek(self.start); }
                Some(Drag::End) => { self.end = t.max(self.start + 0.1).min(dur); self.seek(self.end); }
                Some(Drag::Head) => self.seek(t),
                None => {}
            }
        }
        if resp.drag_stopped() || resp.clicked() {
            self.drag = None;
        }
        if let Some(h) = resp.hover_pos() {
            let near = |t| (h.x - x_of(t)).abs() < 14.0 && h.y > strip.top();
            if near(self.start) || near(self.end) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
        }

        let p = ui.painter_at(rect);
        // ruler: minor tick every `step`, label every 5 ticks
        let step = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0]
            .into_iter().find(|s| strip.width() as f64 / (dur / s) >= 14.0).unwrap_or(600.0);
        let mut i = 0u32;
        while i as f64 * step <= dur + 1e-9 {
            let x = x_of(i as f64 * step);
            let major = i % 5 == 0;
            p.line_segment([Pos2::new(x, ruler.bottom() - if major { 10.0 } else { 5.0 }), Pos2::new(x, ruler.bottom())], Stroke::new(1.0, if major { TEXT3 } else { wa(40) }));
            if major && x < strip.right() - 24.0 {
                let t = i as f64 * step;
                let s = if step < 1.0 { format!("{t:.1}s") } else { format!("{}s", t as u32) };
                p.text(Pos2::new(x + 3.0, ruler.top()), egui::Align2::LEFT_TOP, s, egui::FontId::proportional(12.0), TEXT3);
            }
            i += 1;
        }

        // filmstrip: tile cells of thumb aspect, pick the nearest thumb for each cell
        let cell_w = strip.height() * 16.0 / 9.0;
        let cells = (strip.width() / cell_w).ceil().max(1.0) as usize;
        let cell_w = strip.width() / cells as f32;
        p.rect_filled(strip, CornerRadius::same(4), CARD);
        for c in 0..cells {
            let r = Rect::from_min_size(Pos2::new(strip.left() + c as f32 * cell_w, strip.top()), Vec2::new(cell_w, strip.height()));
            if let Some(Some(t)) = self.thumbs.get(c * THUMBS / cells) {
                let a = (r.width() / r.height()) / (16.0 / 9.0); // center-crop to cell aspect
                let uv = if a < 1.0 {
                    Rect::from_min_max(Pos2::new(0.5 - a / 2.0, 0.0), Pos2::new(0.5 + a / 2.0, 1.0))
                } else {
                    Rect::from_min_max(Pos2::new(0.0, 0.5 - 0.5 / a), Pos2::new(1.0, 0.5 + 0.5 / a))
                };
                p.image(t.id(), r, uv, Color32::WHITE);
            }
        }
        // dim outside selection
        let (xs, xe) = (x_of(self.start), x_of(self.end));
        p.rect_filled(Rect::from_min_max(strip.min, Pos2::new(xs, strip.bottom())), CornerRadius::ZERO, ba(160));
        p.rect_filled(Rect::from_min_max(Pos2::new(xe, strip.top()), strip.max), CornerRadius::ZERO, ba(160));
        // selection frame with grippers (accent, 4px radius)
        let hw = 12.0;
        let sel = Rect::from_min_max(Pos2::new(xs - hw, strip.top() - 3.0), Pos2::new(xe + hw, strip.bottom() + 3.0));
        p.rect_stroke(sel, CornerRadius::same(6), Stroke::new(3.0, accent()), StrokeKind::Inside);
        for (x0, x1, left) in [(sel.left(), xs, true), (xe, sel.right(), false)] {
            let h = Rect::from_min_max(Pos2::new(x0, sel.top()), Pos2::new(x1, sel.bottom()));
            let cr = if left { CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 } } else { CornerRadius { nw: 0, sw: 0, ne: 6, se: 6 } };
            p.rect_filled(h, cr, accent());
            let cx = h.center().x;
            for dx in [-2.0, 2.0] {
                p.line_segment([Pos2::new(cx + dx, h.center().y - 8.0), Pos2::new(cx + dx, h.center().y + 8.0)], Stroke::new(1.5, ba(200)));
            }
        }
        // playhead: Fluent slider thumb (dark ring, accent core) on a white line
        let xh = x_of(self.head);
        p.line_segment([Pos2::new(xh, ruler.bottom() - 2.0), Pos2::new(xh, rect.bottom())], Stroke::new(2.0, TEXT1));
        let k = Pos2::new(xh, ruler.bottom() - 2.0);
        p.circle(k, 9.0, Color32::from_rgb(0x45, 0x45, 0x45), Stroke::new(1.0, wa(24)));
        p.circle_filled(k, if resp.hovered() { 6.0 } else { 5.0 }, accent());
    }

    fn side(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        let section = |ui: &mut egui::Ui, s: &str| {
            ui.add_space(20.0);
            ui.label(strong(s, 14.0, TEXT1));
            ui.add_space(6.0);
        };

        section(ui, tr("클립 정보", "Clip info"));
        let thumb = self.thumbs.iter().flatten().next().map(|t| t.id());
        let name = self.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let rows = [
            (tr("해상도", "Resolution"), format!("{} × {}", self.info.w, self.info.h)),
            (tr("길이", "Duration"), fmt_t(self.info.dur)),
            (tr("크기", "Size"), format!("{:.1} MB", self.size_mb)),
        ];
        card(ui, |ui| {
            if let Some(id) = thumb {
                let w = ui.available_width();
                ui.add(egui::Image::new((id, Vec2::new(w, w * 9.0 / 16.0))).corner_radius(4));
                ui.add_space(8.0);
            }
            ui.add(egui::Label::new(strong(&name, 14.0, TEXT1)).truncate());
            ui.add_space(4.0);
            for (k, v) in &rows {
                ui.horizontal(|ui| {
                    ui.label(txt(*k, 13.0, TEXT2));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(txt(v, 13.0, TEXT1)));
                });
            }
        });

        section(ui, tr("내보내기", "Export"));
        setting_row(ui, I_CROP, tr("정밀 자르기", "Precise cut"), tr("다시 인코딩하여 정확한 프레임에서 자릅니다. 시간이 더 걸립니다.", "Re-encode to cut on the exact frame (slower)"), &mut self.accurate);
        setting_row(ui, I_SAVE, tr("원본 덮어쓰기", "Overwrite original"), tr("끄면 '이름_trim' 파일로 따로 저장합니다.", "Off: save as 'name_trim'"), &mut self.overwrite);

        // bottom: status + buttons
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_space(8.0);
            ui.label(txt(format!("Video Trimmer v{}", env!("CARGO_PKG_VERSION")), 12.0, TEXT3));
            let busy = self.job.is_some();
            let w = ui.available_width();
            let label = if busy { icon_label(I_CUT, tr("처리 중...", "Working..."), Color32::BLACK) } else { icon_label(I_CUT, tr("자르기 적용", "Apply trim"), Color32::BLACK) };
            let apply = egui::Button::new(label).fill(accent()).corner_radius(4).min_size(Vec2::new(w, 36.0));
            if ui.add_enabled(!busy && self.end > self.start, apply).clicked() {
                self.play = None;
                let (tx, rx) = mpsc::channel();
                let (p, s, e, a, o) = (self.path.clone(), self.start, self.end, self.accurate, self.overwrite);
                std::thread::spawn(move || { let _ = tx.send(trim(&p, s, e, a, o)); });
                self.job = Some(rx);
                self.result = None;
            }
            if let Some(Ok(done)) = &self.result {
                let b = egui::Button::new(icon_label(I_FOLDER, tr("폴더에서 보기", "Show in folder"), TEXT1)).min_size(Vec2::new(w, 32.0));
                if ui.add(b).clicked() {
                    let _ = cmd("explorer").raw_arg(format!("/select,\"{}\"", done.display())).spawn();
                }
            }
            match &self.result {
                Some(Ok(p)) => info_bar(ui, true, &format!("{}: {}", tr("저장됨", "Saved"), p.file_name().unwrap_or_default().to_string_lossy())),
                Some(Err(e)) => info_bar(ui, false, e),
                None if busy => {
                    ui.add(egui::ProgressBar::new(0.0).animate(true).desired_height(4.0).fill(accent()));
                }
                None => {}
            }
        });
    }
}

impl Play {
    fn video_done(&self) -> bool {
        // stream ended (sender dropped) → reader thread exited; rx disconnect shows up as Err on try_recv
        matches!(self.rx.try_recv(), Err(mpsc::TryRecvError::Disconnected))
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        if self.mica { [0.0; 4] } else { egui::Rgba::from(BASE).to_array() }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.pump(&ctx);
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.toggle_play(&ctx);
        }
        let base = if self.mica { Color32::TRANSPARENT } else { BASE };

        egui::Panel::right("side").exact_size(360.0).resizable(false)
            .frame(egui::Frame::new().fill(LAYER).inner_margin(egui::Margin { left: 20, right: 20, top: 4, bottom: 0 }).stroke(Stroke::new(1.0, ba(60))))
            .show(ui, |ui| self.side(ui));

        egui::CentralPanel::default().frame(egui::Frame::new().fill(base).inner_margin(egui::Margin { left: 24, right: 24, top: 20, bottom: 20 })).show(ui, |ui| {
            let name = self.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            ui.label(strong(name, 20.0, TEXT1));
            ui.add_space(12.0);

            // bottom card first so the video takes whatever is left
            egui::Panel::bottom("tl").frame(egui::Frame::new().fill(CARD).corner_radius(8).stroke(Stroke::new(1.0, CARD_STROKE)).inner_margin(egui::Margin { left: 16, right: 16, top: 14, bottom: 8 }))
                .show_separator_line(false).resizable(false)
                .show(ui, |ui| {
                    self.timeline(ui);
                    self.transport(ui);
                });

            let avail = ui.available_rect_before_wrap().shrink2(Vec2::new(0.0, 6.0));
            ui.painter().rect_filled(avail, CornerRadius::same(8), VIDEO_BG);
            if let Some(t) = &self.frame {
                let s = (avail.width() / VW as f32).min(avail.height() / VH as f32);
                let r = Rect::from_center_size(avail.center(), Vec2::new(VW as f32, VH as f32) * s);
                ui.painter().image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            if ui.interact(avail, ui.scope_id().with("video"), Sense::click()).clicked() {
                self.toggle_play(&ctx);
            }
        });
    }
}

fn setup_style(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let mut add = |key: &str, file: &str| {
        let ok = std::fs::read(format!(r"C:\Windows\Fonts\{file}")).map(|b| { f.font_data.insert(key.into(), egui::FontData::from_owned(b).into()); }).is_ok();
        ok.then(|| key.to_string())
    };
    // Segoe UI Variable for Latin/digits, Malgun Gothic for Hangul, egui defaults last
    let body: Vec<String> = [add("segoe", "SegUIVar.ttf"), add("malgun", "malgun.ttf")].into_iter().flatten().collect();
    let bold: Vec<String> = [add("segoe-sb", "seguisb.ttf"), add("malgun-bd", "malgunbd.ttf")].into_iter().flatten().collect();
    let icon: Vec<String> = add("icons", "SegoeIcons.ttf").into_iter().collect();
    let defaults = f.families[&egui::FontFamily::Proportional].clone();
    f.families.insert(egui::FontFamily::Proportional, [body, defaults.clone()].concat());
    f.families.insert(egui::FontFamily::Name("semibold".into()), [bold, defaults.clone()].concat());
    f.families.insert(egui::FontFamily::Name("icons".into()), [icon, defaults].concat());
    ctx.set_fonts(f);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BASE;
    v.window_fill = Color32::from_rgb(0x2C, 0x2C, 0x2C);
    v.window_stroke = Stroke::new(1.0, ba(60));
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(8);
    v.selection.bg_fill = accent();
    v.override_text_color = Some(TEXT1);
    for (w, bg) in [(&mut v.widgets.inactive, wa(15)), (&mut v.widgets.hovered, wa(21)), (&mut v.widgets.active, wa(8))] {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.bg_stroke = Stroke::new(1.0, wa(18));
        w.corner_radius = CornerRadius::same(4);
        w.fg_stroke = Stroke::new(1.0, TEXT1);
        w.expansion = 0.0;
    }
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        for (ts, size) in [(egui::TextStyle::Body, 14.0), (egui::TextStyle::Button, 14.0), (egui::TextStyle::Small, 12.0)] {
            if let Some(f) = s.text_styles.get_mut(&ts) {
                f.size = size;
            }
        }
    });
}

/// Win11 Mica backdrop + dark title bar on the eframe window. Returns false if DWM refuses (Win10).
fn apply_mica(cc: &eframe::CreationContext) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{Foundation::HWND, Graphics::Dwm::*, UI::Controls::MARGINS};
    let Ok(h) = cc.window_handle() else { return false };
    let RawWindowHandle::Win32(h) = h.as_raw() else { return false };
    let hwnd = HWND(h.hwnd.get() as *mut _);
    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &m);
        let mica: i32 = DWMSBT_MAINWINDOW.0;
        DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &mica as *const _ as *const _, 4).is_ok()
    }
}

fn msg(text: &str) {
    // GUI-subsystem exe: visible only when stderr is redirected (scripts); exit code carries the result
    eprintln!("{text}");
}

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let a0 = args.first().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    match a0.as_str() {
        "--install" => match install() {
            Ok(m) => msg(&m),
            Err(e) => { msg(&e); std::process::exit(1) }
        },
        "--uninstall" => uninstall(),
        "--trim" if args.len() >= 4 => {
            // headless: trimmer --trim IN START END [--accurate]
            let f = |i: usize| args[i].to_string_lossy().parse::<f64>().unwrap_or(-1.0);
            let acc = args.get(4).is_some_and(|s| s == "--accurate");
            match trim(Path::new(&args[1]), f(2), f(3), acc, false) {
                Ok(p) => msg(&p.display().to_string()),
                Err(e) => { msg(&e); std::process::exit(1) }
            }
        }
        "" => welcome(), // double-clicked without a file (portable zip / Start menu)
        _ => {
            let path = PathBuf::from(&args[0]);
            let opts = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default()
                    .with_inner_size([1280.0, 800.0])
                    .with_min_inner_size([960.0, 620.0])
                    .with_transparent(true) // lets the Mica backdrop show through
                    .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../../assets/logo256.png")).unwrap_or_default()),
                renderer: eframe::Renderer::Glow, // wgpu surfaces on Windows are opaque-only
                ..Default::default()
            };
            let _ = eframe::run_native(tr("영상 자르기", "Video Trimmer"), opts, Box::new(move |cc| {
                setup_style(&cc.egui_ctx);
                let mica = apply_mica(cc);
                Ok(Box::new(App::new(&cc.egui_ctx, path, mica)))
            }));
        }
    }
}
