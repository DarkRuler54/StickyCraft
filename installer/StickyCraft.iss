; Compile with Inno Setup 7 from this folder or use build.py.
#ifndef ProductVersion
  #define ProductVersion "1.0.2"
#endif

[Setup]
AppName=StickyCraft
AppVersion={#ProductVersion}
AppPublisher=StickyCraft
VersionInfoVersion={#ProductVersion}.0
VersionInfoDescription=StickyCraft – Installation
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern dynamic
SetupIconFile=..\assets\stickycraft.ico
Compression=lzma2
SolidCompression=yes
DiskSpanning=no

#ifdef PayloadTest
; Separate install simulation. Never distribute this test executable.
AppId=StickyCraftPayloadTest
PrivilegesRequired=lowest
DefaultDirName={src}\payload
UsePreviousAppDir=no
CloseApplications=no
Uninstallable=no
CreateUninstallRegKey=no
OutputDir=.test
OutputBaseFilename=PayloadTest
#else
; Stable ID for all upgrades. Inno requests elevation before installation.
AppId={{49F9EF00-CCA7-40D8-8A94-9E2A3F25CA2C}
PrivilegesRequired=admin
DefaultDirName={autopf}\StickyCraft
UsePreviousAppDir=yes
DisableDirPage=auto
DisableWelcomePage=no
UninstallDisplayIcon={app}\StickyCraft.exe
CloseApplications=yes
RestartApplications=no
OutputDir=..\dist
OutputBaseFilename=StickyCraft-Setup-{#ProductVersion}-x64
#endif

[Languages]
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[Messages]
WelcomeLabel2=Der Assistent installiert [name/ver] für alle Benutzer dieses Computers.%n%nBitte schließen Sie StickyCraft vor der Installation. Ihre Notizen bleiben bei Updates und bei der Deinstallation im jeweiligen Windows-Profil erhalten.
FinishedLabel=Sie können StickyCraft über das Startmenü öffnen. Die Datenschutzhinweise finden Sie im Installationsordner.

[Files]
Source: "..\target\release\StickyCraft.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\DATENSCHUTZ.md"; DestDir: "{app}"; DestName: "Datenschutz.txt"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "Lizenz.txt"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

#ifndef PayloadTest
[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Icons]
Name: "{commonprograms}\StickyCraft"; Filename: "{app}\StickyCraft.exe"; WorkingDir: "{app}"
Name: "{commondesktop}\StickyCraft"; Filename: "{app}\StickyCraft.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Code]
function InitializeSetup(): Boolean;
var
  Installed: String;
  ExistingVersion, SetupVersion: Int64;
begin
  Result := True;
  if RegQueryStringValue(HKLM64,
      'Software\Microsoft\Windows\CurrentVersion\Uninstall\{49F9EF00-CCA7-40D8-8A94-9E2A3F25CA2C}_is1',
      'DisplayVersion', Installed) and
    StrToVersion(Installed, ExistingVersion) and
    StrToVersion('{#ProductVersion}', SetupVersion) and
    (ComparePackedVersion(ExistingVersion, SetupVersion) > 0) then
  begin
    SuppressibleMsgBox('Eine neuere Version von StickyCraft ist bereits installiert. ' +
      'Die Installation wird beendet.', mbError, MB_OK, IDOK);
    Result := False;
  end;
end;
#endif
