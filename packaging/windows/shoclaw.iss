; Shoclaw Browser - Windows Setup Wizard (Inno Setup 6+)
; Bundles ONLY the clean release binary + CEF runtime (never any user profile data).

#ifndef AppVersion
  #define AppVersion "1.0.0-beta"
#endif
#ifndef StageDir
  #define StageDir "..\..\dist\windows\stage"
#endif
#ifndef OutDir
  #define OutDir "..\..\dist\windows"
#endif

[Setup]
AppId={{8E9F4B6A-5D3E-4C4B-9C64-1F2A7D9B3E10}
AppName=Shoclaw Browser
AppVersion={#AppVersion}
AppVerName=Shoclaw Browser {#AppVersion}
AppPublisher=Shoclaw
AppPublisherURL=https://github.com/ryhndastra/shoclaw
AppSupportURL=https://github.com/ryhndastra/shoclaw/issues
DefaultDirName={autopf}\Shoclaw
DefaultGroupName=Shoclaw Browser
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir={#OutDir}
OutputBaseFilename=Shoclaw-Setup-{#AppVersion}-x64
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\..\assets\shoclaw.ico
UninstallDisplayIcon={app}\shoclaw.ico
UninstallDisplayName=Shoclaw Browser

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "registerbrowser"; Description: "Register Shoclaw in Windows Default Apps (HTTP/HTTPS)"; GroupDescription: "System Integration"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Shoclaw Browser"; Filename: "{app}\shoclaw.exe"; IconFilename: "{app}\shoclaw.ico"
Name: "{group}\Uninstall Shoclaw Browser"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Shoclaw Browser"; Filename: "{app}\shoclaw.exe"; IconFilename: "{app}\shoclaw.ico"; Tasks: desktopicon

[Registry]
; Register Shoclaw as a standard Windows Default Web Browser (per-user or per-machine via HKA)
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw"; ValueType: string; ValueData: "Shoclaw Browser"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Shoclaw Browser"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Ultra-lightweight, private, native Rust web browser"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\shoclaw.ico,0"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "ShoclawURL"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "ShoclawURL"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "ShoclawHTML"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "ShoclawHTML"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw\DefaultIcon"; ValueType: string; ValueData: "{app}\shoclaw.ico,0"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Shoclaw\shell\open\command"; ValueType: string; ValueData: """{app}\shoclaw.exe"" ""%1"""; Tasks: registerbrowser
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Shoclaw"; ValueData: "Software\Clients\StartMenuInternet\Shoclaw\Capabilities"; Flags: uninsdeletevalue; Tasks: registerbrowser

; ProgIDs for HTTP/HTTPS and HTML files
Root: HKA; Subkey: "Software\Classes\ShoclawURL"; ValueType: string; ValueData: "Shoclaw URL"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\ShoclawURL"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\ShoclawURL\DefaultIcon"; ValueType: string; ValueData: "{app}\shoclaw.ico,0"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\ShoclawURL\shell\open\command"; ValueType: string; ValueData: """{app}\shoclaw.exe"" ""%1"""; Tasks: registerbrowser

Root: HKA; Subkey: "Software\Classes\ShoclawHTML"; ValueType: string; ValueData: "Shoclaw HTML Document"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\ShoclawHTML\DefaultIcon"; ValueType: string; ValueData: "{app}\shoclaw.ico,0"; Tasks: registerbrowser
Root: HKA; Subkey: "Software\Classes\ShoclawHTML\shell\open\command"; ValueType: string; ValueData: """{app}\shoclaw.exe"" ""%1"""; Tasks: registerbrowser

[Run]
Filename: "{app}\shoclaw.exe"; Description: "{cm:LaunchProgram,Shoclaw Browser}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    if MsgBox('Do you also want to remove your Shoclaw profile (history, bookmarks, settings, and vault)?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    begin
      DelTree(ExpandConstant('{localappdata}\shoclaw'), True, True, True);
      DelTree(ExpandConstant('{userappdata}\shoclaw'), True, True, True);
    end;
  end;
end;
