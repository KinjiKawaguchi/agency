; The installer of the desktop app for Windows (Inno Setup 6, which the hosted Windows runners have). It is built by
; desktop/release/windows/package-installer.sh, which gives it these defines:
;
;   AppVersion   the version the installer shows (0.3.0, or 0.3.0+git1a2b3c4 for a build that is not of a release)
;   NumericVersion  the same as four numbers (0.3.0.0), for the file's version resource
;   SourceExe    the app's agency-desktop.exe
;   IconFile     the app's icon (desktop/packaging/agency-desktop.ico): the setup's, and the Start menu entry's
;   OutputDir    where the installer is written
;   OutputName   the installer's file name, without .exe
;
; Per person, no administrator: the program files go to %LOCALAPPDATA%\Programs\Agency, which an upgrade replaces in
; place. What the app keeps of a person's (under %LOCALAPPDATA%, decided by the app) is never installed and never removed
; here. The AppId is the identity that upgrades and uninstalls find the installed app by: it is never changed.

; x64compatible needs 6.3.
#if Ver < EncodeVer(6, 3, 0)
  #error Inno Setup 6.3 or later is needed
#endif
#ifndef AppVersion
  #error AppVersion is not defined
#endif
#ifndef NumericVersion
  #error NumericVersion is not defined
#endif
#ifndef SourceExe
  #error SourceExe is not defined
#endif
#ifndef IconFile
  #error IconFile is not defined
#endif
#ifndef OutputDir
  #error OutputDir is not defined
#endif
#ifndef OutputName
  #error OutputName is not defined
#endif

[Setup]
AppId={{5358E9EE-8EEA-4891-BD1D-A30506FD693E}
AppName=Agency
AppVersion={#AppVersion}
AppPublisher=Agency
DefaultDirName={autopf}\Agency
DefaultGroupName=Agency
DisableProgramGroupPage=yes
; Per person: {autopf} is %LOCALAPPDATA%\Programs, and the installer never asks for elevation. /ALLUSERS on its
; command line is not offered (PrivilegesRequiredOverridesAllowed is left unset).
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayName=Agency
UninstallDisplayIcon={app}\agency-desktop.ico
SetupIconFile={#IconFile}
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
; The product name and version that SignPath checks on a signed file (signpath-artifact-configuration.xml).
VersionInfoVersion={#NumericVersion}
VersionInfoProductVersion={#NumericVersion}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoProductName=Agency
VersionInfoDescription=Agency setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; An app that is running holds its exe: the installer closes it rather than failing half-way, and does not start it again.
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "agency-desktop.exe"; Flags: ignoreversion

Source: "{#IconFile}"; DestDir: "{app}"; DestName: "agency-desktop.ico"

[Icons]
; The entry's AppUserModelID is the app's (`APP_ID` in desktop/crates/desktop-notify): Windows shows a toast only for an
; app that a Start menu entry names so.
Name: "{autoprograms}\Agency"; Filename: "{app}\agency-desktop.exe"; IconFilename: "{app}\agency-desktop.ico"; AppUserModelID: "Agency.Desktop"
