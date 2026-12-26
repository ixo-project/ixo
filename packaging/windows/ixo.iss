; Ixo Browser - Windows Setup Wizard (Inno Setup 6+)
; Bundles ONLY the clean release binary + CEF runtime (never any user profile data).

#ifndef AppVersion
  #define AppVersion "1.8.12"
#endif
#ifndef AppNumVersion
  #define AppNumVersion "1.8.12"
#endif
#ifndef StageDir
  #define StageDir "..\..\dist\windows\stage"
#endif
#ifndef OutDir
  #define OutDir "..\..\dist\windows"
#endif

[Setup]
AppId={{8E9F4B6A-5D3E-4C4B-9C64-1F2A7D9B3E10}
AppName=Ixo Browser
AppVersion={#AppVersion}
AppVerName=Ixo Browser {#AppVersion}
AppPublisher=Ixo
AppCopyright=Copyright (c) Ixo contributors. MIT License.
VersionInfoCompany=Ixo
VersionInfoDescription=Ixo Browser Setup
VersionInfoProductName=Ixo Browser
VersionInfoVersion={#AppNumVersion}
VersionInfoProductVersion={#AppNumVersion}
VersionInfoTextVersion={#AppVersion}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoCopyright=Copyright (c) Ixo contributors. MIT License.
AppPublisherURL=https://github.com/ixo-project/ixo
AppSupportURL=https://github.com/ixo-project/ixo/issues
DefaultDirName={autopf}\Ixo
DefaultGroupName=Ixo Browser
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir={#OutDir}
OutputBaseFilename=Ixo-Setup-{#AppVersion}-x64
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\..\assets\ixo.ico
LicenseFile=..\..\LICENSE
UninstallDisplayIcon={app}\ixo.ico
UninstallDisplayName=Ixo Browser
CloseApplications=force
CloseApplicationsFilter=ixo.exe
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "registerbrowser"; Description: "Register Ixo in Windows Default Apps (HTTP/HTTPS)"; GroupDescription: "System Integration"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Ixo Browser"; Filename: "{app}\ixo.exe"; WorkingDir: "{app}"; IconFilename: "{app}\ixo.ico"; AppUserModelID: "Ixo"
Name: "{group}\Uninstall Ixo Browser"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Ixo Browser"; Filename: "{app}\ixo.exe"; WorkingDir: "{app}"; IconFilename: "{app}\ixo.ico"; AppUserModelID: "Ixo"; Tasks: desktopicon

[Registry]
; Register Ixo as a standard Windows Default Web Browser (per-user or per-machine via HKA)
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo"; ValueType: string; ValueData: "Ixo Browser"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Ixo Browser"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Ultra-lightweight, private, native Rust web browser"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\ixo.ico,0"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "IxoURL"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "IxoURL"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "IxoHTML"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "IxoHTML"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo\DefaultIcon"; ValueType: string; ValueData: "{app}\ixo.ico,0"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ixo\shell\open\command"; ValueType: string; ValueData: """{app}\ixo.exe"" ""%1"""; Tasks: registerbrowser
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Ixo"; ValueData: "Software\Clients\StartMenuInternet\Ixo\Capabilities"; Flags: uninsdeletevalue; Tasks: registerbrowser

; ProgIDs for HTTP/HTTPS and HTML files
Root: HKA; Subkey: "Software\Classes\IxoURL"; ValueType: string; ValueData: "Ixo URL"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\IxoURL"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\IxoURL\DefaultIcon"; ValueType: string; ValueData: "{app}\ixo.ico,0"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\IxoURL\shell\open\command"; ValueType: string; ValueData: """{app}\ixo.exe"" ""%1"""; Tasks: registerbrowser

Root: HKA; Subkey: "Software\Classes\IxoHTML"; ValueType: string; ValueData: "Ixo HTML Document"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\IxoHTML\DefaultIcon"; ValueType: string; ValueData: "{app}\ixo.ico,0"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\IxoHTML\shell\open\command"; ValueType: string; ValueData: """{app}\ixo.exe"" ""%1"""; Tasks: registerbrowser

[Run]
Filename: "{app}\ixo.exe"; Description: "{cm:LaunchProgram,Ixo Browser}"; Flags: nowait postinstall skipifsilent
; The installer may run elevated (an install for all users); start Ixo as the signed-in user,
; never as administrator, or it opens a second, elevated browser that later launches cannot reach.
Filename: "{app}\ixo.exe"; Flags: nowait runasoriginaluser; Check: ShouldRelaunchSilent

[Code]
function ShouldRelaunchSilent: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:relaunch|0}') = '1');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    if MsgBox('Do you also want to remove your Ixo profile (history, bookmarks, settings, and vault)?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    begin
      DelTree(ExpandConstant('{localappdata}\ixo'), True, True, True);
      DelTree(ExpandConstant('{userappdata}\ixo'), True, True, True);
    end;
  end;
end;
