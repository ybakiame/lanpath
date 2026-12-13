; Compile with Inno Setup 6 and /DAppVersion /DFileVersion from desktop-build.yaml.
#define AppExe "..\target\release\lanpath.exe"
#define AppId "com.ybakiame.lanpath"

[Setup]
AppId={#AppId}
AppName=Lanpath
AppVersion={#AppVersion}
AppPublisher=Lanpath Contributors
DefaultDirName={localappdata}\Programs\Lanpath
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\lanpath.exe
SetupIconFile=..\..\..\assets\icons\icon.ico
OutputDir=..\target\release
OutputBaseFilename=Lanpath-setup
VersionInfoVersion={#FileVersion}
VersionInfoProductTextVersion={#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Lanpath"; Filename: "{app}\lanpath.exe"; AppUserModelID: "{#AppId}"

[UninstallRun]
Filename: "{app}\lanpath.exe"; Parameters: "--nsh-unregister"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "LanpathUnregister"
