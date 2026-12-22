use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedBrowser {
    pub suggested_id: String,
    pub display_name: String,
    pub executable: String,
    pub args: Vec<String>,
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut last_underscore = true;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_underscore = false;
        } else if !last_underscore {
            out.push('_');
            last_underscore = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "browser".to_string()
    } else {
        out
    }
}

pub fn parse_chromium_local_state(
    json: &str,
    id_prefix: &str,
    browser_label: &str,
    executable: &str,
) -> Vec<DetectedBrowser> {
    let Ok(value) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(cache) = value
        .get("profile")
        .and_then(|p| p.get("info_cache"))
        .and_then(|c| c.as_object())
    else {
        return Vec::new();
    };

    let mut dirs: Vec<(&String, &Value)> = cache.iter().collect();
    dirs.sort_by(|a, b| a.0.cmp(b.0));

    dirs.into_iter()
        .map(|(dir_name, info)| {
            let label = info
                .get("shortcut_name")
                .or_else(|| info.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(dir_name.as_str());

            DetectedBrowser {
                suggested_id: format!("{id_prefix}_{}", slugify(dir_name)),
                display_name: format!("{browser_label} — {label} ({dir_name})"),
                executable: executable.to_string(),
                args: vec![format!("--profile-directory={dir_name}")],
            }
        })
        .collect()
}

pub fn parse_firefox_profiles_ini(ini: &str, executable: &str) -> Vec<DetectedBrowser> {
    let mut results = Vec::new();
    let mut in_profile = false;
    let mut name: Option<String> = None;

    let flush = |results: &mut Vec<DetectedBrowser>, name: &mut Option<String>| {
        if let Some(n) = name.take() {
            let trimmed = n.trim();
            if !trimmed.is_empty() {
                results.push(DetectedBrowser {
                    suggested_id: format!("firefox_{}", slugify(trimmed)),
                    display_name: format!("Mozilla Firefox — {trimmed}"),
                    executable: executable.to_string(),
                    args: vec!["-P".to_string(), trimmed.to_string()],
                });
            }
        }
    };

    for raw_line in ini.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            if in_profile {
                flush(&mut results, &mut name);
            }
            in_profile = line.starts_with("[Profile");
        } else if in_profile {
            if let Some(val) = line.strip_prefix("Name=") {
                name = Some(val.to_string());
            }
        }
    }
    if in_profile {
        flush(&mut results, &mut name);
    }

    results
}

#[cfg(windows)]
pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    use std::fs;
    use std::path::PathBuf;

    fn first_existing(candidates: Vec<PathBuf>) -> Option<PathBuf> {
        candidates.into_iter().find(|p| p.exists())
    }

    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);

    let mut found = Vec::new();

    let chromium_specs: &[(&str, &str, &str, &str)] = &[
        (
            "chrome",
            "Google Chrome",
            r"Google\Chrome\Application\chrome.exe",
            r"Google\Chrome\User Data\Local State",
        ),
        (
            "edge",
            "Microsoft Edge",
            r"Microsoft\Edge\Application\msedge.exe",
            r"Microsoft\Edge\User Data\Local State",
        ),
        (
            "brave",
            "Brave",
            r"BraveSoftware\Brave-Browser\Application\brave.exe",
            r"BraveSoftware\Brave-Browser\User Data\Local State",
        ),
    ];

    for &(id_prefix, label, rel_exe, rel_state) in chromium_specs {
        let mut exe_candidates = Vec::new();
        if let Some(ref p) = pf {
            exe_candidates.push(p.join(rel_exe));
        }
        if let Some(ref p) = pf86 {
            exe_candidates.push(p.join(rel_exe));
        }
        if let Some(ref p) = local {
            exe_candidates.push(p.join(rel_exe));
        }

        if let Some(exe_path) = first_existing(exe_candidates) {
            let exe_str = exe_path.to_string_lossy().to_string();
            let profiles = local
                .as_ref()
                .map(|l| l.join(rel_state))
                .and_then(|s| fs::read_to_string(s).ok())
                .map(|json| parse_chromium_local_state(&json, id_prefix, label, &exe_str))
                .unwrap_or_default();

            if profiles.is_empty() {
                found.push(DetectedBrowser {
                    suggested_id: id_prefix.to_string(),
                    display_name: label.to_string(),
                    executable: exe_str,
                    args: Vec::new(),
                });
            } else {
                found.extend(profiles);
            }
        }
    }

    let mut firefox_candidates = Vec::new();
    if let Some(ref p) = pf {
        firefox_candidates.push(p.join(r"Mozilla Firefox\firefox.exe"));
    }
    if let Some(ref p) = pf86 {
        firefox_candidates.push(p.join(r"Mozilla Firefox\firefox.exe"));
    }
    if let Some(exe_path) = first_existing(firefox_candidates) {
        let exe_str = exe_path.to_string_lossy().to_string();
        found.push(DetectedBrowser {
            suggested_id: "firefox".to_string(),
            display_name: "Mozilla Firefox".to_string(),
            executable: exe_str.clone(),
            args: Vec::new(),
        });

        let profiles = appdata
            .as_ref()
            .map(|a| a.join(r"Mozilla\Firefox\profiles.ini"))
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|ini| parse_firefox_profiles_ini(&ini, &exe_str))
            .unwrap_or_default();
        if profiles.len() > 1 {
            found.extend(profiles);
        }
    }

    found
}

