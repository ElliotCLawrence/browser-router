---
name: setup-browser-router
description: Install, configure, and register browser-router on Windows, Linux, or macOS with auto-detected browsers, Chrome profiles, and source-app/URL routing rules.
compatibility: Windows 10/11, Linux, macOS
---

# Set Up `browser-router`

Follow this workflow whenever a user wants `browser-router` installed and configured as their default HTTP/HTTPS browser router on Windows, Linux, or macOS. For full context and repository architecture, see [AGENTS.md](../../../AGENTS.md).

## Checklist

1. **Detect OS, installed browsers, and profiles**
   - Check standard install locations for Chrome, Firefox, Edge, Brave, Arc (macOS), and Safari (macOS).
   - On macOS, use direct Chromium binaries (`.../Contents/MacOS/Google Chrome`), not `open -a`, so `--profile-directory` opens a tab in the existing profile window.
   - Read Chromium `Local State` (`profile.info_cache`) to map each `--profile-directory` value (`Default`, `Profile 1`, etc.) to its human-readable profile name.
   - Do **not** assume `Default` is the user's active profile—mismatched profiles open a separate Chrome window instead of a tab in the open window.

2. **Ask the user for routing preferences**
   - Fallback `default` browser (and profile if Chrome).
   - Source-app rules (e.g., `slack`, `ms-teams`, `outlook`, or macOS bundle IDs like `com.tinyspeck.slackmacgap`) and/or domain wildcards (e.g., `*.atlassian.net`).
   - Any compound rules combining source app + domain/URL pattern.
   - Optional keyboard modifier-key overrides on Windows/macOS (`alt`, `shift`, `ctrl`, `cmd`, or chords like `ctrl+shift`; warn that apps like Slack may intercept `Alt+Click`).

3. **Install the binaries to a permanent folder**
   - Prefer downloading the platform archive from the latest GitHub Release (`https://github.com/ElliotCLawrence/browser-router/releases/latest`), or build from source (`cargo test --workspace --locked && cargo build --workspace --release --locked`).
   - Windows: `%LOCALAPPDATA%\BrowserRouter` (both `.exe`s + optional Start Menu shortcut for `browser-router-gui.exe`).
   - Linux: `~/.local/bin/` (`browser-router` + `browser-router-gui`, `chmod +x`).
   - macOS: `browser-router --register` copies the router into `~/Applications/BrowserRouter.app/Contents/MacOS/browser-router`.

4. **Write and verify `rules.json`**
   - Create `rules.json` at the platform default config path (`%LOCALAPPDATA%\BrowserRouter\rules.json` on Windows, `~/.config/browser-router/rules.json` on Linux, `~/Library/Application Support/BrowserRouter/rules.json` on macOS) with `"log_file": "browser-router.log"` enabled temporarily.
   - Dry-run at least one rule match and one fallback URL with `--test-url` (on Windows PowerShell, capture stdout with `Start-Process -Wait -RedirectStandardOutput` because the binary uses `windows_subsystem = "windows"`).

5. **Register as default browser (no admin/root rights)**
   - Windows: run `browser-router.exe --register --open-settings` and have the user pick **Browser Router** for **HTTP** and **HTTPS** in **Settings → Apps → Default apps**.
   - Linux: run `browser-router --register` (writes `~/.local/share/applications/browser-router.desktop` and updates `xdg-settings`/`xdg-mime`).
   - macOS: run `browser-router --register --open-settings` and have the user pick **Browser Router** in **System Settings → Desktop & Dock → Default web browser**.

6. **Verify real link clicks and offer cleanup**
   - Ask the user to click a link from each configured app to confirm the target browser/profile window receives a new tab.
   - If a rule misses, inspect `browser-router.log` (or the **Recent Clicks** tab in `browser-router-gui`) for `fg`, `parent`, `title`, and `rule`, and adjust `rules.json` directly or via the GUI (no rebuild needed).
   - Offer to set `"log_file": null` once verified, and note that `browser-router-gui` only needs to be opened when changing rules.
