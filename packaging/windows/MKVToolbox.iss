#ifndef StageDir
  #error StageDir deve apontar para os arquivos preparados para distribuicao.
#endif
#ifndef OutputDir
  #error OutputDir deve apontar para a pasta de saida.
#endif
#ifndef AppVersion
  #error AppVersion deve conter a versao do aplicativo.
#endif

[Setup]
AppId={{8B182D6A-5275-4D9F-B2CD-83D9A9DE315E}
AppName=MKVToolbox
AppVersion={#AppVersion}
AppPublisher=MKVToolbox
AppPublisherURL=https://github.com/rvero/MKVToolbox
DefaultDirName={autopf}\MKVToolbox
DefaultGroupName=MKVToolbox
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=MKVToolbox-Windows-x86_64-Setup
SetupIconFile=..\..\assets\icons\app-icon.ico
UninstallDisplayIcon={app}\MKVToolbox.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "portugues"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "Criar atalho na area de trabalho"; GroupDescription: "Atalhos:"

[Files]
Source: "{#StageDir}\MKVToolbox.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\THIRD-PARTY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENCA-CLDR.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE-LUCIDE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\ferramentas\*"; DestDir: "{app}\ferramentas"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\..\themes\*.txt"; DestDir: "{app}\themes"; Flags: onlyifdoesntexist uninsneveruninstall

[Icons]
Name: "{group}\MKVToolbox"; Filename: "{app}\MKVToolbox.exe"
Name: "{autodesktop}\MKVToolbox"; Filename: "{app}\MKVToolbox.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\MKVToolbox.exe"; Description: "Abrir MKVToolbox"; Flags: nowait postinstall skipifsilent
