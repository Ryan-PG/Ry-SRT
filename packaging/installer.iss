; Windows installer for RySRT (Rust + Slint native executable).
; Built by .github/workflows/release.yml or manually:
;   "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DAppVersion=1.0.6 packaging\installer.iss
; User models, settings, and generated subtitles in %LOCALAPPDATA%\RySRT are preserved on uninstall.
#ifndef AppVersion
  #define AppVersion "1.0.6"
#endif
#define AppName "RySRT"
#define AppExe "rysrt.exe"
#define AppId "{{8F3D5A2E-6C1B-4E7A-9D2B-3C5A7E1F0B24}"

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=RySRT
DefaultDirName={autopf}\RySRT
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist\installer
OutputBaseFilename=RySRT-Setup-{#AppVersion}-windows-x64
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\{#AppExe}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"
Name: "shellmenu"; Description: "Add RySRT to Explorer right-click menu"; GroupDescription: "Shell integration:"

[Files]
Source: "..\target\release\rysrt.exe"; DestDir: "{app}"; DestName: "rysrt.exe"; Flags: ignoreversion
Source: "..\assets\logo.png"; DestDir: "{app}\assets"; Flags: ignoreversion

[Icons]
Name: "{group}\RySRT"; Filename: "{app}\{#AppExe}"
Name: "{group}\Uninstall RySRT"; Filename: "{uninstallexe}"
Name: "{autodesktop}\RySRT"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Parameters: "shell install"; Flags: runhidden waituntilterminated; Tasks: shellmenu
Filename: "{app}\{#AppExe}"; Description: "Launch RySRT"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\{#AppExe}"; Parameters: "shell remove"; Flags: runhidden waituntilterminated