#[cfg(target_os = "macos")]
pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    use std::fs;
    use std::path::{Path, PathBuf};

    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut found = Vec::new();

    let chromium_specs: &[(&str, &str, &str, &str)] = &[
        (
            "chrome",
            "Google Chrome",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "Library/Application Support/Google/Chrome/Local State",
        ),
        (
            "edge",
            "Microsoft Edge",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "Library/Application Support/Microsoft Edge/Local State",
        ),
        (
            "brave",
            "Brave",
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
            "Library/Application Support/BraveSoftware/Brave-Browser/Local State",
        ),
        (
            "arc",
            "Arc",
            "/Applications/Arc.app/Contents/MacOS/Arc",
            "Library/Application Support/Arc/User Data/Local State",
        ),
    ];

    for &(id_prefix, label, exe_str, rel_state) in chromium_specs {
        if Path::new(exe_str).exists() {
            let profiles = home
                .as_ref()
                .map(|h| h.join(rel_state))
                .and_then(|s| fs::read_to_string(s).ok())
                .map(|json| parse_chromium_local_state(&json, id_prefix, label, exe_str))
                .unwrap_or_default();

            if profiles.is_empty() {
                found.push(DetectedBrowser {
                    suggested_id: id_prefix.to_string(),
                    display_name: label.to_string(),
                    executable: exe_str.to_string(),
                    args: Vec::new(),
                });
            } else {
                found.extend(profiles);
            }
        }
    }

    let firefox_exe = "/Applications/Firefox.app/Contents/MacOS/firefox";
    if Path::new(firefox_exe).exists() {
        found.push(DetectedBrowser {
            suggested_id: "firefox".to_string(),
            display_name: "Mozilla Firefox".to_string(),
            executable: firefox_exe.to_string(),
            args: Vec::new(),
        });

        let profiles = home
            .as_ref()
            .map(|h| h.join("Library/Application Support/Firefox/profiles.ini"))
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|ini| parse_firefox_profiles_ini(&ini, firefox_exe))
            .unwrap_or_default();
        if profiles.len() > 1 {
            found.extend(profiles);
        }
    }

    if Path::new("/Applications/Safari.app").exists() {
        found.push(DetectedBrowser {
            suggested_id: "safari".to_string(),
            display_name: "Safari".to_string(),
            executable: "/usr/bin/open".to_string(),
            args: vec!["-a".to_string(), "Safari".to_string()],
        });
    }

    found
}

