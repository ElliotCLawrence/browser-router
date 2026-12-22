# AGENTS.md

Instructions for AI coding agents helping a user **install and configure** `browser-router` on Windows or **develop** this repository.

## 1. Guided End-User Setup (Windows)

When a user asks you to install or set up `browser-router` on their Windows machine, follow these steps in order:

### 1.1 Detect Installed Browsers & Chrome Profiles
Before writing `rules.json`, inspect what is actually installed rather than guessing paths or profile names:

```powershell
# Detect common browser executables
@(
  "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
  "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
  "$env:ProgramFiles\Mozilla Firefox\firefox.exe",
  "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe",
  "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
  "$env:ProgramFiles\BraveSoftware\Brave-Browser\Application\brave.exe"
) | Where-Object { Test-Path $_ }

# Inspect Chrome profile directories and display names
$localState = "$env:LOCALAPPDATA\Google\Chrome\User Data\Local State"
if (Test-Path $localState) {
  $data = Get-Content -Raw $localState | ConvertFrom-Json
  $data.profile.info_cache.PSObject.Properties | ForEach-Object {
    [PSCustomObject]@{ Directory = $_.Name; Name = $_.Value.name; Shortcut = $_.Value.shortcut_name }
  }
}
```

> **Important:** Never hardcode `--profile-directory=Default` without checking `Local State` first. If the user's running work window is `Profile 1` (or `Profile 2`, etc.), passing `Default` opens a separate blank Chrome window instead of a new tab in their existing window.

### 1.2 Ask the User for Routing Preferences
Confirm:
- Which browser (and profile, if Chrome) should be the **fallback `default`**.
- Which **source apps** (e.g., `slack`, `ms-teams`, `outlook`, `code`) and/or **domain wildcards** (e.g., `*.atlassian.net`) should route to which browser/profile.
- Whether they want compound rules (e.g., *only* `*.atlassian.net` links from `slack` → work Chrome).

### 1.3 Install to a Permanent Folder
Install the binaries to **`%LOCALAPPDATA%\BrowserRouter`**. Never leave the registered `.exe` inside a temporary folder, Downloads, or `target\release`.

- **Preferred (no Rust required):** Download `browser-router-windows-x86_64.zip` (or both `browser-router.exe` and `browser-router-gui.exe`) from the latest GitHub Release (`https://github.com/ElliotCLawrence/browser-router/releases/latest`) into `%LOCALAPPDATA%\BrowserRouter`. Optionally verify against `SHA256SUMS.txt`.
- **From source (if Rust is installed or user prefers building locally):**
  ```powershell
  cargo test --workspace --locked
  cargo build --workspace --release --locked
  $dest = "$env:LOCALAPPDATA\BrowserRouter"
  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  Copy-Item .\target\release\browser-router.exe $dest -Force
  Copy-Item .\target\release\browser-router-gui.exe $dest -Force
  ```
- **Optional Start Menu shortcut (recommended for the GUI):** Create a shortcut so the user can open `browser-router-gui.exe` anytime to tweak rules without running anything in the background:
  ```powershell
  $dest = "$env:LOCALAPPDATA\BrowserRouter"
  $shortcutPath = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Browser Router.lnk"
  $wshell = New-Object -ComObject WScript.Shell
  $shortcut = $wshell.CreateShortcut($shortcutPath)
  $shortcut.TargetPath = "$dest\browser-router-gui.exe"
  $shortcut.WorkingDirectory = $dest
  $shortcut.Description = "Configure Browser Router rules, browsers, and profiles"
  $shortcut.Save()
  ```

### 1.4 Create & Validate `rules.json`
Write `%LOCALAPPDATA%\BrowserRouter\rules.json` based on `rules.example.json` and the user's answers. Keep `"log_file": "browser-router.log"` enabled initially so real link clicks can be inspected.

Validate the JSON and dry-run at least one matching rule and one fallback case:

