<p align="center"><img src="assets/logo256.png" width="96" alt=""></p>

<h1 align="center">Video Trimmer</h1>

<p align="center">영상 파일을 우클릭해서 바로 자르는 Windows 앱 · <a href="README.en.md">English</a></p>

![Video Trimmer](docs/screenshot-ko.png)

## 다운로드

[**최신 릴리즈**](../../releases/latest)에서 받으세요.

- `VideoTrimmer-Setup-x.y.z-x64.exe`: 설치 파일입니다. 관리자 권한이 필요 없습니다.
- `VideoTrimmer-x.y.z-portable-x64.zip`: 압축을 풀고 `trimmer.exe`를 한 번 실행하면 우클릭 메뉴를 등록할지 묻습니다.

FFmpeg가 함께 들어 있어서 따로 설치할 것이 없습니다. Windows 10 1809 이상, x64에서 동작합니다.

> **SmartScreen 경고:** 아직 코드 서명이 없어서 "Windows의 PC 보호" 창이 뜰 수 있습니다.
> **추가 정보 → 실행**을 누르면 됩니다. 파일이 맞는지는 릴리즈의 `SHA256SUMS.txt`로 확인할 수 있습니다.

## 사용법

1. 영상 파일(mp4, mkv, mov, avi, webm, m4v, wmv, flv, ts)을 우클릭하고 **영상 자르기**를 고릅니다.
   Windows 11에서는 **추가 옵션 표시**(Shift+F10) 안에 있습니다.
2. 타임라인 양 끝의 손잡이를 끌어 남길 구간을 정합니다. 재생 버튼이나 Space로 미리 볼 수 있습니다.
3. **자르기 적용**을 누릅니다. 기본으로 `이름_trim.mp4`로 저장하고, **원본 덮어쓰기**를 켜면 원본을 바꿉니다.

| 옵션 | 설명 |
|---|---|
| 정밀 자르기 꺼짐 (기본) | 재인코딩 없이 복사해서 몇 초 만에 끝납니다. 시작점이 가까운 키프레임으로 맞춰집니다. |
| 정밀 자르기 켜짐 | 재인코딩해서 정확한 프레임에서 자릅니다. 더 느립니다. |

UI 언어는 Windows 언어 설정을 따라 한국어 또는 영어로 나옵니다. 환경 변수 `TRIMMER_LANG=ko|en`으로 직접 정할 수도 있습니다.

명령줄로도 쓸 수 있습니다.

```powershell
trimmer.exe --trim input.mp4 12.5 40 [--accurate]   # 12.5초~40초를 input_trim.mp4로
trimmer.exe --install                               # 우클릭 메뉴 등록
trimmer.exe --uninstall                             # 우클릭 메뉴 제거
```

## 제거

설정 → 앱 → 설치된 앱에서 **Video Trimmer**를 제거하세요. 포터블 버전은 `trimmer.exe --uninstall`을 실행한 뒤 폴더를 지우면 됩니다.

## 빌드

Rust(stable) 1.85 이상이 필요합니다.

```powershell
cargo build --release --workspace
```

- `app/`: `trimmer.exe` (egui 기반 UI, Fluent 스타일, Mica 배경)
- `menu/`: Windows 11 기본 우클릭 메뉴용 `IExplorerCommand` DLL (아직 서명 전이라 릴리즈에는 빠져 있습니다)

릴리즈 패키지를 만들려면 [Inno Setup 6](https://jrsoftware.org/isinfo.php)과 [FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds/releases)의 `win64-lgpl-shared` zip이 필요합니다.

```powershell
.\scripts\package.ps1 -FfmpegZip C:\path\ffmpeg-n8.1-latest-win64-lgpl-shared-8.1.zip
```

`dist\`에 설치 파일, 포터블 zip, `SHA256SUMS.txt`가 생깁니다. 이 스크립트는 GPL 빌드를 거부하고, 넣은 파일만으로 자르기 테스트(`scripts\test.ps1`)를 돌립니다.

Windows 11 기본 메뉴를 개발 중에 써 보려면 개발자 모드를 켜고 `.\scripts\dev-install.ps1`을 실행하세요.

## 라이선스

[MIT](LICENSE). 함께 배포되는 FFmpeg는 LGPL 2.1+입니다. 자세한 내용은 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)를 보세요.
