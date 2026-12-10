; Windows installer for the single-file RySRT.exe. Built by .github/workflows/release.yml, or by hand:
;   "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DAppVersion=1.0.0 packaging\installer.iss
; It copies the portable executable and the native engine, and adds shortcuts and an uninstall entry. Models are
; included for Persian and English. Additional models are available in the app.
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#define AppName "RySRT"
#define AppExe "RySRT.exe"
#define AppId "{{8F3D5A2E-6C1B-4E7A-9D2B-3C5A7E1F0B24}"

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=RySRT
DefaultDirName={autopf}\RySRT
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; per-user install, no administrator prompt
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

[Files]
Source: "..\dist\RySRT.exe"; DestDir: "{app}"; Flags: ignoreversion
; the path the app loads the engine from (tinyasr_core.LIB)
Source: "..\dist\tinyasr_data\engine-src\target\release\tinyasr.dll"; DestDir: "{app}\tinyasr_data\engine-src\target\release"; Flags: ignoreversion

Source: "..\dist\tinyasr_data\bundled-models\*"; DestDir: "{app}\tinyasr_data\bundled-models"; Flags: ignoreversion

[Icons]
Name: "{group}\RySRT"; Filename: "{app}\{#AppExe}"
Name: "{group}\Uninstall RySRT"; Filename: "{uninstallexe}"
Name: "{autodesktop}\RySRT"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch RySRT"; Flags: nowait postinstall skipifsilent
