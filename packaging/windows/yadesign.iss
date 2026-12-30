; YA! Design for Windows: one installer for every 64-bit PC. It carries YA! Design built for x64
; (Intel and AMD) and for ARM64 (Snapdragon and other ARM PCs), sees which processor the PC has
; and installs only the one made for it. Compiled with Inno Setup 6.3 or later by
; build-installer.ps1 (or the GitHub build), which passes the version and build (Cargo.toml and
; BUILD.txt, as YA! Design's About window shows them):
;   ISCC.exe /DAppVersion=1.0-A20261229-1 packaging\windows\yadesign.iss
; Paths are relative to this file; the programs and the icons must be built first (the
; program's own icon is inside YADesign.exe: build.rs puts assets/yadesign.ico there).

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
UninstallDisplayIcon={app}\yadesign.ico
UninstallDisplayName=YA! Design
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
; It registers its documents' kind and icon (below): Explorer is told to show them.
ChangesAssociations=yes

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
; The icons Explorer shows for YA! Design's documents (.presscraft) and libraries (.ydl).
Source: "{#Root}\target\dist\windows\icons\yadesign-document.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\target\dist\windows\icons\yadesign-library.ico"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
; YA! Design's libraries (.ydl): «Librería de YA! Design», with their icon, opened with YA! Design.
Root: HKA; Subkey: "Software\Classes\.ydl"; ValueType: string; ValueName: ""; ValueData: "YADesign.Libreria"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.ydl\OpenWithProgids"; ValueType: string; ValueName: "YADesign.Libreria"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\YADesign.Libreria"; ValueType: string; ValueName: ""; ValueData: "Librería de YA! Design"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\YADesign.Libreria\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\yadesign-library.ico,0"
Root: HKA; Subkey: "Software\Classes\YADesign.Libreria\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\YADesign.exe"" ""%1"""
; YA! Design's own documents (.presscraft): «Documento de YA! Design», with their icon, opened
; with YA! Design by a double click. Removed with the app.
Root: HKA; Subkey: "Software\Classes\.presscraft"; ValueType: string; ValueName: ""; ValueData: "YADesign.Documento"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.presscraft\OpenWithProgids"; ValueType: string; ValueName: "YADesign.Documento"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\YADesign.Documento"; ValueType: string; ValueName: ""; ValueData: "Documento de YA! Design"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\YADesign.Documento\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\yadesign-document.ico,0"
Root: HKA; Subkey: "Software\Classes\YADesign.Documento\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\YADesign.exe"" ""%1"""
; The app in «Abrir con» for the PDF, SVG, EPS, AI and pictures it opens (their own app stays
; the one that opens them), with its name and icon.
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "YA! Design"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\yadesign.ico,0"
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\YADesign.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".presscraft"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".pdf"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".svg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".eps"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".ai"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".png"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".jpg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".jpeg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".tif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".tiff"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\YADesign.exe\SupportedTypes"; ValueType: string; ValueName: ".webp"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.pdf\OpenWithList\YADesign.exe"; ValueType: none; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\.svg\OpenWithList\YADesign.exe"; ValueType: none; Flags: uninsdeletekey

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
