use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    #[serde(default)]
    pub log_file: Option<String>,
    pub default: BrowserTarget,
    #[serde(default)]
    pub browsers: BTreeMap<String, BrowserDef>,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct BrowserDef {
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum BrowserTarget {
    Named(String),
    Inline(BrowserDef),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Rule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub window_titles: Vec<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub urls: Vec<String>,
    pub browser: BrowserTarget,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCommand {
    pub executable: String,
    pub args: Vec<String>,
    pub matched_rule: String,
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        self.lookup_target(&self.default)
            .map_err(|e| format!("Invalid default browser: {e}"))?;

        for (index, rule) in self.rules.iter().enumerate() {
            let label = rule
                .name
                .as_deref()
                .map(|n| format!("rule '{n}'"))
                .unwrap_or_else(|| format!("rule #{index}"));

            let has_condition = !rule.sources.is_empty()
                || !rule.window_titles.is_empty()
                || !rule.domains.is_empty()
                || !rule.urls.is_empty();

            if !has_condition {
                return Err(format!(
                    "{label} has no match conditions (specify at least one of: sources, window_titles, domains, urls)"
                ));
            }

            self.lookup_target(&rule.browser)
                .map_err(|e| format!("Invalid browser for {label}: {e}"))?;
        }

        Ok(())
    }

    pub fn lookup_target<'a>(&'a self, target: &'a BrowserTarget) -> Result<&'a BrowserDef, String> {
        let def = match target {
            BrowserTarget::Named(name) => self
                .browsers
                .get(name)
                .ok_or_else(|| format!("unknown browser name '{name}'"))?,
            BrowserTarget::Inline(def) => def,
        };

        if def.executable.trim().is_empty() {
            return Err("executable path must not be empty".to_string());
        }

        Ok(def)
    }

    pub fn resolve_target(
        &self,
        target: &BrowserTarget,
        extra_args: &[String],
        url: &str,
        matched_rule: String,
    ) -> Result<ResolvedCommand, String> {
        let def = self.lookup_target(target)?;

        let mut args = Vec::with_capacity(def.args.len() + extra_args.len() + 1);
        let mut replaced_placeholder = false;

        for arg in def.args.iter().chain(extra_args.iter()) {
            if arg.contains("{url}") {
                args.push(arg.replace("{url}", url));
                replaced_placeholder = true;
            } else {
                args.push(arg.clone());
            }
        }

        if !replaced_placeholder {
            args.push(url.to_string());
        }

        Ok(ResolvedCommand {
            executable: def.executable.clone(),
            args,
            matched_rule,
        })
    }
}

pub fn exe_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to determine current executable path: {e}"))?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Failed to determine executable directory".to_string())
}

pub fn default_install_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|local| PathBuf::from(local).join("BrowserRouter"))
}

pub fn resolve_config_path(explicit: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(path) = explicit {
        return if path.exists() {
            Ok(path.to_path_buf())
        } else {
            Err(format!("Config file not found: {}", path.display()))
        };
    }

    let mut checked = Vec::new();

    if let Ok(dir) = exe_dir() {
        let beside_exe = dir.join("rules.json");
        if beside_exe.exists() {
            return Ok(beside_exe);
        }
        checked.push(beside_exe);
    }

    if let Some(install_dir) = default_install_dir() {
        let local_path = install_dir.join("rules.json");
        if local_path.exists() {
            return Ok(local_path);
        }
        checked.push(local_path);
    }

    if let Some(appdata) = std::env::var_os("APPDATA") {
        let appdata_path = PathBuf::from(appdata).join("BrowserRouter").join("rules.json");
        if appdata_path.exists() {
            return Ok(appdata_path);
        }
        checked.push(appdata_path);
    }

    let searched = checked
        .iter()
        .map(|p| format!("  - {}", p.display()))
        .collect::<Vec<_>>()
        .join("\n");

    Err(format!(
        "Could not find rules.json. Checked:\n{searched}\nRun with --init-config to create a starter rules.json."
    ))
}

pub fn resolve_gui_config_path(explicit: Option<&Path>) -> PathBuf {
    if let Some(path) = explicit {
        return path.to_path_buf();
    }

    if let Ok(dir) = exe_dir() {
        let beside_exe = dir.join("rules.json");
        if beside_exe.exists() {
            return beside_exe;
        }
    }

    if let Some(install_dir) = default_install_dir() {
        let local_path = install_dir.join("rules.json");
        if local_path.exists() {
            return local_path;
        }
    }

    if let Some(appdata) = std::env::var_os("APPDATA") {
        let appdata_path = PathBuf::from(appdata).join("BrowserRouter").join("rules.json");
        if appdata_path.exists() {
            return appdata_path;
        }
    }

    if let Some(install_dir) = default_install_dir() {
        install_dir.join("rules.json")
    } else if let Ok(dir) = exe_dir() {
        dir.join("rules.json")
    } else {
        PathBuf::from("rules.json")
    }
}