#[cfg(target_os = "linux")]
pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    use std::fs;
    use std::path::PathBuf;

    fn find_binary(names: &[&str]) -> Option<PathBuf> {
        let mut search_dirs = vec![
            PathBuf::from("/usr/bin"),
            PathBuf::from("/usr/local/bin"),
            PathBuf::from("/snap/bin"),
        ];
        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                if !search_dirs.contains(&dir) {
                    search_dirs.push(dir);
                }
            }
        }
        for name in names {
            for dir in &search_dirs {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    let config_root = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut found = Vec::new();

    let chromium_specs: &[(&str, &str, &[&str], &str)] = &[
        (
            "chrome",
            "Google Chrome",
            &["google-chrome", "google-chrome-stable"],
            "google-chrome/Local State",
        ),
        (
            "chromium",
            "Chromium",
            &["chromium", "chromium-browser"],
            "chromium/Local State",
        ),
        (
            "edge",
            "Microsoft Edge",
            &["microsoft-edge", "microsoft-edge-stable"],
            "microsoft-edge/Local State",
        ),
        (
            "brave",
            "Brave",
            &["brave-browser", "brave"],
            "BraveSoftware/Brave-Browser/Local State",
        ),
    ];

    for &(id_prefix, label, bins, rel_state) in chromium_specs {
        if let Some(exe_path) = find_binary(bins) {
            let exe_str = exe_path.to_string_lossy().to_string();
            let profiles = config_root
                .as_ref()
                .map(|c| c.join(rel_state))
                .and_then(|s| fs::read_to_string(s).ok())
                .map(|json| parse_chromium_local_state(&json, id_prefix, label, &exe_str))
                .unwrap_or_default();

            if profiles.is_empty() {
                found.push(DetectedBrowser {
                    suggested_id: id_prefix.to_string(),
                    display_name: label.to_string(),
                    executable: exe_str,
                    args: Vec::new(),
                });
            } else {
                found.extend(profiles);
            }
        }
    }

    if let Some(exe_path) = find_binary(&["firefox"]) {
        let exe_str = exe_path.to_string_lossy().to_string();
        found.push(DetectedBrowser {
            suggested_id: "firefox".to_string(),
            display_name: "Mozilla Firefox".to_string(),
            executable: exe_str.clone(),
            args: Vec::new(),
        });

        let profiles = home
            .as_ref()
            .map(|h| h.join(".mozilla/firefox/profiles.ini"))
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|ini| parse_firefox_profiles_ini(&ini, &exe_str))
            .unwrap_or_default();
        if profiles.len() > 1 {
            found.extend(profiles);
        }
    }

    found
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_handles_spaces_and_symbols() {
        assert_eq!(slugify("Profile 1"), "profile_1");
        assert_eq!(slugify("Default"), "default");
        assert_eq!(slugify("  Work--Dev! "), "work_dev");
        assert_eq!(slugify("!!!"), "browser");
    }

    #[test]
    fn parses_chromium_local_state_profiles() {
        let sample = r#"{
            "profile": {
                "info_cache": {
                    "Default": { "name": "Personal", "shortcut_name": "Personal" },
                    "Profile 2": { "name": "example.com", "shortcut_name": "Alex (example.com)" }
                }
            }
        }"#;
        let exe = r"C:\Program Files\Google\Chrome\Application\chrome.exe";
        let results = parse_chromium_local_state(sample, "chrome", "Google Chrome", exe);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].suggested_id, "chrome_default");
        assert_eq!(results[0].display_name, "Google Chrome — Personal (Default)");
        assert_eq!(results[0].args, vec!["--profile-directory=Default"]);
        assert_eq!(results[1].suggested_id, "chrome_profile_2");
        assert_eq!(
            results[1].display_name,
            "Google Chrome — Alex (example.com) (Profile 2)"
        );
        assert_eq!(results[1].args, vec!["--profile-directory=Profile 2"]);
    }

    #[test]
    fn parses_firefox_profiles_ini() {
        let ini = r#"
[General]
StartWithLastProfile=1

[Profile0]
Name=default-release
IsRelative=1
Path=abc.default-release

[Profile1]
Name=work
IsRelative=1
Path=xyz.work
"#;
        let exe = r"C:\Program Files\Mozilla Firefox\firefox.exe";
        let profiles = parse_firefox_profiles_ini(ini, exe);
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].suggested_id, "firefox_default_release");
        assert_eq!(profiles[0].args, vec!["-P", "default-release"]);
        assert_eq!(profiles[1].suggested_id, "firefox_work");
        assert_eq!(profiles[1].args, vec!["-P", "work"]);
    }
}
