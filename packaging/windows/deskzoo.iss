#ifndef MyAppVersion
  #error MyAppVersion must be passed with /DMyAppVersion=...
#endif

[Setup]
AppId={{7657882B-7ED8-4B05-A807-C26989493094}
AppName=DeskZoo
AppVersion={#MyAppVersion}
AppPublisher=khoai-tay-lab
AppPublisherURL=https://github.com/khoai-tay-lab/khoai-fish
DefaultDirName={localappdata}\deskzoo
DisableDirPage=yes
UsePreviousAppDir=no
DefaultGroupName=DeskZoo
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=deskzoo-setup
SetupIconFile=deskzoo.ico
UninstallDisplayIcon={app}\deskzoo.ico
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no

[Files]
Source: "..\..\target\release\deskzoo.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\deskzoo-ui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "deskzoo.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\DeskZoo"; Filename: "{app}\deskzoo-ui.exe"; IconFilename: "{app}\deskzoo.ico"
Name: "{autodesktop}\DeskZoo"; Filename: "{app}\deskzoo-ui.exe"; IconFilename: "{app}\deskzoo.ico"

[Run]
Filename: "{app}\deskzoo.exe"; Parameters: "--daemon"; Flags: nowait
Filename: "{app}\deskzoo-ui.exe"; Flags: nowait

[UninstallDelete]
Type: files; Name: "{userstartup}\deskzoo.bat"
