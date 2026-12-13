; YA! Design for Windows: one installer for every 64-bit PC. It carries YA! Design built for x64
; (Intel and AMD) and for ARM64 (Snapdragon and other ARM PCs), sees which processor the PC has
; and installs only the one made for it. Compiled with Inno Setup 6.3 or later by
; build-installer.ps1 (or the GitHub build), which passes the version:
;   ISCC.exe /DAppVersion=0.2.0 packaging\windows\yadesign.iss
; Paths are relative to this file; the programs and the icon must be built first.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#define Root "..\.."

[Setup]
; The same AppId as when the app was called PressCraft: installing it upgrades that installation
; (in its folder, with its uninstall entry renamed).
AppId={{6E1F3B2C-5A4D-4C8E-9B7A-2D3F1E0C9A51}
AppName=YA! Design
AppVersion={#AppVersion}
AppVerName=YA! Design {#AppVersion}
AppPublisher=YA! Design
AppComments=Ilustración, maquetación y fotografía en una sola app
DefaultDirName={autopf}\YA! Design
DefaultGroupName=YA! Design
DisableProgramGroupPage=yes
; Installs for every user (with the administrator's permission) or, if chosen, only for this one.
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=commandline dialog
; Only 64-bit Windows 10 or 11 on x64 or ARM64; installed as a 64-bit program on both.
ArchitecturesAllowed=x64compatible or arm64
ArchitecturesInstallIn64BitMode=x64compatible or arm64
MinVersion=10.0
OutputDir={#Root}\target\dist
OutputBaseFilename=YA-Design-{#AppVersion}-Windows-Setup
SetupIconFile={#Root}\target\dist\windows\icons\yadesign.ico
UninstallDisplayIcon={app}\YADesign.exe
UninstallDisplayName=YA! Design
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; Exactly one of the two programs is installed, as YADesign.exe.
Source: "{#Root}\target\x86_64-pc-windows-msvc\release\YADesign.exe"; DestDir: "{app}"; Check: InstallX64; Flags: ignoreversion
Source: "{#Root}\target\aarch64-pc-windows-msvc\release\YADesign.exe"; DestDir: "{app}"; Check: InstallArm64; Flags: ignoreversion
Source: "{#Root}\target\dist\windows\icons\yadesign.ico"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; What an installation made when the app was called PressCraft (the same AppId): its program, icon
; and shortcuts, replaced by the ones above.
Type: files; Name: "{app}\PressCraft.exe"
Type: files; Name: "{app}\presscraft.ico"
Type: files; Name: "{autoprograms}\PressCraft.lnk"
Type: files; Name: "{autodesktop}\PressCraft.lnk"

[Icons]
Name: "{autoprograms}\YA! Design"; Filename: "{app}\YADesign.exe"; IconFilename: "{app}\yadesign.ico"; Comment: "Ilustración, maquetación y fotografía"
Name: "{autodesktop}\YA! Design"; Filename: "{app}\YADesign.exe"; IconFilename: "{app}\yadesign.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\YADesign.exe"; Description: "{cm:LaunchProgram,YA! Design}"; Flags: nowait postinstall skipifsilent

[Code]
// The PC's own processor decides: ARM64 PCs get the ARM64 build (they could run the x64 one
// only through emulation, more slowly); every other 64-bit PC gets the x64 build.
function InstallArm64: Boolean;
begin
  Result := Is64BitInstallMode and (ProcessorArchitecture = paArm64);
end;

function InstallX64: Boolean;
begin
  Result := Is64BitInstallMode and (ProcessorArchitecture <> paArm64);
end;
