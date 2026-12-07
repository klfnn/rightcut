; Video Trimmer — per-user installer (no admin). Built by scripts\package.ps1:
;   ISCC /DAppVersion=x.y.z /DStageDir=<staged files> /DOutDir=<dist> installer\setup.iss
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef StageDir
  #define StageDir "..\dist\stage"
#endif
#ifndef OutDir
  #define OutDir "..\dist"
#endif

[Setup]
AppId={{7B0E3C2A-5D1F-4C8E-9A61-2F7D8C3B9E10}
AppName=Video Trimmer
AppVersion={#AppVersion}
AppVerName=Video Trimmer {#AppVersion}
AppPublisher=Video Trimmer contributors
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\VideoTrimmer
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir={#OutDir}
OutputBaseFilename=VideoTrimmer-Setup-{#AppVersion}-x64
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\trimmer.exe
UninstallDisplayName=Video Trimmer
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ko"; MessagesFile: "compiler:Languages\Korean.isl"

[Messages]
ko.FinishedLabel=설치가 끝났습니다.%n%n영상 파일을 우클릭하고 '영상 자르기'를 선택하세요.%n(Windows 11에서는 이 항목이 '추가 옵션 표시' 안에 있습니다.)
en.FinishedLabel=Setup has finished.%n%nRight-click a video file and choose 'Trim video'.%n(On Windows 11 it is under 'Show more options'.)

[InstallDelete]
; files from older versions (e.g. FFmpeg DLLs with another version number)
Type: files; Name: "{app}\*.dll"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Run]
; registers the classic right-click entries pointing at {app}\trimmer.exe
Filename: "{app}\trimmer.exe"; Parameters: "--install"; Flags: runhidden waituntilterminated

[UninstallRun]
Filename: "{app}\trimmer.exe"; Parameters: "--uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveMenu"
