#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif
[Setup]
AppId=RustNotepad.Desktop
AppName=Rust Notepad
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Rust Notepad
DefaultGroupName=Rust Notepad
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=dist
OutputBaseFilename=Notepad-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\rust-notepad.exe
CloseApplications=yes
[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:" 
[Files]
Source: "target\release\rust-notepad.exe"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{userprograms}\Rust Notepad"; Filename: "{app}\rust-notepad.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\Rust Notepad"; Filename: "{app}\rust-notepad.exe"; WorkingDir: "{app}"; Tasks: desktopicon
[Run]
Filename: "{app}\rust-notepad.exe"; Description: "Launch Rust Notepad"; Flags: nowait postinstall skipifsilent
