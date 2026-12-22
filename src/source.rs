#[derive(Debug, Clone, Default)]
pub struct SourceContext {
    pub foreground_process: Option<String>,
    pub foreground_window_title: Option<String>,
    pub parent_process: Option<String>,
    pub ancestor_chain: Vec<String>,
}

/// Shell/system broker processes that frequently launch URLs on behalf of another app.
const BROKER_PROCESSES: &[&str] = &[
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
];

pub fn is_broker_process(process_name: &str) -> bool {
    let lower = process_name.to_ascii_lowercase();
    BROKER_PROCESSES.iter().any(|&b| b == lower)
}

impl SourceContext {
    /// Returns effective non-broker candidate process names in priority order:
    /// foreground process first (most reliable for interactive link clicks), then
    /// first non-broker ancestor process.
    pub fn candidate_processes(&self) -> Vec<&str> {
        let mut candidates = Vec::new();

        if let Some(ref fg) = self.foreground_process {
            if !is_broker_process(fg) {
                candidates.push(fg.as_str());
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
            let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size);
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

    // Capture foreground window FIRST so we read the active app immediately on startup.
    let mut fg_pid = 0u32;
    unsafe {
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

#[cfg(not(windows))]
pub fn detect_source() -> SourceContext {
    SourceContext::default()
}
