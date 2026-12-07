# DEV ONLY (needs Windows Developer Mode): installs the built exe + menu DLL and registers the Win11
# top-level context-menu entry as an unsigned loose package. Release builds use installer\setup.iss instead.
# Build first: cargo build --release --workspace
# Dev install (Developer Mode): copies the built exe + DLL into the install folder and registers both menus.
param(
  $target = $(if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\..\target" }),
  $exe = "$target\release\trimmer.exe",
  $dll = "$target\release\trimmer_menu.dll",
  [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'
$dir = "$env:LOCALAPPDATA\Programs\VideoTrimmer"; $pkg = $dir   # the install folder is the package root
$clsid = '090e18ea-35fc-4993-b271-ab7859577ac4'   # must match menu\src\lib.rs
$exts = 'mp4','mkv','mov','avi','webm','m4v','wmv','flv','ts'

Get-AppxPackage VideoTrimmer.ContextMenu | Remove-AppxPackage
if ($Uninstall) { & "$dir\trimmer.exe" --uninstall; return }

Get-Process trimmer -ErrorAction SilentlyContinue | Stop-Process
# dllhost may still hold the old DLL after a previous install
Get-Process dllhost -ErrorAction SilentlyContinue | Where-Object { $_.Modules.FileName -contains "$dir\trimmer_menu.dll" } | Stop-Process -Force
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item $exe "$dir\trimmer.exe" -Force
Start-Process "$dir\trimmer.exe" --install -Wait   # classic (Show more options) entries point at the installed exe
Copy-Item $dll "$dir\trimmer_menu.dll" -Force

New-Item -ItemType Directory -Force "$pkg\Assets" | Out-Null
foreach ($s in 44, 150) { Copy-Item "$PSScriptRoot\..\assets\logo$s.png" "$pkg\Assets\logo$s.png" -Force }
$items = ($exts | ForEach-Object { "<desktop5:ItemType Type=`".$_`"><desktop5:Verb Id=`"TrimVideo`" Clsid=`"$clsid`"/></desktop5:ItemType>" }) -join "`n          "
@"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
  xmlns:desktop4="http://schemas.microsoft.com/appx/manifest/desktop/windows10/4"
  xmlns:desktop5="http://schemas.microsoft.com/appx/manifest/desktop/windows10/5"
  xmlns:com="http://schemas.microsoft.com/appx/manifest/com/windows10"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap10 desktop4 desktop5 com rescap">
  <Identity Name="VideoTrimmer.ContextMenu" Publisher="CN=VideoTrimmer" Version="1.0.0.0" ProcessorArchitecture="x64"/>
  <Properties>
    <DisplayName>Video Trimmer</DisplayName>
    <PublisherDisplayName>VideoTrimmer</PublisherDisplayName>
    <Logo>Assets\logo150.png</Logo>
  </Properties>
  <Resources><Resource Language="ko-kr"/></Resources>
  <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0"/></Dependencies>
  <Capabilities>
    <rescap:Capability Name="runFullTrust"/>
    <rescap:Capability Name="unvirtualizedResources"/>
  </Capabilities>
  <Applications>
    <Application Id="Trimmer" Executable="trimmer.exe" uap10:TrustLevel="mediumIL" uap10:RuntimeBehavior="win32App">
      <uap:VisualElements AppListEntry="none" DisplayName="Video Trimmer" Description="Video Trimmer"
        BackgroundColor="transparent" Square150x150Logo="Assets\logo150.png" Square44x44Logo="Assets\logo44.png"/>
      <Extensions>
        <desktop4:Extension Category="windows.fileExplorerContextMenus">
          <desktop4:FileExplorerContextMenus>
          $items
          </desktop4:FileExplorerContextMenus>
        </desktop4:Extension>
        <com:Extension Category="windows.comServer">
          <com:ComServer>
            <com:SurrogateServer DisplayName="Video Trimmer Menu">
              <com:Class Id="$clsid" Path="trimmer_menu.dll" ThreadingModel="STA"/>
            </com:SurrogateServer>
          </com:ComServer>
        </com:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>
"@ | Set-Content "$pkg\AppxManifest.xml" -Encoding utf8

# Developer Mode: register the install folder itself as an unsigned loose package (no cert needed)
Add-AppxPackage -Register "$pkg\AppxManifest.xml"
Get-AppxPackage VideoTrimmer.ContextMenu | Select-Object Name, Status, InstallLocation
