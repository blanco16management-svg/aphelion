; The Windows installer (Inno Setup). Installs for you only, so it never asks for an administrator.
#define Version GetVersionNumbersString("..\target\release\hush.exe")
[Setup]
AppId={{5E1B7C0E-3C5B-4D0B-9B63-0A6B7B0F4C52}
AppName=Hush
AppVersion={#Version}
AppVerName=Hush
AppPublisher=Hush
AppPublisherURL=https://github.com/blanco16management-svg/hush
DefaultDirName={localappdata}\Programs\Hush
DisableProgramGroupPage=yes
DisableDirPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\dist
OutputBaseFilename=Hush-Setup
SetupIconFile=hush.ico
UninstallDisplayIcon={app}\Hush.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
[Tasks]
Name: desktop; Description: "Put Hush on the desktop"
[Files]
Source: "..\target\release\hush.exe"; DestDir: "{app}"; DestName: "Hush.exe"; Flags: ignoreversion
Source: "hush.png"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autoprograms}\Hush"; Filename: "{app}\Hush.exe"; AppUserModelID: "Hush.Browser"
Name: "{autodesktop}\Hush"; Filename: "{app}\Hush.exe"; AppUserModelID: "Hush.Browser"; Tasks: desktop
[Registry]
; Written by Hush itself when it becomes the default browser; removed with it.
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Hush"; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\HushURL"; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\Hush.Browser"; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: none; ValueName: "Hush"; Flags: dontcreatekey uninsdeletevalue
[Run]
Filename: "{app}\Hush.exe"; Description: "Open Hush"; Flags: nowait postinstall skipifsilent
; Hush updates itself with this same installer, silently, and asks to be opened again when you chose to restart.
Filename: "{app}\Hush.exe"; Flags: nowait; Check: OpenAgain
[Code]
function OpenAgain: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;
// An update starts while Hush is still closing. Its file stays locked until it is really gone.
function InitializeSetup: Boolean;
var
  F: TFileStream;
  I: Integer;
  App: String;
begin
  Result := True;
  App := ExpandConstant('{localappdata}\Programs\Hush\Hush.exe');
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