pub fn load_config(path: &Path) -> Result<Config, String> {
    let contents = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read config '{}': {e}", path.display()))?;
    let config: Config = serde_json::from_str(&contents)
        .map_err(|e| format!("Failed to parse JSON in '{}': {e}", path.display()))?;
    config.validate()?;
    Ok(config)
}

pub fn save_config(path: &Path, config: &Config) -> Result<(), String> {
    config.validate()?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory '{}': {e}", parent.display()))?;
    }
    let mut json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    json.push('\n');
    fs::write(path, json)
        .map_err(|e| format!("Failed to write config '{}': {e}", path.display()))
}

pub fn resolve_log_path_for_config(log_file: &str, config_path: Option<&Path>) -> PathBuf {
    let candidate = PathBuf::from(log_file);
    if candidate.is_absolute() {
        return candidate;
    }
    if let Some(dir) = config_path
        .and_then(|p| p.parent())
        .filter(|p| !p.as_os_str().is_empty())
    {
        return dir.join(candidate);
    }
    if let Ok(dir) = exe_dir() {
        return dir.join(candidate);
    }
    candidate
}

pub fn resolve_log_path(log_file: &str) -> PathBuf {
    resolve_log_path_for_config(log_file, None)
}

pub fn default_rules_json() -> &'static str {
    r#"{
  "log_file": "browser-router.log",
  "default": "firefox",
  "browsers": {
    "chrome_work": {
      "executable": "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
      "args": ["--profile-directory=Default"]
    },
    "firefox": {
      "executable": "C:\\Program Files\\Mozilla Firefox\\firefox.exe",
      "args": []
    },
    "edge": {
      "executable": "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
      "args": []
    }
  },
  "rules": [
    {
      "name": "Slack Atlassian links to Chrome",
      "sources": ["slack"],
      "domains": ["*.atlassian.net", "atlassian.net"],
      "browser": "chrome_work"
    },
    {
      "name": "All Slack links to Chrome",
      "sources": ["slack"],
      "browser": "chrome_work"
    },
    {
      "name": "Atlassian links anywhere to Chrome",
      "domains": ["*.atlassian.net", "atlassian.net"],
      "browser": "chrome_work"
    }
  ]
}
"#
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load_config_roundtrip() {
        let mut browsers = BTreeMap::new();
        browsers.insert(
            "chrome".to_string(),
            BrowserDef {
                executable: r"C:\Program Files\Google\Chrome\Application\chrome.exe".to_string(),
                args: vec!["--profile-directory=Default".to_string()],
            },
        );
        let cfg = Config {
            log_file: Some("browser-router.log".to_string()),
            default: BrowserTarget::Named("chrome".to_string()),
            browsers,
            rules: vec![Rule {
                name: Some("Test rule".to_string()),
                sources: vec!["slack".to_string()],
                window_titles: vec![],
                domains: vec!["*.atlassian.net".to_string()],
                urls: vec![],
                browser: BrowserTarget::Named("chrome".to_string()),
                extra_args: vec![],
            }],
        };

        let tmp = std::env::temp_dir().join(format!(
            "browser_router_cfg_test_{}.json",
            std::process::id()
        ));
        save_config(&tmp, &cfg).expect("save_config should succeed");
        let loaded = load_config(&tmp).expect("load_config should succeed");
        let _ = fs::remove_file(&tmp);

        assert_eq!(loaded.default, cfg.default);
        assert_eq!(loaded.log_file, cfg.log_file);
        assert_eq!(loaded.browsers.len(), 1);
        assert_eq!(loaded.rules.len(), 1);
        assert_eq!(loaded.rules[0].name.as_deref(), Some("Test rule"));
    }

    #[test]
    fn resolve_log_path_prefers_config_dir() {
        let cfg_path = Path::new(r"C:\SomeDir\rules.json");
        assert_eq!(
            resolve_log_path_for_config("browser-router.log", Some(cfg_path)),
            PathBuf::from(r"C:\SomeDir\browser-router.log")
        );
        assert_eq!(
            resolve_log_path_for_config(r"D:\Logs\router.log", Some(cfg_path)),
            PathBuf::from(r"D:\Logs\router.log")
        );
    }
}
