# Browser Router

A lightweight, native cross-platform browser router CLI (and optional `egui` configuration GUI) written in Rust for **Windows**, **Linux**, and **macOS**. Set it as your default browser for `http`/`https` links and route them based on **source application**, **foreground window title**, **domain wildcards**, and **full URL wildcards**.

- **Zero background usage:** Runs on demand for a few milliseconds when an external app opens a link, then exits (0 MB RAM / 0% CPU when idle).
- **No console flash:** Compiled as a Windows GUI subsystem binary on Windows and an `LSUIElement` bundle (`BrowserRouter.app`) on macOS.
- **No admin/root rights required:** Registers per-user on all three OSes (`HKCU` on Windows, XDG `.desktop` on Linux, `~/Applications/BrowserRouter.app` on macOS).
- **Compound rules:** Match source apps (e.g. `slack`, or macOS bundle IDs like `com.tinyspeck.slackmacgap`), window titles, domains (e.g. `*.atlassian.net`), and full URLs individually or combined with AND logic.
- **Profile & CLI flag support:** Pass flags like Chrome's `--profile-directory=Profile 1` or `--app={url}`.
- **Tiny router binary:** ~530 KB release executable (`browser-router`) with zero GUI overhead on link clicks, plus an optional native `egui` configuration GUI (`browser-router-gui`).

## Platform Support Matrix

| Platform | Default Browser Registration | Source App Detection | Default Config Path |
|---|---|---|---|
| **Windows** | `HKCU` registry + Default Apps | `GetForegroundWindow` + title + parent chain | `%LOCALAPPDATA%\BrowserRouter\rules.json` |
| **Linux** | `~/.local/share/applications/browser-router.desktop` + `xdg-settings`/`xdg-mime` | `/proc` parent chain (all) + Hyprland/Sway/X11 active window & title | `~/.config/browser-router/rules.json` |
| **macOS** | `~/Applications/BrowserRouter.app` (`LSUIElement`) + Launch Services (`application:openURLs:`) | `NSWorkspace.frontmostApplication` (app name + bundle ID) + `ps` parent chain | `~/Library/Application Support/BrowserRouter/rules.json` |

> **Notes:**
> - **Linux (Wayland):** GNOME/KDE Wayland block generic active-window inspection for security, so rules on those desktops rely on `/proc` parent process matching + domain/URL rules. Hyprland, Sway, and X11 expose both active app class and window title.
> - **macOS:** Unsigned `.app` bundles built locally work directly. When routing to Chrome with a specific profile on macOS, use the direct binary path (`/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`) rather than `open -a` so Chrome opens a new tab in your existing profile window instead of discarding flags.

## Quick Start

### Option A: Set Up with an AI Agent

Paste this prompt into an AI coding agent (Antigravity, Claude Code, Codex, Cursor, Copilot, etc.):

> Install and configure https://github.com/ElliotCLawrence/browser-router on my machine following its `AGENTS.md`.

This repository includes [AGENTS.md](AGENTS.md), [CLAUDE.md](CLAUDE.md), and an Agent Skills workflow at [.agents/skills/setup-browser-router/SKILL.md](.agents/skills/setup-browser-router/SKILL.md).

### Option B: Download a Release

