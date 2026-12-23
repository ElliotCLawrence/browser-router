use crate::config::{Config, ResolvedCommand, Rule};
use crate::source::SourceContext;
use url::Url;

/// Case-insensitive glob matcher supporting `*` (0+ chars) and `?` (1 char).
/// Iterative two-pointer algorithm avoids catastrophic backtracking.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().flat_map(|c| c.to_lowercase()).collect();
    let t: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();

    let mut pi = 0usize;
    let mut ti = 0usize;
    let mut star_pi: Option<usize> = None;
    let mut star_ti = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            pi += 1;
            star_ti = ti;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }

    pi == p.len()
}

/// Validates that the argument is a syntactically valid `http` or `https` URL.
/// This also prevents CLI flag injection (e.g., `--something` or `file://`).
pub fn validate_http_url(raw_url: &str) -> Result<Url, String> {
    let parsed = Url::parse(raw_url).map_err(|e| format!("Invalid URL '{raw_url}': {e}"))?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed),
        other => Err(format!(
            "Unsupported URL scheme '{other}'. Only http and https URLs are allowed."
        )),
    }
}

fn process_matches_pattern(pattern: &str, process_name: &str) -> bool {
    if wildcard_match(pattern, process_name) {
        return true;
    }
    if process_name.len() > 4 {
        let split = process_name.len() - 4;
        if let (Some(stem), Some(ext)) = (process_name.get(..split), process_name.get(split..)) {
            if ext.eq_ignore_ascii_case(".exe") {
                return wildcard_match(pattern, stem);
            }
        }
    }
    false
}

pub fn normalize_modifier(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "shift" => Some("shift"),
        "alt" | "option" | "opt" => Some("alt"),
        "ctrl" | "control" => Some("ctrl"),
        "cmd" | "command" | "meta" | "super" | "win" => Some("cmd"),
        _ => None,
    }
}

pub fn modifier_expr_matches(expr: &str, held: &[String]) -> bool {
    let required: Vec<&'static str> = expr
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(normalize_modifier)
        .collect();

    if required.is_empty() {
        return false;
    }

    // Ensure unknown tokens in the chord don't silently get ignored and match prematurely.
    let raw_parts_count = expr
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .count();
    if required.len() != raw_parts_count {
        return false;
    }

    let held_norm: Vec<&'static str> = held
        .iter()
        .filter_map(|m| normalize_modifier(m))
        .collect();

    required.iter().all(|req| held_norm.contains(req))
}

fn rule_matches(rule: &Rule, raw_url: &str, host: &str, ctx: &SourceContext) -> bool {
    if !rule.modifiers.is_empty() {
        let mod_ok = rule
            .modifiers
            .iter()
            .any(|expr| modifier_expr_matches(expr, &ctx.modifiers));
        if !mod_ok {
            return false;
        }
    }

    if !rule.sources.is_empty() {
        let candidates = ctx.candidate_processes();
        let source_ok = rule
            .sources
            .iter()
            .any(|pattern| candidates.iter().any(|proc_name| process_matches_pattern(pattern, proc_name)));
        if !source_ok {
            return false;
        }
    }

    if !rule.window_titles.is_empty() {
        let Some(ref title) = ctx.foreground_window_title else {
            return false;
        };
        let title_ok = rule
            .window_titles
            .iter()
            .any(|pattern| wildcard_match(pattern, title));
        if !title_ok {
            return false;
        }
    }

    if !rule.domains.is_empty() {
        if host.is_empty() {
            return false;
        }
        let domain_ok = rule
            .domains
            .iter()
            .any(|pattern| wildcard_match(pattern, host));
        if !domain_ok {
            return false;
        }
    }

    if !rule.urls.is_empty() {
        let url_ok = rule
            .urls
            .iter()
            .any(|pattern| wildcard_match(pattern, raw_url));
        if !url_ok {
            return false;
        }
    }

    true
}

