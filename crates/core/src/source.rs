use serde_json::Value;

#[derive(Debug, Clone, Default)]
pub struct SourceContext {
    pub foreground_process: Option<String>,
    pub foreground_window_title: Option<String>,
    pub bundle_id: Option<String>,
    pub modifiers: Vec<String>,
    pub parent_process: Option<String>,
    pub ancestor_chain: Vec<String>,
}

/// Shell/system broker processes that frequently launch URLs on behalf of another app.
const BROKER_PROCESSES: &[&str] = &[
    // Windows
    "explorer.exe",
    "runtimebroker.exe",
    "svchost.exe",
    "sihost.exe",
    "shellhost.exe",
    "shellexperiencehost.exe",
    "applicationframehost.exe",
    "dllhost.exe",
    "taskhostw.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "startmenuexperiencehost.exe",
    // Linux
    "xdg-open",
    "xdg-desktop-portal",
    "xdg-desktop-portal-gtk",
    "xdg-desktop-portal-kde",
    "gio",
    "gvfs-open",
    "kde-open",
    "kde-open5",
    "kioclient",
    "kioclient5",
    "systemd",
    "dbus-daemon",
    // macOS
    "launchd",
    "open",
    "lsd",
    "coreservicesd",
    "windowserver",
];

pub fn is_broker_process(process_name: &str) -> bool {
    let lower = process_name.to_ascii_lowercase();
    BROKER_PROCESSES.iter().any(|&b| b == lower)
}

impl SourceContext {
    /// Returns effective non-broker candidate process identifiers in priority order:
    /// foreground process first (most reliable for interactive link clicks), then
    /// macOS bundle ID (if present), then first non-broker ancestor process.
    pub fn candidate_processes(&self) -> Vec<&str> {
        let mut candidates = Vec::new();

        if let Some(ref fg) = self.foreground_process {
            if !is_broker_process(fg) {
                candidates.push(fg.as_str());
            }
        }

        if let Some(ref bid) = self.bundle_id {
            if !bid.is_empty()
                && !is_broker_process(bid)
                && !candidates.iter().any(|c| c.eq_ignore_ascii_case(bid))
            {
                candidates.push(bid.as_str());
            }
        }

        if let Some(ref parent) = self.parent_process {
            if !is_broker_process(parent)
                && !candidates.iter().any(|c| c.eq_ignore_ascii_case(parent))
            {
                candidates.push(parent.as_str());
            }
        }

        candidates
    }
}

/// Parses the parent PID from a Linux `/proc/<pid>/stat` line.
/// Uses the *last* `)` to handle process names containing spaces or parentheses.
pub fn parse_proc_stat_ppid(stat: &str) -> Option<u32> {
    let close_paren = stat.rfind(')')?;
    let after = stat.get(close_paren + 1..)?;
    let mut fields = after.split_whitespace();
    let _state = fields.next()?;
    let ppid = fields.next()?;
    ppid.parse::<u32>().ok()
}

