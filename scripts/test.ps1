# Trims a generated 10s clip 2->6s in fast and precise mode and asserts ~4s output.
# Uses the FFmpeg next to the exe when present (release layout), else PATH.
param($exe = "$(if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\..\target" })\release\rightcut.exe")
$ErrorActionPreference = 'Stop'
$bin = Split-Path $exe
$ffmpeg = if (Test-Path "$bin\ffmpeg.exe") { "$bin\ffmpeg.exe" } else { 'ffmpeg' }
$ffprobe = if (Test-Path "$bin\ffprobe.exe") { "$bin\ffprobe.exe" } else { 'ffprobe' }
$d = Join-Path ([IO.Path]::GetTempPath()) 'trimtest'; New-Item -ItemType Directory -Force $d | Out-Null
$in = "$d\테스트 영상.mp4"; $out = "$d\테스트 영상_trim.mp4"
Remove-Item "$d\테스트 영상_trim*.mp4" -ErrorAction SilentlyContinue
# mpeg4 with a keyframe every second: native encoder, present in every FFmpeg build
& $ffmpeg -v error -y -f lavfi -i testsrc=d=10:s=320x240:r=30 -f lavfi -i sine=d=10 -shortest -c:v mpeg4 -q:v 5 -g 30 -c:a aac $in
foreach ($m in 'fast', 'precise') {
  $a = @('--trim', "`"$in`"", '2', '6'); if ($m -eq 'precise') { $a += '--accurate' }
  $p = Start-Process $exe -ArgumentList $a -Wait -NoNewWindow -PassThru
  if ($p.ExitCode) { throw "$m trim failed (exit $($p.ExitCode))" }
  $dur = [double](& $ffprobe -v error -show_entries format=duration -of csv=p=0 $out)
  if ([math]::Abs($dur - 4) -gt 0.3) { throw "$m BAD duration $dur" }
  "$m OK ($dur s)"; Remove-Item $out
}
