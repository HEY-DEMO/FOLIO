#ifndef MyAppVersion
  #define MyAppVersion "1.0.0"
#endif

[Setup]
AppId={{B4E2D1A7-5F3C-4891-9A2B-1E7C8D9F0123}
AppName=FOLIO
AppVersion={#MyAppVersion}
AppPublisher=FOLIO Contributors
DefaultDirName={autopf}\FOLIO
DefaultGroupName=FOLIO
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
LicenseFile=..\LICENSE
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\folio.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
OutputDir=..\dist
OutputBaseFilename=folio-v{#MyAppVersion}-windows-x86_64-setup
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\folio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\FOLIO"; Filename: "{app}\folio.exe"
Name: "{autodesktop}\FOLIO"; Filename: "{app}\folio.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\folio.exe"; Description: "{cm:LaunchProgram,FOLIO}"; Flags: nowait postinstall skipifsilent