Download the archive for your platform from [Releases](https://github.com/ElliotCLawrence/browser-router/releases):
- **Windows:** `browser-router-windows-x86_64.zip`
- **Linux:** `browser-router-linux-x86_64.tar.gz`
- **macOS (Apple Silicon):** `browser-router-macos-aarch64.tar.gz`

Extract to a permanent folder, copy/rename `rules.example.json` to `rules.json` (or launch `browser-router-gui` to generate it), and run `browser-router --register --open-settings`.

> **Note on OS security prompts:** Prebuilt releases are compiled transparently by GitHub Actions (with checksums in `SHA256SUMS.txt`), but are not code-signed with a paid developer certificate.
> - **Windows:** SmartScreen may show *"Windows protected your PC"* on first run — click **More info → Run anyway**.
> - **macOS:** Gatekeeper may block unsigned downloads — clear the quarantine attribute with `xattr -dr com.apple.quarantine /path/to/extracted/folder` (or build locally from source below).

### Option C: Build from Source

Requires Rust (plus GUI dev libs on Linux: `libasound2-dev libgtk-3-dev libssl-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev`):

```bash
git clone https://github.com/ElliotCLawrence/browser-router.git
cd browser-router
cargo test --workspace --locked
cargo build --workspace --release --locked
```

Then install to a permanent location and register:

- **Windows (PowerShell):**
  ```powershell
  $dest = "$env:LOCALAPPDATA\BrowserRouter"
  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  Copy-Item .\target\release\browser-router.exe, .\target\release\browser-router-gui.exe $dest
  Copy-Item .\rules.example.json "$dest\rules.json"
  & "$dest\browser-router.exe" --register --open-settings
  ```
- **Linux:**
  ```bash
  mkdir -p ~/.local/bin ~/.config/browser-router
  cp target/release/browser-router target/release/browser-router-gui ~/.local/bin/
  chmod +x ~/.local/bin/browser-router ~/.local/bin/browser-router-gui
  ~/.local/bin/browser-router --init-config
  ~/.local/bin/browser-router --register
  ```
- **macOS:**
  ```bash
  mkdir -p "$HOME/Library/Application Support/BrowserRouter"
  ./target/release/browser-router --init-config
  ./target/release/browser-router --register --open-settings
  ```

On Windows, select **Browser Router** for **HTTP** and **HTTPS** in **Settings → Apps → Default apps**. On macOS, select **Browser Router** in **System Settings → Desktop & Dock → Default web browser**.

To remove registration later on any OS, run `browser-router --unregister`.

## Configuration GUI (`browser-router-gui`)

Launch `browser-router-gui` (optionally with `--config <path>`) anytime you want to change rules — it does not run in the background:

- **Rules:** Reorder priority (`↑` / `↓`), edit compound rules, pick the fallback default browser, duplicate, or delete.
- **Browsers & Profiles:** Auto-detects Chrome, Edge, Brave, Arc (macOS), Firefox, and Safari (macOS)—including individual Chromium `Local State` profile directories and Firefox `profiles.ini` profiles—with 1-click add.
- **Test Rules:** Live dry-run evaluator against your in-memory rules (including unsaved edits).
- **Recent Clicks:** View parsed `browser-router.log` entries and create a rule from any source app or domain in one click.
- **Setup & Registration:** Inspect OS registration status, register/unregister `browser-router`, and open system default browser settings.

## Finding Your Chrome Profile Directory

If Chrome opens a blank window instead of your already-open profile, you likely need a different `--profile-directory` value (for example `Profile 1` instead of `Default`):

1. Open Chrome in the profile you want to target.
2. Visit `chrome://version`.
3. Check the folder name at the end of **Profile Path** (e.g. `.../User Data/Profile 1` → `"--profile-directory=Profile 1"`).

Update `args` in `rules.json` (or via the GUI) — changes take effect immediately on the next link click, no rebuild or restart required.

## Testing & Debugging

Config lookup order when launching a URL:
1. `--config <path>` if explicitly passed
2. `rules.json` in the same folder as the `browser-router` executable
3. Platform default config dir (`%LOCALAPPDATA%\BrowserRouter\rules.json` on Windows, `~/Library/Application Support/BrowserRouter/rules.json` on macOS, `~/.config/browser-router/rules.json` on Linux)

Dry-run a URL with a simulated source app:

```bash
browser-router --test-url "https://myteam.atlassian.net/wiki" --source slack --modifier alt
```

*(On Windows, because the binary uses `windows_subsystem = "windows"`, PowerShell won't automatically wait for or print stdout on bare invocation; pipe to `Out-String` or use `Start-Process -Wait -RedirectStandardOutput` when capturing output.)*

Inspect the live foreground window, bundle ID (macOS), parent process, and ancestor chain:

```bash
browser-router --show-context
```

## `rules.json` Reference

- **`default`**: Fallback browser name from `browsers`, or an inline `{ "executable": "...", "args": [...] }` object.
- **`browsers`**: Map of short names to `{ "executable": "...", "args": [...] }`.
- **`rules`**: Evaluated top-to-bottom; the **first matching rule wins**.
  - Within a single rule, all non-empty conditions are combined with **AND**.
  - Within each condition list (`sources`, `window_titles`, `domains`, `urls`, `modifiers`), patterns are combined with **OR**.
  - `modifiers` matches held keyboard modifiers when the link is clicked on Windows (`shift`, `ctrl`, `alt`) and macOS (`shift`, `ctrl`, `alt`/`option`, `cmd`), including chords like `"ctrl+shift"`.
  - Wildcards are case-insensitive (`*` = 0 or more chars, `?` = 1 char).
  - `sources` matches against the foreground non-broker process, macOS bundle ID (if present), and first non-broker ancestor process, with or without `.exe`.
  - Common OS shell brokers (`explorer.exe`, `runtimebroker.exe`, `xdg-open`, `xdg-desktop-portal*`, `open`, `launchd`, etc.) are automatically skipped.
  - `extra_args` are appended after the browser's base `args`.
  - If any arg in `args` or `extra_args` contains `{url}`, it is replaced in-place; otherwise the URL is appended as the last argument.
  - Only `http://` and `https://` URLs are allowed.

Generate a fresh platform-appropriate starter config anytime with:

```bash
browser-router --init-config path/to/rules.json
```

## License

[MIT](LICENSE)
