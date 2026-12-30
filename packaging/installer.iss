; Inno Setup script. Build the dist folder first with build-package.ps1,
; then compile this script with Inno Setup 6 on Windows:
;   ISCC.exe packaging\installer.iss
#define AppName "SmoothUp"
#define AppVersion "0.0.1"
#define DistDir "..\dist\SmoothUp-0.0.1"

[Setup]
AppId={{8F3A2C10-5B6D-4E21-9A77-2C41D9E5B001}
AppName={#AppName}
AppPublisher=y_s_r_f (Y's racIng factory)
AppVersion={#AppVersion}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
OutputDir=..\dist
OutputBaseFilename=SmoothUp-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.26100
PrivilegesRequired=lowest
DisableProgramGroupPage=yes

[Files]
Source: "{#DistDir}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\SmoothUp.exe"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\SmoothUp.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Run]
Filename: "powershell.exe"; Parameters: "-ExecutionPolicy Bypass -File ""{app}\check-prereqs.ps1"""; Description: "Check prerequisites (Intel NPU / OS build)"; Flags: postinstall skipifsilent unchecked