/// Parses JSON output from `hyprctl activewindow -j` into `(class, title)`.
pub fn parse_hyprctl_activewindow(json: &str) -> Option<(Option<String>, Option<String>)> {
    let value: Value = serde_json::from_str(json).ok()?;
    let class = value
        .get("class")
        .or_else(|| value.get("initialClass"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if class.is_none() && title.is_none() {
        None
    } else {
        Some((class, title))
    }
}

/// Walks JSON output from `swaymsg -t get_tree` recursively to find the focused node,
/// returning `(app_id or window_properties.class, name)`.
pub fn parse_sway_tree_focused(json: &str) -> Option<(Option<String>, Option<String>)> {
    fn walk(node: &Value) -> Option<(Option<String>, Option<String>)> {
        if node.get("focused").and_then(Value::as_bool) == Some(true) {
            let class = node
                .get("app_id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    node.get("window_properties")
                        .and_then(|wp| wp.get("class"))
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                })
                .map(str::to_string);
            let title = node
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            return Some((class, title));
        }

        for key in ["nodes", "floating_nodes"] {
            if let Some(children) = node.get(key).and_then(Value::as_array) {
                for child in children {
                    if let Some(found) = walk(child) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }

    let root: Value = serde_json::from_str(json).ok()?;
    walk(&root)
}

#[cfg(windows)]
pub fn detect_source() -> SourceContext {
    use std::collections::{HashMap, HashSet};
    use std::mem::size_of;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };

    fn utf16_nul_to_string(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    fn file_name_only(path: &str) -> String {
        Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path)
            .to_string()
    }

    fn query_process_image_name(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut buf = vec![0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                buf.as_mut_ptr(),
                &mut size,
            );
            CloseHandle(handle);
            if ok != 0 && size > 0 {
                let full_path = String::from_utf16_lossy(&buf[..size as usize]);
                Some(file_name_only(&full_path))
            } else {
                None
            }
        }
    }

    fn snapshot_processes() -> HashMap<u32, (u32, String)> {
        let mut map = HashMap::new();
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
                return map;
            }

            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

            if Process32FirstW(snapshot, &mut entry) != 0 {
                loop {
                    let exe_name = utf16_nul_to_string(&entry.szExeFile);
                    map.insert(entry.th32ProcessID, (entry.th32ParentProcessID, exe_name));
                    if Process32NextW(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }

            CloseHandle(snapshot);
        }
        map
    }

    let mut ctx = SourceContext::default();

    // Capture foreground window AND held modifier keys FIRST so we read the active app
    // and key state immediately on startup.
    let mut fg_pid = 0u32;
    unsafe {
        if GetAsyncKeyState(VK_SHIFT as i32) < 0 {
            ctx.modifiers.push("shift".to_string());
        }
        if GetAsyncKeyState(VK_CONTROL as i32) < 0 {
            ctx.modifiers.push("ctrl".to_string());
        }
        if GetAsyncKeyState(VK_MENU as i32) < 0 {
            ctx.modifiers.push("alt".to_string());
        }

        let hwnd = GetForegroundWindow();
        if !hwnd.is_null() {
            GetWindowThreadProcessId(hwnd, &mut fg_pid);

            let mut title_buf = vec![0u16; 512];
            let len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
            if len > 0 {
                let title = String::from_utf16_lossy(&title_buf[..len as usize]);
                if !title.is_empty() {
                    ctx.foreground_window_title = Some(title);
                }
            }
        }
    }

    let process_map = snapshot_processes();

    if fg_pid != 0 {
        ctx.foreground_process = query_process_image_name(fg_pid)
            .or_else(|| process_map.get(&fg_pid).map(|(_, name)| name.clone()));
    }

    // Walk ancestor chain up to depth 16, tracking visited PIDs to guard against PID reuse cycles.
    let mut current_pid = std::process::id();
    let mut visited = HashSet::new();
    visited.insert(current_pid);

    for _ in 0..16 {
        let Some(&(ppid, _)) = process_map.get(&current_pid) else {
            break;
        };
        if ppid == 0 || !visited.insert(ppid) {
            break;
        }
        let Some((_, name)) = process_map.get(&ppid) else {
            break;
        };
        ctx.ancestor_chain.push(name.clone());
        if ctx.parent_process.is_none() && !is_broker_process(name) {
            ctx.parent_process = Some(name.clone());
        }
        current_pid = ppid;
    }

    ctx
}

#[cfg(target_os = "linux")]
pub fn detect_source() -> SourceContext {
    use std::collections::HashSet;
    use std::fs;
    use std::process::Command;

    fn read_comm(pid: u32) -> Option<String> {
        let name = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
        let trimmed = name.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    fn run_stdout(program: &str, args: &[&str]) -> Option<String> {
        let out = Command::new(program).args(args).output().ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8(out.stdout).ok()
    }

    let mut ctx = SourceContext::default();

    // Best-effort foreground window detection across Hyprland, Sway, and X11.
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        if let Some(json) = run_stdout("hyprctl", &["activewindow", "-j"]) {
            if let Some((class, title)) = parse_hyprctl_activewindow(&json) {
                ctx.foreground_process = class;
                ctx.foreground_window_title = title;
            }
        }
    } else if std::env::var_os("SWAYSOCK").is_some() {
        if let Some(json) = run_stdout("swaymsg", &["-t", "get_tree"]) {
            if let Some((class, title)) = parse_sway_tree_focused(&json) {
                ctx.foreground_process = class;
                ctx.foreground_window_title = title;
            }
        }
    } else if std::env::var_os("DISPLAY").is_some() {
        if let Some(pid_out) = run_stdout("xdotool", &["getactivewindow", "getwindowpid"]) {
            if let Ok(pid) = pid_out.trim().parse::<u32>() {
                ctx.foreground_process = read_comm(pid);
            }
        }
        if let Some(title_out) = run_stdout("xdotool", &["getactivewindow", "getwindowname"]) {
            let trimmed = title_out.trim();
            if !trimmed.is_empty() {
                ctx.foreground_window_title = Some(trimmed.to_string());
            }
        }
    }

    // Always walk /proc ancestor chain (works on both X11 and Wayland).
    let mut current_pid = std::process::id();
    let mut visited = HashSet::new();
    visited.insert(current_pid);

    for _ in 0..16 {
        let Ok(stat) = fs::read_to_string(format!("/proc/{current_pid}/stat")) else {
            break;
        };
        let Some(ppid) = parse_proc_stat_ppid(&stat) else {
            break;
        };
        if ppid <= 1 || !visited.insert(ppid) {
            break;
        }
        let Some(name) = read_comm(ppid) else {
            break;
        };
        ctx.ancestor_chain.push(name.clone());
        if ctx.parent_process.is_none() && !is_broker_process(&name) {
            ctx.parent_process = Some(name);
        }
        current_pid = ppid;
    }

    ctx
}

#[cfg(target_os = "macos")]
pub fn detect_source() -> SourceContext {
    use objc2_app_kit::NSWorkspace;
    use std::collections::HashSet;
    use std::path::Path;
    use std::process::Command;

    let mut ctx = SourceContext::default();

    // Capture currently held modifier flags globally via NSEvent.modifierFlags.
    unsafe {
        if let Some(cls) = objc2::runtime::AnyClass::get(c"NSEvent") {
            let flags: usize = objc2::msg_send![cls, modifierFlags];
            if (flags & (1 << 17)) != 0 {
                ctx.modifiers.push("shift".to_string());
            }
            if (flags & (1 << 18)) != 0 {
                ctx.modifiers.push("ctrl".to_string());
            }
            if (flags & (1 << 19)) != 0 {
                ctx.modifiers.push("alt".to_string());
            }
            if (flags & (1 << 20)) != 0 {
                ctx.modifiers.push("cmd".to_string());
            }
        }
    }

    let workspace = NSWorkspace::sharedWorkspace();
    if let Some(frontmost) = workspace.frontmostApplication() {
        if let Some(bid) = frontmost.bundleIdentifier() {
            let s = bid.to_string();
            if !s.is_empty() {
                ctx.bundle_id = Some(s);
            }
        }

        let exe_name = frontmost
            .executableURL()
            .and_then(|url| url.path())
            .map(|p| {
                let s = p.to_string();
                Path::new(&s)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&s)
                    .to_string()
            });

        let localized = frontmost.localizedName().map(|n| n.to_string());
        ctx.foreground_process = exe_name.or(localized).filter(|s| !s.is_empty());
    }

    // Best-effort ancestor process chain via `ps`.
    let mut current_pid = std::process::id();
    let mut visited = HashSet::new();
    visited.insert(current_pid);

    for _ in 0..8 {
        let Ok(out) = Command::new("/bin/ps")
            .args(["-o", "ppid=,comm=", "-p", &current_pid.to_string()])
            .output()
        else {
            break;
        };
        if !out.status.success() {
            break;
        }
        let Ok(line) = String::from_utf8(out.stdout) else {
            break;
        };
        let trimmed = line.trim();
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let Some(ppid_str) = parts.next() else {
            break;
        };
        let Ok(ppid) = ppid_str.trim().parse::<u32>() else {
            break;
        };
        let comm = parts.next().unwrap_or("").trim();
        if ppid <= 1 || !visited.insert(ppid) {
            break;
        }
        let basename = Path::new(comm)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(comm)
            .to_string();
        if !basename.is_empty() {
            ctx.ancestor_chain.push(basename.clone());
            if ctx.parent_process.is_none() && !is_broker_process(&basename) {
                ctx.parent_process = Some(basename);
            }
        }
        current_pid = ppid;
    }

    ctx
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn detect_source() -> SourceContext {
    SourceContext::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_stat_ppid_with_spaces_and_parens() {
        assert_eq!(parse_proc_stat_ppid("1234 (slack) S 567 1234 567"), Some(567));
        assert_eq!(
            parse_proc_stat_ppid("4321 (My (Weird) App) S 890 4321 890"),
            Some(890)
        );
        assert_eq!(parse_proc_stat_ppid("invalid"), None);
    }

    #[test]
    fn parses_hyprctl_activewindow_json() {
        let json = r#"{ "class": "Slack", "title": "general - Team - Slack" }"#;
        let (class, title) = parse_hyprctl_activewindow(json).expect("should parse");
        assert_eq!(class.as_deref(), Some("Slack"));
        assert_eq!(title.as_deref(), Some("general - Team - Slack"));
        assert!(parse_hyprctl_activewindow("{}").is_none());
    }

    #[test]
    fn parses_sway_tree_focused_node() {
        let json = r#"{
            "name": "root",
            "focused": false,
            "nodes": [
                {
                    "name": "workspace 1",
                    "focused": false,
                    "floating_nodes": [
                        {
                            "name": "general - Slack",
                            "app_id": "slack",
                            "focused": true
                        }
                    ]
                }
            ]
        }"#;
        let (class, title) = parse_sway_tree_focused(json).expect("should find focused node");
        assert_eq!(class.as_deref(), Some("slack"));
        assert_eq!(title.as_deref(), Some("general - Slack"));
    }

    #[test]
    fn candidate_processes_includes_bundle_id_and_skips_brokers() {
        let ctx = SourceContext {
            foreground_process: Some("open".to_string()),
            bundle_id: Some("com.tinyspeck.slackmacgap".to_string()),
            parent_process: Some("xdg-open".to_string()),
            ..Default::default()
        };
        assert_eq!(ctx.candidate_processes(), vec!["com.tinyspeck.slackmacgap"]);
    }
}
