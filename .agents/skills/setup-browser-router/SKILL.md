---
name: setup-browser-router
description: Install, configure, and register browser-router on Windows with auto-detected browsers, Chrome profiles, and source-app/URL routing rules.
compatibility: Windows 10/11
---

# Set Up `browser-router` on Windows

Follow this workflow whenever a user wants `browser-router` installed and configured as their default HTTP/HTTPS browser router on Windows. For full context and repository architecture, see [AGENTS.md](../../../AGENTS.md).

## Checklist

1. **Detect installed browsers and Chrome profiles**
   - Check standard paths for Chrome, Firefox, Edge, and Brave executables.
   - Read `%LOCALAPPDATA%\Google\Chrome\User Data\Local State` (`profile.info_cache`) to map each `--profile-directory` value (`Default`, `Profile 1`, etc.) to its human-readable profile name.
   - Do **not** assume `Default` is the user's active profile—mismatched profiles open a separate Chrome window instead of a tab in the open window.

2. **Ask the user for routing preferences**
   - Fallback `default` browser (and profile if Chrome).
   - Source-app rules (e.g., `slack`, `ms-teams`, `outlook`) and/or domain wildcards (e.g., `*.atlassian.net`).
   - Any compound rules combining source app + domain/URL pattern.

3. **Install the binaries to `%LOCALAPPDATA%\BrowserRouter`**
   - Prefer downloading `browser-router-windows-x86_64.zip` (both `browser-router.exe` and `browser-router-gui.exe`) from the latest GitHub Release (`https://github.com/ElliotCLawrence/browser-router/releases/latest`), or build from source (`cargo test --workspace --locked && cargo build --workspace --release --locked`) and copy both `target\release\browser-router.exe` and `target\release\browser-router-gui.exe`.
   - Never register the executable from a temporary folder, Downloads, or `target\release`.
   - Optionally create a Start Menu shortcut at `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Browser Router.lnk` pointing to `%LOCALAPPDATA%\BrowserRouter\browser-router-gui.exe` (see [AGENTS.md](../../../AGENTS.md) for the PowerShell snippet).

4. **Write and verify `rules.json`**
   - Create `%LOCALAPPDATA%\BrowserRouter\rules.json` using the detected executable paths, exact Chrome `--profile-directory` values, and `"log_file": "browser-router.log"` (temporarily enabled for verification).
   - Validate with `Get-Content -Raw "$env:LOCALAPPDATA\BrowserRouter\rules.json" | ConvertFrom-Json`.
   - Dry-run at least one rule match and one fallback URL with `--test-url`, capturing output via `Start-Process -Wait -RedirectStandardOutput` (required in PowerShell because the binary uses `windows_subsystem = "windows"`).

5. **Register under `HKEY_CURRENT_USER` (no admin rights)**
   - Run `& "$env:LOCALAPPDATA\BrowserRouter\browser-router.exe" --register --open-settings`.
   - Instruct the user to select **Browser Router** for **HTTP** and **HTTPS** in **Settings → Apps → Default apps** (Windows blocks silent changes to the `UserChoice` hash).

6. **Verify real link clicks and offer cleanup**
   - Ask the user to click a link from each configured app to confirm the target browser/profile window receives a new tab.
   - If a rule misses, inspect `%LOCALAPPDATA%\BrowserRouter\browser-router.log` (or the **Recent Clicks** tab in `browser-router-gui.exe`) for `fg`, `parent`, `title`, and `rule`, and adjust `rules.json` directly or via the GUI (changes take effect immediately, no rebuild needed).
   - Offer to set `"log_file": null` once verified, and note that `browser-router-gui.exe` only needs to be opened when changing rules.
