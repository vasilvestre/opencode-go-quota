; Inno Setup script for the per-user Windows installer.
; CI passes the package version: ISCC.exe /DAppVersion=0.1.0 installer\opencode-go-quota.iss
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
AppId={{8F4C1B62-2E8D-4B5A-9B9E-6F2F4E0C9D11}
AppName=OpenCode Go Quota
AppVersion={#AppVersion}
AppPublisher=vasilvestre
DefaultDirName={localappdata}\Programs\OpenCodeGoQuota
DefaultGroupName=OpenCode Go Quota
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=opencode-go-quota-setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=OpenCode Go Quota
VersionInfoVersion={#AppVersion}
VersionInfoProductName=OpenCode Go Quota
VersionInfoDescription=OpenCode Go Quota installer

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Files]
Source: "..\target\release\opencode-go-quota.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\OpenCode Go Quota"; Filename: "{app}\opencode-go-quota.exe"

[Run]
Filename: "{app}\opencode-go-quota.exe"; Description: "{cm:LaunchProgram,OpenCode Go Quota}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\opencode-go-quota.exe"; Parameters: "--set-login off"; Flags: runhidden; RunOnceId: "RemoveStartup"
