#ifndef AppVersion
#define AppVersion "0.0.0"
#endif

#define AppName "r2p Host"
#define AppPublisher "r2p"
#define AppUrl "https://github.com/gabrielSantosLima/r2p"

[Setup]
AppId={{7C5D2F4E-3A6B-4E9D-8C1F-2B5A7D9E0F31}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}
AppUpdatesURL={#AppUrl}/releases
DefaultDirName={autopf}\r2p
DefaultGroupName=r2p
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=r2p-host-{#AppVersion}-windows-x64-setup
SetupIconFile=..\assets\logo.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
UninstallDisplayIcon={app}\r2p-host.exe
VersionInfoProductName={#AppName}
VersionInfoDescription=r2p Host installer

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\host\target\release\r2p-host.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\host\target\gamepad-helper\*"; DestDir: "{app}\gamepad"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\r2p Host"; Filename: "{app}\r2p-host.exe"
Name: "{autodesktop}\r2p Host"; Filename: "{app}\r2p-host.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\r2p-host.exe"; Description: "{cm:LaunchProgram,r2p Host}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\cmd.exe"; Parameters: "/C if exist ""{pf}\dotnet\dotnet.exe"" ""{pf}\dotnet\dotnet.exe"" ""{app}\gamepad\r2p-gamepad.dll"" --uninstall-service"; Flags: runhidden waituntilterminated; RunOnceId: "UninstallGamepadService"
