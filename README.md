# Browser Router

A lightweight, native Windows browser router CLI written in Rust. Set it as your default browser for `http`/`https` links and route them based on **source application**, **foreground window title**, **domain wildcards**, and **full URL wildcards**.

- **Zero background usage:** Runs on demand for a few milliseconds when an external app opens a link, then exits (0 MB RAM / 0% CPU when idle).
- **No console flash:** Compiled as a Windows GUI subsystem binary so link clicks never flash a terminal window or steal focus before inspecting the source app.
- **No admin rights required:** Registers cleanly under `HKEY_CURRENT_USER` so it appears in Windows Default Apps.
- **Compound rules:** Match source apps (e.g. `slack`), window titles, domains (e.g. `*.atlassian.net`), and full URLs individually or combined with AND logic.
- **Profile & CLI flag support:** Pass flags like Chrome's `--profile-directory=Profile 1` or `--app={url}`.
- **Tiny router binary:** ~520 KB release executable (`browser-router.exe`) with zero GUI overhead on link clicks, plus an optional native `egui` configuration GUI (`browser-router-gui.exe`).

## Quick Start

### Option A: Set Up with an AI Agent

Paste this prompt into an AI coding agent (Antigravity, Claude Code, Codex, Cursor, Copilot, etc.) on Windows:

> Install and configure https://github.com/ElliotCLawrence/browser-router on my Windows machine following its `AGENTS.md`.

This repository includes [AGENTS.md](AGENTS.md), [CLAUDE.md](CLAUDE.md), and an Agent Skills workflow at [.agents/skills/setup-browser-router/SKILL.md](.agents/skills/setup-browser-router/SKILL.md).

### Option B: Download a Release

1. Download `browser-router-windows-x86_64.zip` (includes `browser-router.exe`, `browser-router-gui.exe`, and `rules.example.json`) from [Releases](https://github.com/ElliotCLawrence/browser-router/releases).
2. Extract to a permanent folder such as `%LOCALAPPDATA%\BrowserRouter` and rename `rules.example.json` to `rules.json` (or launch `browser-router-gui.exe` to generate it automatically).

### Option C: Build from Source

Requires Rust (with MSVC build tools on Windows):

```powershell
git clone https://github.com/ElliotCLawrence/browser-router.git
cd browser-router
cargo test --workspace --locked
cargo build --workspace --release --locked

$dest = "$env:LOCALAPPDATA\BrowserRouter"
New-Item -ItemType Directory -Force -Path $dest | Out-Null
Copy-Item .\target\release\browser-router.exe $dest
Copy-Item .\target\release\browser-router-gui.exe $dest
Copy-Item .\rules.example.json "$dest\rules.json"
```

## Configuration GUI (`browser-router-gui.exe`)

Launch `browser-router-gui.exe` (optionally with `--config <path>`) to manage everything visually without editing JSON by hand:

- **Rules:** Reorder priority (`↑` / `↓`), edit compound rules, pick the fallback default browser, duplicate, or delete.
- **Browsers & Profiles:** Auto-detects Chrome, Edge, Brave, and Firefox installs—including individual Chrome/Edge/Brave profile directories from `Local State`—with 1-click add.
- **Test Rules:** Live dry-run evaluator against your in-memory rules (including unsaved edits).
- **Recent Clicks:** View parsed `browser-router.log` entries and create a rule from any source app or domain in one click.
- **Setup & Registration:** Inspect HKCU registration status, register/unregister `browser-router.exe`, and open Windows Default Apps.

## Register as a Windows Browser

Run `--register` from the permanent install folder (moving the `.exe` later requires re-running `--register`):

```powershell
& "$env:LOCALAPPDATA\BrowserRouter\browser-router.exe" --register --open-settings
```

In **Settings → Apps → Default apps**, find **Browser Router** and set it as the default for **HTTP** and **HTTPS**.

To remove all registry entries later:

```powershell
& "$env:LOCALAPPDATA\BrowserRouter\browser-router.exe" --unregister
```

## Finding Your Chrome Profile Directory

If Chrome opens a blank window instead of your already-open profile, you likely need a different `--profile-directory` value (for example `Profile 1` instead of `Default`):

1. Open Chrome in the profile you want to target.
2. Visit `chrome://version`.
3. Check the folder name at the end of **Profile Path** (e.g. `...\User Data\Profile 1` → `"--profile-directory=Profile 1"`).

Update `args` in `rules.json` — changes take effect immediately on the next link click, no rebuild or restart required.

## Testing & Debugging

Config lookup order when launching a URL:
1. `--config <path>` if explicitly passed
2. `rules.json` in the same folder as `browser-router.exe`
3. `%APPDATA%\BrowserRouter\rules.json`

Dry-run a URL with a simulated source app:

```powershell
& "$env:LOCALAPPDATA\BrowserRouter\browser-router.exe" --test-url "https://myteam.atlassian.net/wiki" --source slack
```

*(Because this is a GUI-subsystem binary, PowerShell won't automatically wait for or print stdout on bare invocation; pipe to `Out-String` or use `Start-Process -Wait -RedirectStandardOutput` if capturing output.)*

Inspect the live foreground window, parent process, and ancestor chain:

```powershell
& "$env:LOCALAPPDATA\BrowserRouter\browser-router.exe" --show-context
```

In `rules.example.json`, `"log_file": "browser-router.log"` records the detected `fg`, `parent`, `title`, and matched rule next to the executable on every click. Set `"log_file": null` (or remove it) once your rules are dialed in.

## `rules.json` Reference

- **`default`**: Fallback browser name from `browsers`, or an inline `{ "executable": "...", "args": [...] }` object.
- **`browsers`**: Map of short names to `{ "executable": "...", "args": [...] }`.
- **`rules`**: Evaluated top-to-bottom; the **first matching rule wins**.
  - Within a single rule, all non-empty conditions are combined with **AND**.
  - Within each condition list (`sources`, `window_titles`, `domains`, `urls`), patterns are combined with **OR**.
  - Wildcards are case-insensitive (`*` = 0 or more chars, `?` = 1 char).
  - `sources` matches against the foreground non-broker process and first non-broker ancestor process, with or without `.exe` (e.g. `"slack"` matches `"Slack.exe"`).
  - Common Windows shell brokers (`explorer.exe`, `runtimebroker.exe`, etc.) are automatically skipped.
  - `extra_args` are appended after the browser's base `args`.
  - If any arg in `args` or `extra_args` contains `{url}`, it is replaced in-place; otherwise the URL is appended as the last argument.
  - Only `http://` and `https://` URLs are allowed.

Generate a fresh starter config anytime with:

```powershell
browser-router.exe --init-config path\to\rules.json
```

## License

[MIT](LICENSE)
