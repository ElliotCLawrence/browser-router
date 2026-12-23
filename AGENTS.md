# AGENTS.md

Instructions for AI coding agents helping a user **install and configure** `browser-router` (Windows, Linux, or macOS) or **develop** this repository.

## 1. Guided End-User Setup

When a user asks you to install or set up `browser-router`, detect their OS first and follow the steps below in order.

### 1.1 Detect Installed Browsers & Profiles
Before writing `rules.json`, inspect what is actually installed rather than guessing paths or profile names.

- **Windows (PowerShell):**
  ```powershell
  @(
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
    "$env:ProgramFiles\Mozilla Firefox\firefox.exe",
    "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe",
    "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\BraveSoftware\Brave-Browser\Application\brave.exe"
  ) | Where-Object { Test-Path $_ }

  $localState = "$env:LOCALAPPDATA\Google\Chrome\User Data\Local State"
  if (Test-Path $localState) {
    $data = Get-Content -Raw $localState | ConvertFrom-Json
    $data.profile.info_cache.PSObject.Properties | ForEach-Object {
      [PSCustomObject]@{ Directory = $_.Name; Name = $_.Value.name; Shortcut = $_.Value.shortcut_name }
    }
  }
  ```
- **macOS:** Check `/Applications/*.app/Contents/MacOS/*` (use the direct binary inside `Contents/MacOS/` for Chromium browsers—not `open -a`—so `--profile-directory` opens a tab in the existing profile window) and inspect `~/Library/Application Support/Google/Chrome/Local State` (`profile.info_cache`).
- **Linux:** Check `which google-chrome chromium firefox brave-browser microsoft-edge` and inspect `~/.config/google-chrome/Local State` (`profile.info_cache`) or `~/.mozilla/firefox/profiles.ini`.

> **Important:** Never hardcode `--profile-directory=Default` without checking `Local State` first. If the user's running work window is `Profile 1` (or `Profile 2`, etc.), passing `Default` opens a separate blank Chrome window instead of a new tab in their existing window.

### 1.2 Ask the User for Routing Preferences
Confirm:
- Which browser (and profile, if Chrome) should be the **fallback `default`**.
- Which **source apps** (e.g., `slack`, `ms-teams`, `outlook`, `code`; on macOS bundle IDs like `com.tinyspeck.slackmacgap` also work) and/or **domain wildcards** (e.g., `*.atlassian.net`) should route to which browser/profile.
- Whether they want compound rules (e.g., *only* `*.atlassian.net` links from `slack` → work Chrome).
- Whether they want **keyboard modifier-key overrides** (Windows & macOS), e.g., `"modifiers": ["alt"]` → personal browser, `"modifiers": ["shift"]` → work browser, or chords like `"ctrl+shift"`. Note that some apps intercept `Alt+Click` (for example, Slack marks messages unread on `Alt+Click`), so `ctrl`, `shift`, or `ctrl+shift` are good alternatives if that gets in the way.
- Remember that rules are evaluated **top-to-bottom (first match wins)**, so place modifier-key overrides and specific domain overrides (e.g., YouTube links → Firefox) *above* broader catch-all source rules (e.g., all Slack links → Chrome).

### 1.3 Install to a Permanent Folder
Never leave the registered binary inside a temporary folder, Downloads, or `target/release`.

- **Preferred (no Rust required):** Download the release archive for the user's OS from `https://github.com/ElliotCLawrence/browser-router/releases/latest` (optionally verify against `SHA256SUMS.txt`).
- **From source:** Run `cargo test --workspace --locked && cargo build --workspace --release --locked` (on Linux, install `libasound2-dev libgtk-3-dev libssl-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev` first).
- **Target locations:**
  - **Windows:** Copy both `browser-router.exe` and `browser-router-gui.exe` to `%LOCALAPPDATA%\BrowserRouter`. Optionally create a Start Menu shortcut at `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Browser Router.lnk` pointing to `%LOCALAPPDATA%\BrowserRouter\browser-router-gui.exe`:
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
  - **Linux:** Copy `browser-router` and `browser-router-gui` to `~/.local/bin/` (`chmod +x`), config goes in `~/.config/browser-router/rules.json`.
  - **macOS:** Run `./target/release/browser-router --register --open-settings` (copies the binary into `~/Applications/BrowserRouter.app/Contents/MacOS/browser-router`), config goes in `~/Library/Application Support/BrowserRouter/rules.json`.

### 1.4 Create & Validate `rules.json`
Write `rules.json` to the platform default config path (or run `browser-router --init-config` to generate a platform-appropriate starter) and keep `"log_file": "browser-router.log"` enabled initially so real link clicks can be inspected.

