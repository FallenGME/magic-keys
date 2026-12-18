; Inno Setup - installiert pro Benutzer (kein Admin noetig), damit sich die Exe selbst aktualisieren kann.
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{6D3A0B7E-5C1F-4E5B-9A52-7B1D2E0F4C11}
AppName=Magic Keys
AppVersion={#AppVersion}
AppPublisher=FallenGME
AppPublisherURL=https://github.com/FallenGME/magic-keys
DefaultDirName={autopf}\RGB Studio
DefaultGroupName=RGB Studio
PrivilegesRequired=lowest
UninstallDisplayIcon={app}\rgb-studio.exe
OutputDir=..\target\installer
SetupIconFile=..\assets\icon.ico
OutputBaseFilename=Magic-Keys-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\release\rgb-studio.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Magic Keys"; Filename: "{app}\rgb-studio.exe"
Name: "{group}\Magic Keys deinstallieren"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Magic Keys"; Filename: "{app}\rgb-studio.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\rgb-studio.exe"; Description: "{cm:LaunchProgram,Magic Keys}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Reste der Selbst-Updates
Type: files; Name: "{app}\rgb-studio.exe.old"
Type: files; Name: "{app}\rgb-studio.exe.new"

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    if MsgBox('Auch deine gespeicherten Einstellungen (LED-Zuordnung, Profile) löschen?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(ExpandConstant('{userappdata}\RGB Studio'), True, True, True);
end;