```powershell
$exe = "$env:LOCALAPPDATA\BrowserRouter\browser-router.exe"
$cfg = "$env:LOCALAPPDATA\BrowserRouter\rules.json"
Get-Content -Raw $cfg | ConvertFrom-Json | Out-Null

$out = "$env:TEMP\br-test.txt"
Start-Process -FilePath $exe -ArgumentList @('--test-url','https://myteam.atlassian.net/wiki','--source','slack','--config',$cfg) -NoNewWindow -Wait -PassThru -RedirectStandardOutput $out | Out-Null
Get-Content -Raw $out
Remove-Item -Force -ErrorAction SilentlyContinue $out
```

> **PowerShell gotcha:** `browser-router.exe` is compiled with `windows_subsystem = "windows"`, so bare invocation in PowerShell (`& $exe --test-url ...`) will not wait for or print stdout. Use `Start-Process -Wait -RedirectStandardOutput` (or pipe) when capturing CLI output.

### 1.5 Register Without Admin Rights
Run:

```powershell
& "$env:LOCALAPPDATA\BrowserRouter\browser-router.exe" --register --open-settings
```

Then ask the user to complete the **one manual Windows step**: in **Settings → Apps → Default apps**, locate **Browser Router** and set it as the default for **HTTP** and **HTTPS**. (Windows intentionally protects the `UserChoice` hash and blocks silent programmatic changes.)

### 1.6 Verify End-to-End & Optional Cleanup
- Ask the user to click a link from each relevant source app (e.g., Slack → expected browser/profile tab, another app → fallback default browser).
- If a rule does not match as expected, inspect `%LOCALAPPDATA%\BrowserRouter\browser-router.log` (or the **Recent Clicks** tab in `browser-router-gui.exe`) for the recorded `fg`, `parent`, `title`, and `rule`, then adjust `rules.json` directly or via the GUI (no rebuild or re-registration required).
- Remind the user that `browser-router-gui.exe` does **not** run in the background—they only need to open it from the Start Menu (**Browser Router**) whenever they want to edit rules, test URLs, or check logs.
- Once everything works, offer to set `"log_file": null` (or remove the key) in `rules.json` to disable logging.

---

## 2. Development & Architecture

### Workspace Layout
- `crates/core` (`browser-router-core`) — Shared library:
  - `src/config.rs` — `rules.json` schema, discovery, load/save, validation, `{url}` placeholder handling.
  - `src/source.rs` — Foreground window process/title detection (`GetForegroundWindow`, `QueryFullProcessImageNameW`) and ancestor chain walk skipping Windows shell brokers (`explorer.exe`, `runtimebroker.exe`, etc.).
  - `src/matcher.rs` — Case-insensitive iterative wildcard matcher (`*`, `?`), `http`/`https` validation, compound AND rule evaluation, unit tests.
  - `src/registry.rs` — `HKEY_CURRENT_USER` registration/unregistration (`BrowserRouterURL`, `StartMenuInternet\BrowserRouter`, `RegisteredApplications`) and `SHChangeNotify`.
  - `src/browsers.rs` — Installed browser and Chromium `Local State` / Firefox `profiles.ini` auto-detection.
  - `src/log_parser.rs` — Parser and reader for `browser-router.log` entries.
- `crates/router` (`browser-router`) — Lightweight CLI router binary (~520 KB, zero GUI deps) with console attachment for interactive flags.
- `crates/gui` (`browser-router-gui`) — Native `egui`/`eframe` configuration GUI (Rules, Browsers & Profiles, Test Rules, Recent Clicks, Setup & Registration).

### Build & Test Commands
```powershell
cargo test --workspace --locked
cargo build --workspace --release --locked
```

### Invariants & Guardrails
- Keep `#![cfg_attr(not(test), windows_subsystem = "windows")]` in both `crates/router/src/main.rs` and `crates/gui/src/main.rs` so link clicks never flash a console window or steal foreground focus before source detection.
- Keep GUI dependencies strictly inside `crates/gui` so `browser-router.exe` stays tiny and instant on every link click.
- Always call `source::detect_source()` **before** reading config files or doing disk I/O in normal URL routing mode.
- Keep strict `http`/`https` scheme validation in `matcher::validate_http_url` to prevent CLI flag injection.
- Never commit personal `rules.json` files or `*.log` files (both are gitignored).
- Do not modify `Cargo.lock` needlessly; CI and Release workflows build with `--locked`.
