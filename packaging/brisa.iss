[Setup]
AppId=local.brisa.descargas
AppName=Brisa
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\Brisa
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\icons\Brisa.ico
UninstallDisplayIcon={app}\Brisa.exe
OutputBaseFilename=Brisa-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "{#Source}\Brisa.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\Brisa.txt"; DestDir: "{app}"
Source: "{#Source}\ThirdParty.txt"; DestDir: "{app}"

[Icons]
Name: "{autoprograms}\Brisa"; Filename: "{app}\Brisa.exe"
