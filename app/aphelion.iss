; The Windows installer (Inno Setup). Installs for you only, so it never asks for an administrator.
#define Version GetVersionNumbersString("..\target\release\aphelion.exe")
[Setup]
; The same as when this was Hush, so installing over it is an update and Windows lists one program, not two.
AppId={{5E1B7C0E-3C5B-4D0B-9B63-0A6B7B0F4C52}
AppName=Aphelion
AppVersion={#Version}
AppVerName=Aphelion
AppPublisher=Aphelion
AppPublisherURL=https://github.com/blanco16management-svg/aphelion
DefaultDirName={localappdata}\Programs\Aphelion
; Not in Hush's old folder.
UsePreviousAppDir=no
DisableProgramGroupPage=yes
DisableDirPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\dist
OutputBaseFilename=Aphelion-Setup
SetupIconFile=aphelion.ico
UninstallDisplayIcon={app}\Aphelion.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
[Tasks]
Name: desktop; Description: "Put Aphelion on the desktop"
[InstallDelete]
; Hush, file by file. What people have in it lies elsewhere and is moved by Aphelion itself.
Type: files; Name: "{localappdata}\Programs\Hush\Hush.exe"
Type: files; Name: "{localappdata}\Programs\Hush\hush.png"
Type: files; Name: "{localappdata}\Programs\Hush\LICENSE"
Type: files; Name: "{localappdata}\Programs\Hush\unins000.*"
Type: dirifempty; Name: "{localappdata}\Programs\Hush"
Type: files; Name: "{autoprograms}\Hush.lnk"
Type: files; Name: "{autodesktop}\Hush.lnk"
; What an AI agent went on using during an update.
Type: files; Name: "{app}\Aphelion-*.old.exe"
[UninstallDelete]
Type: files; Name: "{app}\Aphelion-*.old.exe"
[Files]
Source: "..\target\release\aphelion.exe"; DestDir: "{app}"; DestName: "Aphelion.exe"; Flags: ignoreversion
Source: "aphelion.png"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autoprograms}\Aphelion"; Filename: "{app}\Aphelion.exe"; AppUserModelID: "Aphelion.Browser"
Name: "{autodesktop}\Aphelion"; Filename: "{app}\Aphelion.exe"; AppUserModelID: "Aphelion.Browser"; Tasks: desktop
; Whoever pinned Hush to the taskbar keeps a button that works. A pin can't be renamed without losing it.
Name: "{userappdata}\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\Hush"; Filename: "{app}\Aphelion.exe"; AppUserModelID: "Aphelion.Browser"; Check: HushPinned
[Registry]
; Written by Aphelion itself when it becomes the default browser; removed with it.
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Aphelion"; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\Aphelion.Browser"; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: none; ValueName: "Aphelion"; Flags: dontcreatekey uninsdeletevalue
; Windows remembers the default browser by this name, so it stays Hush's. If it is there, links go to the new program at once.
Root: HKCU; Subkey: "Software\Classes\HushURL"; ValueType: string; ValueData: "Aphelion"; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\HushURL\DefaultIcon"; ValueType: string; ValueData: "{app}\Aphelion.exe,0"; Flags: dontcreatekey
Root: HKCU; Subkey: "Software\Classes\HushURL\shell\open\command"; ValueType: string; ValueData: """{app}\Aphelion.exe"" ""%1"""; Flags: dontcreatekey
; The button on someone's page. Aphelion writes it itself too, but an invite may be opened before it has run.
Root: HKCU; Subkey: "Software\Classes\aphelion-invite"; ValueType: string; ValueData: "Aphelion invite"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\aphelion-invite"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\aphelion-invite\shell\open\command"; ValueType: string; ValueData: """{app}\Aphelion.exe"" ""%1"""
; What Hush wrote under its own name.
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Hush"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\Hush.Browser"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: none; ValueName: "Hush"; Flags: deletevalue dontcreatekey
[Run]
Filename: "{app}\Aphelion.exe"; Description: "Open Aphelion"; Flags: nowait postinstall skipifsilent
; Aphelion updates itself with this same installer, silently, and asks to be opened again when you chose to restart.
Filename: "{app}\Aphelion.exe"; Flags: nowait; Check: OpenAgain
[Code]
function OpenAgain: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;
function HushPinned: Boolean;
begin
  Result := FileExists(ExpandConstant('{userappdata}\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\Hush.lnk'));
end;
// An update starts while Aphelion is still closing. Its file stays locked until it is really gone.
function InitializeSetup: Boolean;
var
  F: TFileStream;
  I: Integer;
  App: String;
begin
  Result := True;
  App := ExpandConstant('{localappdata}\Programs\Aphelion\Aphelion.exe');
  if (ExpandConstant('{param:UPDATE|0}') = '1') and FileExists(App) then
    for I := 1 to 150 do
      try
        F := TFileStream.Create(App, fmOpenReadWrite or fmShareExclusive);
        F.Free;
        Break;
      except
        Sleep(100);
      end;
end;