Dry-run at least one matching rule and one fallback case:
- **Windows (PowerShell):**
  ```powershell
  $exe = "$env:LOCALAPPDATA\BrowserRouter\browser-router.exe"
  $cfg = "$env:LOCALAPPDATA\BrowserRouter\rules.json"
  Get-Content -Raw $cfg | ConvertFrom-Json | Out-Null

  $out = "$env:TEMP\br-test.txt"
  Start-Process -FilePath $exe -ArgumentList @('--test-url','https://myteam.atlassian.net/wiki','--source','slack','--config',$cfg) -NoNewWindow -Wait -PassThru -RedirectStandardOutput $out | Out-Null
  Get-Content -Raw $out
  Remove-Item -Force -ErrorAction SilentlyContinue $out
  ```
  > **PowerShell gotcha:** `browser-router.exe` uses `windows_subsystem = "windows"`, so bare invocation (`& $exe --test-url ...`) will not wait for or print stdout. Use `Start-Process -Wait -RedirectStandardOutput` (or pipe).
- **Linux / macOS:**
  ```bash
  browser-router --test-url "https://myteam.atlassian.net/wiki" --source slack --modifier alt
  ```

### 1.5 Register as Default Browser (No Admin/Root Rights)
- **Windows:** Run `& "$env:LOCALAPPDATA\BrowserRouter\browser-router.exe" --register --open-settings`, then ask the user to select **Browser Router** for **HTTP** and **HTTPS** in **Settings → Apps → Default apps** (Windows protects the `UserChoice` hash).
- **Linux:** Run `~/.local/bin/browser-router --register` (writes `~/.local/share/applications/browser-router.desktop` and updates `xdg-settings`/`xdg-mime`).
- **macOS:** Run `browser-router --register --open-settings`, then ask the user to select **Browser Router** in **System Settings → Desktop & Dock → Default web browser**.

### 1.6 Verify End-to-End & Optional Cleanup
- Ask the user to click a link from each relevant source app (e.g., Slack → expected browser/profile tab, another app → fallback default browser).
- If a rule does not match as expected, inspect `browser-router.log` (or the **Recent Clicks** tab in `browser-router-gui`) for the recorded `fg`, `parent`, `title`, and `rule`, then adjust `rules.json` directly or via the GUI (no rebuild or re-registration required).
- Remind the user that `browser-router-gui` does **not** run in the background—they only need to open it when changing rules, testing URLs, or checking logs.
- Once everything works, offer to set `"log_file": null` (or remove the key) in `rules.json` to disable logging.

---

## 2. Development & Architecture

### Workspace Layout
- `crates/core` (`browser-router-core`) — Shared library:
  - `src/config.rs` — `rules.json` schema, platform default paths, discovery, load/save, validation, `{url}` placeholder handling.
  - `src/source.rs` — Platform source detection: Win32 (`GetForegroundWindow` + Toolhelp + `GetAsyncKeyState` modifiers), Linux (`/proc` + Hyprland/Sway/X11), macOS (`NSWorkspace.frontmostApplication` + `NSEvent.modifierFlags` + `ps`).
  - `src/matcher.rs` — Case-insensitive iterative wildcard matcher (`*`, `?`), `http`/`https` validation, modifier-key chord matching, compound AND rule evaluation, unit tests.
  - `src/registry.rs` — Per-user registration: Windows `HKCU`, Linux XDG `.desktop`, macOS `BrowserRouter.app` + `lsregister`.
  - `src/browsers.rs` — Installed browser and Chromium `Local State` / Firefox `profiles.ini` auto-detection on Windows, Linux, and macOS.
  - `src/log_parser.rs` — Parser and reader for `browser-router.log` entries.
- `crates/router` (`browser-router`) — Lightweight CLI router binary (~530 KB, zero GUI deps); includes `NSApplicationDelegate::application:openURLs:` Apple Event handler on macOS.
- `crates/gui` (`browser-router-gui`) — Native `egui`/`eframe` configuration GUI (Rules, Browsers & Profiles, Test Rules, Recent Clicks, Setup & Registration).

### Build & Test Commands
```bash
cargo test --workspace --locked
cargo build --workspace --release --locked
```

### Invariants & Guardrails
- Keep `#![cfg_attr(not(test), windows_subsystem = "windows")]` in both `crates/router/src/main.rs` and `crates/gui/src/main.rs` so link clicks never flash a console window or steal foreground focus on Windows.
- Keep GUI dependencies strictly inside `crates/gui` so `browser-router` stays tiny and instant on every link click.
- Always call `source::detect_source()` **before** reading config files or doing disk I/O in normal URL routing mode (and before starting `NSApplication::run()` on macOS).
- Keep strict `http`/`https` scheme validation in `matcher::validate_http_url` to prevent CLI flag injection.
- Never commit personal `rules.json` files or `*.log` files (both are gitignored).
- Do not modify `Cargo.lock` needlessly; CI and Release workflows build with `--locked`.
