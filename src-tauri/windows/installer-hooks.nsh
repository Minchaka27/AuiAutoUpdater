; AuiUpdater custom NSIS installer hooks.
;
; This file is included by the Tauri NSIS template at file scope, right after
; the TAURIDIR define and before the product defines and any Section, so:
;   - functions, variables and sections declared here are valid;
;   - a Section declared here runs before the template's WebView2 and Install
;     sections (sections run in declaration order);
;   - LogicLib and x64.nsh macros (${If}, ${RunningX64}, ${Silent}, ...) are
;     already available: the template includes MUI2.nsh (which includes
;     LogicLib.nsh) and x64.nsh before this file. Do not !include them again
;     here, they have no include guard.
;
; All user-visible text is in English (project rule).

; WebView2 Runtime EdgeUpdate client GUID, as documented by Microsoft for
; runtime detection.
!define AUI_WEBVIEW2_GUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define AUI_WEBVIEW2_URL "https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download-section"

; Installed WebView2 Runtime version, empty when no runtime is detected.
Var AuiWebView2Version
; Set to 1 when a prerequisite message was already shown, so .onInstFailed
; does not show a second, redundant message.
Var AuiPrereqMessageShown

; Sets $AuiWebView2Version to the installed runtime version, or to an empty
; string when no runtime is detected. Mirrors the detection performed by the
; Tauri template (webview2.nsh) and by WebView2Loader.dll itself: per-machine
; runtime registered in the 32-bit registry view, then per-user runtime.
Function AuiDetectWebView2
  StrCpy $AuiWebView2Version ""
  ${If} ${RunningX64}
    ReadRegStr $AuiWebView2Version HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${AUI_WEBVIEW2_GUID}" "pv"
  ${Else}
    ReadRegStr $AuiWebView2Version HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\${AUI_WEBVIEW2_GUID}" "pv"
  ${EndIf}
  ${If} $AuiWebView2Version == ""
    ReadRegStr $AuiWebView2Version HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\${AUI_WEBVIEW2_GUID}" "pv"
  ${EndIf}
FunctionEnd

; Runs before every other section of the installer.
Section -AuiPrerequisites
  ; Windows 10 or later is required. Windows 11 reports major version 10.
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "CurrentMajorVersionNumber"
  ${If} $0 == ""
    ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\Windows NT\CurrentVersion" "CurrentMajorVersionNumber"
  ${EndIf}
  ${If} $0 != ""
  ${AndIf} $0 < 10
    StrCpy $AuiPrereqMessageShown 1
    MessageBox MB_OK|MB_ICONSTOP "AuiUpdater requires Windows 10 or later.$\nThis computer runs an older version of Windows.$\nInstallation will now exit."
    Abort
  ${EndIf}

  ; Highlight a missing WebView2 Runtime before the template's WebView2
  ; section tries to install it, so the user knows what is happening and
  ; can opt out to install it manually instead.
  Call AuiDetectWebView2
  ${If} $AuiWebView2Version == ""
    ${IfNot} ${Silent}
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "Microsoft Edge WebView2 Runtime was not detected on this computer.$\n$\nAuiUpdater needs it to display its interface. The installer will now try to install it automatically (internet connection required).$\n$\nSelect OK to continue, or Cancel to exit and install it manually from:$\n${AUI_WEBVIEW2_URL}" IDOK aui_prereq_webview2_continue
      StrCpy $AuiPrereqMessageShown 1
      Abort
      aui_prereq_webview2_continue:
    ${EndIf}
  ${EndIf}
SectionEnd

; Called when the installation is aborted, for example when the WebView2
; bootstrapper downloaded by the template fails. Explain the most common
; cause explicitly instead of leaving the user with a cryptic failure.
Function .onInstFailed
  ${If} $AuiPrereqMessageShown == 1
  ${OrIf} ${Silent}
    Return
  ${EndIf}
  Call AuiDetectWebView2
  ${If} $AuiWebView2Version == ""
    MessageBox MB_OK|MB_ICONEXCLAMATION "The installation could not complete because Microsoft Edge WebView2 Runtime is missing and could not be installed automatically (internet connection required).$\n$\nInstall it manually from:$\n${AUI_WEBVIEW2_URL}$\nor run 'winget install Microsoft.EdgeWebView2Runtime' in a terminal, then run this installer again."
  ${EndIf}
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  ; Ship WebView2Loader.dll next to the main binary. aui-updater.exe has a
  ; hard import dependency on it, but tauri-bundler does not include it in
  ; NSIS installers built for the windows-gnullvm target (the upstream
  ; "include if found" fix does not cover this target), which made the
  ; installed app fail at startup with "WebView2Loader.dll not found".
  ; src-tauri/build.rs stages the DLL at target\WebView2Loader.dll on every
  ; Windows build (it is extracted by the webview2-com-sys build script into
  ; its own OUT_DIR, not here). That target-root path is stable across
  ; profiles, so this File resolves for local debug builds and CI release
  ; builds alike (a hardcoded target\release path broke debug builds).
  ; Limit: builds with an explicit --target <triple> stage the DLL under
  ; target/<triple>\ instead; copy it to target\ manually before bundling
  ; such a build (see the note in src-tauri/build.rs).
  File "/oname=$INSTDIR\WebView2Loader.dll" "${TAURIDIR}\target\WebView2Loader.dll"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Final check: warn explicitly if the runtime is still missing (for
  ; example in update mode, where the template skips its WebView2 section),
  ; instead of letting the app fail at first launch.
  ${IfNot} ${Silent}
    Call AuiDetectWebView2
    ${If} $AuiWebView2Version == ""
      MessageBox MB_OK|MB_ICONEXCLAMATION "AuiUpdater was installed, but Microsoft Edge WebView2 Runtime is still missing.$\n$\nThe application will not start until it is installed. Install it from:$\n${AUI_WEBVIEW2_URL}$\nor run 'winget install Microsoft.EdgeWebView2Runtime' in a terminal."
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Remove the DLL copied by NSIS_HOOK_PREINSTALL so the install directory
  ; can be removed cleanly.
  Delete "$INSTDIR\WebView2Loader.dll"
!macroend
