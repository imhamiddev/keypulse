[Setup]
AppId=KeyPulse
AppName=KeyPulse
AppVersion={#Version}
DefaultDirName={autopf}\KeyPulse
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
DisableWelcomePage=no
WizardStyle=modern dynamic
WizardImageFile=..\assets\wizard.bmp
WizardSmallImageFile=..\assets\small.bmp
WizardImageFileDynamicDark=..\assets\wizard.bmp
WizardSmallImageFileDynamicDark=..\assets\small-dark.bmp
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\keypulse.exe
AppMutex=KeyPulseMutex
OutputDir=..\out
OutputBaseFilename=KeyPulse-Setup
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
[Messages]
WelcomeLabel2=KeyPulse counts your clicks, key presses, PC-on time and app time. Only totals are saved, on this PC.
[Files]
Source: "..\target\release\keypulse.exe"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autoprograms}\KeyPulse"; Filename: "{app}\keypulse.exe"; AppUserModelID: "KeyPulse"
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "KeyPulse"; ValueData: """{app}\keypulse.exe"" --background"; Flags: uninsdeletevalue
[Run]
Filename: "{app}\keypulse.exe"; Description: "Start KeyPulse now"; Flags: nowait postinstall skipifsilent
Filename: "{app}\keypulse.exe"; Flags: nowait skipifnotsilent
