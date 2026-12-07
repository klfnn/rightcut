# Builds trimmer.exe and packs a release into dist\:
#   VideoTrimmer-Setup-<ver>-x64.exe   per-user installer (Inno Setup)
#   VideoTrimmer-<ver>-portable-x64.zip
#   SHA256SUMS.txt
# Version comes from app\Cargo.toml. FFmpeg must be an LGPL "win64-lgpl-shared" build (checked below).
param(
  [Parameter(Mandatory)] [string]$FfmpegZip,
  [string]$Iscc = (Get-ChildItem "$env:ProgramFiles*\Inno Setup*\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup*\ISCC.exe" -ErrorAction SilentlyContinue | Select-Object -First 1).FullName,
  [string]$TargetDir = $(if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\..\target" })
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$ver = (Select-String '^version = "(.+)"' "$root\app\Cargo.toml").Matches[0].Groups[1].Value
if (-not $Iscc) { throw 'Inno Setup (ISCC.exe) not found' }

$env:CARGO_TARGET_DIR = $TargetDir
cargo build --release -p trimmer --manifest-path "$root\Cargo.toml"
if ($LASTEXITCODE) { throw 'cargo build failed' }

$dist = "$root\dist"; $stage = "$dist\stage"
$work = Join-Path ([IO.Path]::GetTempPath()) 'vt-pack'   # short path for the FFmpeg tree
Remove-Item -Recurse -Force $dist, $work -ErrorAction SilentlyContinue
New-Item -ItemType Directory $stage | Out-Null
Expand-Archive $FfmpegZip $work
$ff = Get-ChildItem $work -Directory | Select-Object -First 1
Copy-Item "$($ff.FullName)\bin\*" $stage                          # ffmpeg/ffprobe/ffplay.exe + DLLs
Copy-Item "$($ff.FullName)\LICENSE.txt" "$stage\FFMPEG_LICENSE.txt"
Remove-Item -Recurse -Force $work

# the app's MIT license relies on this: refuse GPL / nonfree FFmpeg builds
$conf = (& "$stage\ffmpeg.exe" -hide_banner -buildconf) -join ' '
if ($conf -match '--enable-(gpl|nonfree)') { throw 'FFmpeg build is GPL/nonfree; use a win64-lgpl-shared build' }
foreach ($enc in 'h264_mf', 'aac_mf', 'libvpx-vp9', 'libopus') {
  if (-not ((& "$stage\ffmpeg.exe" -hide_banner -encoders) -match " $enc ")) { throw "FFmpeg build lacks encoder $enc" }
}
(& "$stage\ffmpeg.exe" -hide_banner -version | Select-Object -First 1) | Set-Content "$stage\FFMPEG_VERSION.txt"

Copy-Item "$TargetDir\release\trimmer.exe", "$root\LICENSE", "$root\THIRD_PARTY_NOTICES.md" $stage

# self-check against the staged files only (no FFmpeg on PATH)
$savedPath = $env:PATH
try {
  $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
  & "$root\scripts\test.ps1" -exe "$stage\trimmer.exe"
} finally { $env:PATH = $savedPath }

Compress-Archive "$stage\*" "$dist\VideoTrimmer-$ver-portable-x64.zip"
& $Iscc /Q "/DAppVersion=$ver" "/DStageDir=$stage" "/DOutDir=$dist" "$root\installer\setup.iss"
if ($LASTEXITCODE) { throw 'ISCC failed' }

Get-ChildItem $dist -File | Where-Object Name -ne 'SHA256SUMS.txt' |
  ForEach-Object { '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name } |
  Set-Content "$dist\SHA256SUMS.txt" -Encoding ascii
Get-ChildItem $dist -File | Select-Object Name, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } }
