; SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
; SPDX-License-Identifier: Apache-2.0

; Built by scripts/package.ps1, which passes AppVersion, Arch, Source and Output.

#define AppName "LingBao Control"
#define AppExe "LingBaoControl.exe"
#define AppId "LingBaoControl"
#define Author "Trần Kính Hoàng"
#define Repository "https://github.com/hoaug-tran/lingbao-m9-control"

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#Author}
AppPublisherURL={#Repository}
AppSupportURL={#Repository}/issues
AppUpdatesURL={#Repository}/releases
AppCopyright=Copyright 2026 {#Author}
VersionInfoVersion={#AppVersion}
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
; Windows 10 version 1903 or later.
MinVersion=10.0.18362
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#AppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
LicenseFile={#Source}\LICENSE
OutputDir={#Output}
OutputBaseFilename=LingBaoControl-{#AppVersion}-{#Arch}-setup
SetupIconFile=..\crates\lingbao-app\assets\app.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern dynamic
Compression=lzma2/max
SolidCompression=yes
; The app hides in the tray when its window closes, so it is asked to quit below instead.
CloseApplications=no
ShowLanguageDialog=auto

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\{#AppExe}"; Parameters: "--quit"; Flags: runhidden; RunOnceId: "QuitApp"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunValue = 'LingBaoControl';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
  Installed: String;
begin
  Result := '';
  Installed := ExpandConstant('{app}\{#AppExe}');
  if FileExists(Installed) then
    Exec(Installed, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

{ The app writes its own startup entry. Remove it only when it points to this copy. }
procedure RemoveStartupEntry;
var
  Command: String;
begin
  if RegQueryStringValue(HKCU, RunKey, RunValue, Command) then
    if Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Command)) > 0 then
      RegDeleteValue(HKCU, RunKey, RunValue);
end;

procedure RemoveUserData;
var
  Folder: String;
begin
  Folder := ExpandConstant('{userappdata}\LingBaoControl');
  if DirExists(Folder) and not UninstallSilent then
    if MsgBox('Also delete your profiles, macros, battery history and backups?' + #13#10#13#10 + Folder,
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(Folder, True, True, True);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RemoveStartupEntry;
    RemoveUserData;
  end;
end;
