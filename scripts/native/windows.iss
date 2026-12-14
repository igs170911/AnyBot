; Build with Inno Setup 6 after compiling the host and the Tauri shell.
[Setup]
AppId=com.anybot.desktop
AppName=AnyBot
AppVersion={#AppVersion}
DefaultDirName={localappdata}\AnyBot2
DisableDirPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\target\native
OutputBaseFilename=AnyBot-Setup
SetupIconFile=..\..\target\native\icons\icon.ico
UninstallDisplayIcon={app}\anybot-desktop.exe
ChangesEnvironment=yes
CloseApplications=yes
RestartApplications=no
Compression=lzma2

[Tasks]
Name: "login"; Description: "Start AnyBot at sign in"
Name: "shortcut"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\..\target\native\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy
Source: "..\..\target\release\anybot.exe"; DestDir: "{app}"; DestName: "anybot-host.exe"; Flags: ignoreversion
Source: "..\..\target\desktop\release\anybot-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "anybot.cmd"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\AnyBot"; Filename: "{app}\anybot-desktop.exe"
Name: "{userdesktop}\AnyBot"; Filename: "{app}\anybot-desktop.exe"; Tasks: shortcut

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "AnyBot Hand"; ValueData: """{app}\anybot-desktop.exe"" --hand ""{localappdata}\AnyBot-Hand"""; Flags: uninsdeletevalue; Tasks: login
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "AnyBot Hand"; Flags: deletevalue; Tasks: not login
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "AnyBot"; ValueData: """{app}\anybot-desktop.exe"" --background"; Flags: uninsdeletevalue; Tasks: login
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "AnyBot"; Flags: deletevalue; Tasks: not login

[Run]
Filename: "{app}\anybot-desktop.exe"; Description: "Open AnyBot"; Flags: postinstall nowait skipifsilent

[Code]
function HasRuntime(Root: Integer): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root,
    'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
    'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  if HasRuntime(HKLM32) or HasRuntime(HKCU) then exit;
  ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install',
      '', SW_HIDE, ewWaitUntilTerminated, Code) or
      not (HasRuntime(HKLM32) or HasRuntime(HKCU)) then
    Result := 'WebView2 Runtime is required. Check your connection or install it offline and retry.';
end;

procedure ChangePath(Add: Boolean);
var
  Current, Folder, Marker: String;
  At: Integer;
begin
  Folder := ExpandConstant('{app}');
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Current) then
    Current := '';
  Marker := ';' + LowerCase(Folder) + ';';
  At := Pos(Marker, ';' + LowerCase(Current) + ';');
  if Add then begin
    if At > 0 then exit;
    if Current <> '' then Current := Current + ';';
    Current := Current + Folder;
  end else begin
    if At = 0 then exit;
    if At = 1 then Delete(Current, 1, Length(Folder) + 1)
    else Delete(Current, At - 1, Length(Folder) + 1);
  end;
  if not RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Current) then
    RaiseException('Could not update user PATH');
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssPostInstall then ChangePath(True);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then ChangePath(False);
end;
