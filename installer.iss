#ifndef AppVersion
  #define AppVersion "0.2.1"
#endif
[Setup]
AppId=RustNotepad.Desktop
AppName=Rusty Notepad
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Rust Notepad
DefaultGroupName=Rusty Notepad
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=dist
OutputBaseFilename=Notepad-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\rust-notepad.exe
CloseApplications=yes
UsePreviousAppDir=yes
SetupIconFile=assets\rusty-notepad.ico
InfoBeforeFile=SECURITY-NOTICE.txt
[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:" 
[Files]
Source: "target\release\rust-notepad.exe"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{userprograms}\Rusty Notepad"; Filename: "{app}\rust-notepad.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\Rusty Notepad"; Filename: "{app}\rust-notepad.exe"; WorkingDir: "{app}"; Tasks: desktopicon
[InstallDelete]
Type: files; Name: "{userprograms}\Rust Notepad.lnk"
Type: files; Name: "{userdesktop}\Rust Notepad.lnk"
[Run]
Filename: "{app}\rust-notepad.exe"; Description: "Launch Rusty Notepad"; Flags: nowait postinstall skipifsilent
