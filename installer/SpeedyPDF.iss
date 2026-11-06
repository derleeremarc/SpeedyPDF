; Inno-Setup-Skript für SpeedyPDF
; Bauen: build-installer.ps1 im Projektordner ausführen

#define AppName "SpeedyPDF"
#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif
#define AppExe "SpeedyPDF.exe"
#define ProgId "SpeedyPDF.Document"
#define ThumbClsid "{{5B3F1E2A-8C4D-4F6A-9B21-7D0C6E4A9F13}"
#define ThumbIid "{{e357fccd-a995-4576-b01f-234630154e96}"

[Setup]
AppId={{6B0E4C8A-3F2D-4E1B-9A57-5D2C8E1F9A41}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=SpeedyPDF
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
SetupIconFile=..\assets\speedypdf.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
OutputDir=..\dist
OutputBaseFilename=SpeedyPDF-Setup-{#AppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=auto
CloseApplications=yes

[Languages]
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
de.DesktopIcon=Verknüpfung auf dem &Desktop erstellen
en.DesktopIcon=Create a &desktop shortcut
de.ExtraIcons=Zusätzliche Verknüpfungen:
en.ExtraIcons=Additional shortcuts:
de.SetDefault=SpeedyPDF als Standard-PDF-Programm festlegen (öffnet die Windows-Einstellungen)
en.SetDefault=Make SpeedyPDF the default PDF app (opens Windows Settings)
de.LaunchNow=SpeedyPDF jetzt starten
en.LaunchNow=Launch SpeedyPDF now
de.DocType=PDF-Dokument
en.DocType=PDF document
de.AppDesc=Schneller, schlanker PDF-Editor
en.AppDesc=Fast, lean PDF editor

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; GroupDescription: "{cm:ExtraIcons}"

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\vendor\pdfium\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion restartreplace uninsrestartdelete
; Vorschaubilder im Explorer (Explorer hält die DLL ggf. geladen -> Ersetzen beim Neustart)
Source: "..\thumbs\target\release\speedypdf_thumbs.dll"; DestDir: "{app}"; Flags: ignoreversion restartreplace uninsrestartdelete
; dezentes Dateisymbol für PDF-Dateien
Source: "..\assets\pdf-document.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\vendor\pdfium\LICENSE.txt"; DestDir: "{app}"; DestName: "PDFium-LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; ProgID
Root: HKA; Subkey: "Software\Classes\{#ProgId}"; ValueType: string; ValueName: ""; ValueData: "{cm:DocType}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\{#ProgId}"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "{cm:DocType}"
Root: HKA; Subkey: "Software\Classes\{#ProgId}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\pdf-document.ico"
Root: HKA; Subkey: "Software\Classes\{#ProgId}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""
; Vorschaubilder (Thumbnail Provider)
Root: HKA; Subkey: "Software\Classes\CLSID\{#ThumbClsid}"; ValueType: string; ValueName: ""; ValueData: "SpeedyPDF Vorschaubilder"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\CLSID\{#ThumbClsid}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: "{app}\speedypdf_thumbs.dll"
Root: HKA; Subkey: "Software\Classes\CLSID\{#ThumbClsid}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Apartment"
Root: HKA; Subkey: "Software\Classes\{#ProgId}\ShellEx\{#ThumbIid}"; ValueType: string; ValueName: ""; ValueData: "{#ThumbClsid}"
; auch für .pdf allgemein – nur, wenn noch kein anderes Programm Vorschaubilder liefert
Root: HKA; Subkey: "Software\Classes\.pdf\ShellEx\{#ThumbIid}"; ValueType: string; ValueName: ""; ValueData: "{#ThumbClsid}"; Flags: uninsdeletekey; Check: NoOtherThumbnailProvider
; "Öffnen mit"
Root: HKA; Subkey: "Software\Classes\.pdf\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".pdf"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""
; Registrierung für "Standard-Apps"
Root: HKA; Subkey: "Software\{#AppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\{#AppName}\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#AppName}"
Root: HKA; Subkey: "Software\{#AppName}\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{cm:AppDesc}"
Root: HKA; Subkey: "Software\{#AppName}\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\{#AppExe},0"
Root: HKA; Subkey: "Software\{#AppName}\Capabilities\FileAssociations"; ValueType: string; ValueName: ".pdf"; ValueData: "{#ProgId}"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#AppName}"; ValueData: "Software\{#AppName}\Capabilities"; Flags: uninsdeletevalue
; App Paths (Start → "SpeedyPDF")
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppExe}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExe}"; Flags: uninsdeletekey

[Run]
Filename: "{app}\{#AppExe}"; Parameters: "--set-default"; Description: "{cm:SetDefault}"; Flags: postinstall nowait skipifsilent
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchNow}"; Flags: postinstall nowait skipifsilent unchecked

[Code]
function NoOtherThumbnailProvider: Boolean;
var
  Existing: String;
begin
  Result := True;
  if RegQueryStringValue(HKA, 'Software\Classes\.pdf\ShellEx\{e357fccd-a995-4576-b01f-234630154e96}', '', Existing) then
    Result := (Existing = '') or (CompareText(Existing, '{5B3F1E2A-8C4D-4F6A-9B21-7D0C6E4A9F13}') = 0);
end;