pub fn route(
    config: &Config,
    raw_url: &str,
    ctx: &SourceContext,
) -> Result<ResolvedCommand, String> {
    let parsed = validate_http_url(raw_url)?;
    let host = parsed.host_str().unwrap_or("").trim_end_matches('.');

    for (index, rule) in config.rules.iter().enumerate() {
        if rule_matches(rule, raw_url, host, ctx) {
            let label = rule
                .name
                .clone()
                .unwrap_or_else(|| format!("rule #{index}"));
            return config.resolve_target(&rule.browser, &rule.extra_args, raw_url, label);
        }
    }

    config.resolve_target(&config.default, &[], raw_url, "default".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BrowserDef, BrowserTarget};
    use std::collections::BTreeMap;

    fn sample_config(rules: Vec<Rule>) -> Config {
        let mut browsers = BTreeMap::new();
        browsers.insert(
            "chrome".to_string(),
            BrowserDef {
                executable: r"C:\Program Files\Google\Chrome\Application\chrome.exe".to_string(),
                args: vec!["--profile-directory=Default".to_string()],
            },
        );
        browsers.insert(
            "firefox".to_string(),
            BrowserDef {
                executable: r"C:\Program Files\Mozilla Firefox\firefox.exe".to_string(),
                args: vec![],
            },
        );

        Config {
            log_file: None,
            default: BrowserTarget::Named("firefox".to_string()),
            browsers,
            rules,
        }
    }

    #[test]
    fn wildcard_matching_basics() {
        assert!(wildcard_match("*.atlassian.net", "myteam.atlassian.net"));
        assert!(wildcard_match("*.ATlassian.NET", "MyTeam.atlassian.net"));
        assert!(!wildcard_match("*.atlassian.net", "evilatlassian.net"));
        assert!(!wildcard_match("*.atlassian.net", "atlassian.net"));
        assert!(wildcard_match("slack", "Slack"));
        assert!(wildcard_match("foo?bar", "fooXbar"));
        assert!(!wildcard_match("foo?bar", "foobar"));
        assert!(wildcard_match("*jira*browse*", "https://org.atlassian.net/jira/browse/ABC-1"));
        assert!(wildcard_match("***", "anything"));
    }

    #[test]
    fn url_scheme_validation() {
        assert!(validate_http_url("https://example.com/path").is_ok());
        assert!(validate_http_url("http://localhost:8080").is_ok());
        assert!(validate_http_url("javascript:alert(1)").is_err());
        assert!(validate_http_url("file:///C:/Windows/System32/cmd.exe").is_err());
        assert!(validate_http_url("--new-window").is_err());
    }

    #[test]
    fn source_only_rule_matches_exe_or_stem() {
        let cfg = sample_config(vec![Rule {
            name: Some("Slack to Chrome".into()),
            sources: vec!["slack".into()],
            window_titles: vec![],
            domains: vec![],
            urls: vec![],
            modifiers: vec![],
            browser: BrowserTarget::Named("chrome".into()),
            extra_args: vec![],
        }]);

        let ctx = SourceContext {
            foreground_process: Some("Slack.exe".into()),
            ..Default::default()
        };
        let res = route(&cfg, "https://example.com", &ctx).unwrap();
        assert_eq!(res.matched_rule, "Slack to Chrome");
        assert!(res.executable.ends_with("chrome.exe"));
    }

    #[test]
    fn broker_foreground_falls_back_to_non_broker_parent() {
        let cfg = sample_config(vec![Rule {
            name: Some("Slack to Chrome".into()),
            sources: vec!["slack".into()],
            window_titles: vec![],
            domains: vec![],
            urls: vec![],
            modifiers: vec![],
            browser: BrowserTarget::Named("chrome".into()),
            extra_args: vec![],
        }]);

        let ctx = SourceContext {
            foreground_process: Some("explorer.exe".into()),
            parent_process: Some("slack.exe".into()),
            ..Default::default()
        };
        let res = route(&cfg, "https://example.com", &ctx).unwrap();
        assert_eq!(res.matched_rule, "Slack to Chrome");
    }

    #[test]
    fn domain_rule_handles_wildcards_and_trailing_dot() {
        let cfg = sample_config(vec![Rule {
            name: Some("Atlassian".into()),
            sources: vec![],
            window_titles: vec![],
            domains: vec!["*.atlassian.net".into()],
            urls: vec![],
            modifiers: vec![],
            browser: BrowserTarget::Named("chrome".into()),
            extra_args: vec![],
        }]);

        let ctx = SourceContext::default();
        assert_eq!(
            route(&cfg, "https://team.atlassian.net./wiki", &ctx)
                .unwrap()
                .matched_rule,
            "Atlassian"
        );
        assert_eq!(
            route(&cfg, "https://evilatlassian.net/wiki", &ctx)
                .unwrap()
                .matched_rule,
            "default"
        );
    }

    #[test]
    fn compound_rule_requires_all_conditions() {
        let cfg = sample_config(vec![Rule {
            name: Some("Slack Atlassian".into()),
            sources: vec!["slack".into()],
            window_titles: vec![],
            domains: vec!["*.atlassian.net".into()],
            urls: vec![],
            modifiers: vec![],
            browser: BrowserTarget::Named("chrome".into()),
            extra_args: vec![],
        }]);

        let from_slack = SourceContext {
            foreground_process: Some("slack.exe".into()),
            ..Default::default()
        };
        let from_teams = SourceContext {
            foreground_process: Some("ms-teams.exe".into()),
            ..Default::default()
        };

        assert_eq!(
            route(&cfg, "https://team.atlassian.net/wiki", &from_slack)
                .unwrap()
                .matched_rule,
            "Slack Atlassian"
        );
        assert_eq!(
            route(&cfg, "https://example.com", &from_slack)
                .unwrap()
                .matched_rule,
            "default"
        );
        assert_eq!(
            route(&cfg, "https://team.atlassian.net/wiki", &from_teams)
                .unwrap()
                .matched_rule,
            "default"
        );
    }

    #[test]
    fn window_title_and_url_matching() {
        let cfg = sample_config(vec![
            Rule {
                name: Some("Title rule".into()),
                sources: vec![],
                window_titles: vec!["* - Slack*".into()],
                domains: vec![],
                urls: vec![],
                modifiers: vec![],
                browser: BrowserTarget::Named("chrome".into()),
                extra_args: vec![],
            },
            Rule {
                name: Some("URL path rule".into()),
                sources: vec![],
                window_titles: vec![],
                domains: vec![],
                urls: vec!["https://example.com/admin/*".into()],
                modifiers: vec![],
                browser: BrowserTarget::Named("chrome".into()),
                extra_args: vec![],
            },
        ]);

        let with_title = SourceContext {
            foreground_window_title: Some("general - Slack".into()),
            ..Default::default()
        };
        assert_eq!(
            route(&cfg, "https://other.org", &with_title)
                .unwrap()
                .matched_rule,
            "Title rule"
        );
        assert_eq!(
            route(&cfg, "https://example.com/admin/panel", &SourceContext::default())
                .unwrap()
                .matched_rule,
            "URL path rule"
        );
    }

    #[test]
    fn first_rule_wins_and_extra_args_and_url_placeholder() {
        let mut cfg = sample_config(vec![
            Rule {
                name: Some("First".into()),
                sources: vec!["slack".into()],
                window_titles: vec![],
                domains: vec![],
                urls: vec![],
                modifiers: vec![],
                browser: BrowserTarget::Named("chrome".into()),
                extra_args: vec!["--new-window".into()],
            },
            Rule {
                name: Some("Second".into()),
                sources: vec!["slack".into()],
                window_titles: vec![],
                domains: vec![],
                urls: vec![],
                modifiers: vec![],
                browser: BrowserTarget::Named("firefox".into()),
                extra_args: vec![],
            },
        ]);

        let from_slack = SourceContext {
            foreground_process: Some("slack.exe".into()),
            ..Default::default()
        };
        let res = route(&cfg, "https://example.com", &from_slack).unwrap();
        assert_eq!(res.matched_rule, "First");
        assert_eq!(
            res.args,
            vec!["--profile-directory=Default", "--new-window", "https://example.com"]
        );

        cfg.rules[0].extra_args = vec!["--app={url}".into()];
        let res_placeholder = route(&cfg, "https://example.com", &from_slack).unwrap();
        assert_eq!(
            res_placeholder.args,
            vec!["--profile-directory=Default", "--app=https://example.com"]
        );
    }

    #[test]
    fn config_validation_rejects_empty_rule_and_unknown_browser() {
        let empty_rule = sample_config(vec![Rule {
            name: Some("Empty".into()),
            sources: vec![],
            window_titles: vec![],
            domains: vec![],
            urls: vec![],
            modifiers: vec![],
            browser: BrowserTarget::Named("chrome".into()),
            extra_args: vec![],
        }]);
        assert!(empty_rule.validate().is_err());

        let unknown_browser = sample_config(vec![Rule {
            name: Some("BadBrowser".into()),
            sources: vec!["slack".into()],
            window_titles: vec![],
            domains: vec![],
            urls: vec![],
            modifiers: vec![],
            browser: BrowserTarget::Named("nonexistent".into()),
            extra_args: vec![],
        }]);
        assert!(unknown_browser.validate().is_err());
    }

    #[test]
    fn modifier_override_beats_source_rule_when_held() {
        let cfg = sample_config(vec![
            Rule {
                name: Some("Hold Alt -> Firefox".into()),
                sources: vec![],
                window_titles: vec![],
                domains: vec![],
                urls: vec![],
                modifiers: vec!["alt".into()],
                browser: BrowserTarget::Named("firefox".into()),
                extra_args: vec![],
            },
            Rule {
                name: Some("Slack to Chrome".into()),
                sources: vec!["slack".into()],
                window_titles: vec![],
                domains: vec![],
                urls: vec![],
                modifiers: vec![],
                browser: BrowserTarget::Named("chrome".into()),
                extra_args: vec![],
            },
        ]);

        assert!(cfg.validate().is_ok());

        let normal_click = SourceContext {
            foreground_process: Some("Slack.exe".into()),
            ..Default::default()
        };
        assert_eq!(
            route(&cfg, "https://example.com", &normal_click)
                .unwrap()
                .matched_rule,
            "Slack to Chrome"
        );

        let alt_click = SourceContext {
            foreground_process: Some("Slack.exe".into()),
            modifiers: vec!["alt".into()],
            ..Default::default()
        };
        assert_eq!(
            route(&cfg, "https://example.com", &alt_click)
                .unwrap()
                .matched_rule,
            "Hold Alt -> Firefox"
        );
    }

    #[test]
    fn modifier_chords_aliases_and_or_lists() {
        assert!(modifier_expr_matches("option", &["alt".into()]));
        assert!(modifier_expr_matches("control", &["ctrl".into()]));
        assert!(modifier_expr_matches(
            "ctrl+shift",
            &["shift".into(), "ctrl".into()]
        ));
        assert!(!modifier_expr_matches("ctrl+shift", &["ctrl".into()]));
        assert!(!modifier_expr_matches("ctrl+unknown", &["ctrl".into()]));

        let cfg = sample_config(vec![Rule {
            name: Some("Alt or Shift".into()),
            sources: vec![],
            window_titles: vec![],
            domains: vec![],
            urls: vec![],
            modifiers: vec!["alt".into(), "shift".into()],
            browser: BrowserTarget::Named("chrome".into()),
            extra_args: vec![],
        }]);

        let shift_ctx = SourceContext {
            modifiers: vec!["shift".into()],
            ..Default::default()
        };
        assert_eq!(
            route(&cfg, "https://example.com", &shift_ctx)
                .unwrap()
                .matched_rule,
            "Alt or Shift"
        );
    }

    #[test]
    fn compound_source_and_modifier_rule() {
        let cfg = sample_config(vec![Rule {
            name: Some("Claude + Alt".into()),
            sources: vec!["claude".into()],
            window_titles: vec![],
            domains: vec![],
            urls: vec![],
            modifiers: vec!["alt".into()],
            browser: BrowserTarget::Named("firefox".into()),
            extra_args: vec![],
        }]);

        let claude_only = SourceContext {
            foreground_process: Some("claude.exe".into()),
            ..Default::default()
        };
        let alt_other = SourceContext {
            foreground_process: Some("discord.exe".into()),
            modifiers: vec!["alt".into()],
            ..Default::default()
        };
        let claude_alt = SourceContext {
            foreground_process: Some("claude.exe".into()),
            modifiers: vec!["alt".into()],
            ..Default::default()
        };

        assert_eq!(
            route(&cfg, "https://example.com", &claude_only)
                .unwrap()
                .matched_rule,
            "default"
        );
        assert_eq!(
            route(&cfg, "https://example.com", &alt_other)
                .unwrap()
                .matched_rule,
            "default"
        );
        assert_eq!(
            route(&cfg, "https://example.com", &claude_alt)
                .unwrap()
                .matched_rule,
            "Claude + Alt"
        );
    }
}
