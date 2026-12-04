[Setup]
AppName=VOX Smart Recorder & Transcription
AppVersion=0.1.0
DefaultDirName={localappdata}\VOX\bin
DefaultGroupName=VOX
OutputDir=Output
OutputBaseFilename=VOX-Setup-x64
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest

[Files]
Source: "..\core\target\x86_64-pc-windows-msvc\release\vox-core.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "setup-vox.ps1"; DestDir: "{app}"; Flags: ignoreversion

[Run]
Filename: "powershell.exe"; Parameters: "-ExecutionPolicy Bypass -File ""{app}\setup-vox.ps1"""; Description: "Executar configuração inicial (baixar modelo Whisper Small)"; Flags: postinstall nowait skipifsilent
