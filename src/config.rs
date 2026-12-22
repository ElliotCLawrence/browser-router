use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    #[serde(default)]
    pub log_file: Option<String>,
    pub default: BrowserTarget,
    #[serde(default)]
    pub browsers: HashMap<String, BrowserDef>,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BrowserDef {
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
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

    fn lookup_target<'a>(&'a self, target: &'a BrowserTarget) -> Result<&'a BrowserDef, String> {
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

pub fn load_config(path: &Path) -> Result<Config, String> {
    let contents = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read config '{}': {e}", path.display()))?;
    let config: Config = serde_json::from_str(&contents)
        .map_err(|e| format!("Failed to parse JSON in '{}': {e}", path.display()))?;
    config.validate()?;
    Ok(config)
}

pub fn resolve_log_path(log_file: &str) -> PathBuf {
    let candidate = PathBuf::from(log_file);
    if candidate.is_absolute() {
        candidate
    } else if let Ok(dir) = exe_dir() {
        dir.join(candidate)
    } else {
        candidate
    }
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
