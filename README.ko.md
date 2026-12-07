<p align="center"><img src="assets/logo256.png" width="96" alt=""></p>

<h1 align="center">Video Trimmer</h1>

<p align="center">영상 파일을 우클릭해서 바로 자르는 Windows 앱 · <a href="README.md">English</a></p>

![Video Trimmer](docs/screenshot-ko.png)

## 다운로드

[**최신 릴리즈**](../../releases/latest) 페이지에서 내려받을 수 있습니다.

- `VideoTrimmer-Setup-x.y.z-x64.exe`: 설치 파일입니다. 관리자 권한이 없어도 설치할 수 있습니다.
- `VideoTrimmer-x.y.z-portable-x64.zip`: 압축을 풀고 `trimmer.exe`를 한 번 실행하면, 우클릭 메뉴에 항목을 등록할지 묻습니다.

FFmpeg가 함께 들어 있기 때문에 따로 설치해야 하는 프로그램은 없습니다. Windows 10 1809 이상의 x64 환경에서 동작합니다.

> **SmartScreen 경고:** 아직 코드 서명을 하지 않았기 때문에 "Windows의 PC 보호" 창이 나타날 수 있습니다.
> 이 경우 **추가 정보 → 실행**을 누르면 설치를 계속할 수 있습니다. 내려받은 파일이 원본과 같은지는 릴리즈에 포함된 `SHA256SUMS.txt`로 확인할 수 있습니다.

## 사용법

1. 영상 파일(mp4, mkv, mov, avi, webm, m4v, wmv, flv, ts)을 우클릭하고 **영상 자르기**를 선택합니다.
   Windows 11에서는 이 항목이 **추가 옵션 표시**(Shift+F10) 안에 있습니다.
2. 타임라인 양 끝에 있는 손잡이를 끌어서 남겨 둘 구간을 정합니다. 재생 버튼을 누르거나 Space 키를 누르면 미리 볼 수 있습니다.
3. **자르기 적용**을 누릅니다. 기본적으로는 결과를 `이름_trim.mp4` 파일로 따로 저장하며, **원본 덮어쓰기**를 켜면 원본 파일을 교체합니다.

| 옵션 | 설명 |
|---|---|
| 정밀 자르기 꺼짐 (기본값) | 다시 인코딩하지 않고 데이터를 복사하기 때문에 몇 초 만에 끝납니다. 다만 시작 지점이 가장 가까운 키프레임으로 맞춰집니다. |
| 정밀 자르기 켜짐 | 다시 인코딩하여 정확한 프레임에서 자릅니다. 그 대신 시간이 더 걸립니다. |

UI 언어는 Windows 언어 설정에 따라 한국어 또는 영어로 표시됩니다. 환경 변수 `TRIMMER_LANG=ko|en`을 지정하면 언어를 직접 정할 수도 있습니다.

명령줄에서도 사용할 수 있습니다.

```powershell
trimmer.exe --trim input.mp4 12.5 40 [--accurate]   # 12.5초부터 40초까지를 input_trim.mp4로 저장
trimmer.exe --install                               # 우클릭 메뉴에 항목 등록
trimmer.exe --uninstall                             # 우클릭 메뉴에서 항목 제거
```

## 제거

설정 → 앱 → 설치된 앱에서 **Video Trimmer**를 제거합니다. 포터블 버전을 사용했다면 `trimmer.exe --uninstall`을 실행한 다음 폴더를 삭제하면 됩니다.

## 빌드

빌드하려면 Rust(stable) 1.85 이상이 필요합니다.

```powershell
cargo build --release --workspace
```

- `app/`: `trimmer.exe`입니다. egui로 만든 UI에 Fluent 스타일과 Mica 배경을 적용했습니다.
- `menu/`: Windows 11 기본 우클릭 메뉴에 항목을 추가하는 `IExplorerCommand` DLL입니다. 아직 코드 서명을 하지 않았기 때문에 릴리즈에는 포함하지 않았습니다.

릴리즈 패키지를 만들려면 [Inno Setup 6](https://jrsoftware.org/isinfo.php)과 [FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds/releases)에서 배포하는 `win64-lgpl-shared` zip 파일이 필요합니다.

```powershell
.\scripts\package.ps1 -FfmpegZip C:\path\ffmpeg-n8.1-latest-win64-lgpl-shared-8.1.zip
```

스크립트를 실행하면 `dist\` 폴더에 설치 파일과 포터블 zip, `SHA256SUMS.txt`가 만들어집니다. 이 스크립트는 GPL 라이선스로 빌드된 FFmpeg를 사용하지 못하도록 막고, 패키지에 넣은 파일만 사용하여 자르기 테스트(`scripts\test.ps1`)를 실행합니다.

개발 중에 Windows 11 기본 우클릭 메뉴를 시험하려면, 개발자 모드를 켠 다음 `.\scripts\dev-install.ps1`을 실행합니다.

## 라이선스

이 앱은 [MIT](LICENSE) 라이선스를 따릅니다. 함께 배포되는 FFmpeg는 LGPL 2.1 이상의 라이선스를 따르며, 자세한 내용은 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에서 확인할 수 있습니다.
