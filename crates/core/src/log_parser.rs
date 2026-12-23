use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub timestamp: String,
    pub rule: String,
    pub fg: String,
    pub parent: String,
    pub mods: String,
    pub title: String,
    pub url: String,
    pub exec: String,
    pub raw: String,
    pub is_error: bool,
}

fn extract_quoted_field(line: &str, key: &str) -> String {
    let needle = format!("{key}=\"");
    let Some(start_idx) = line.find(&needle) else {
        return String::new();
    };
    let rest = &line[start_idx + needle.len()..];
    let mut end_idx = rest.len();
    for (i, ch) in rest.char_indices() {
        if ch == '"' {
            let after = &rest[i + 1..];
            if after.is_empty()
                || after.starts_with(" fg=\"")
                || after.starts_with(" parent=\"")
                || after.starts_with(" mods=\"")
                || after.starts_with(" title=\"")
                || after.starts_with(" url=\"")
                || after.starts_with(" exec=\"")
                || after.starts_with(" args=")
            {
                end_idx = i;
                break;
            }
        }
    }
    rest[..end_idx].to_string()
}

pub fn parse_log_line(line: &str) -> Option<LogEntry> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (timestamp, body) = if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some(close) = rest.find(']') {
            let ts = rest[..close].to_string();
            let b = rest[close + 1..].trim_start();
            (ts, b)
        } else {
            (String::new(), trimmed)
        }
    } else {
        (String::new(), trimmed)
    };

    if body.starts_with("ERROR ") {
        return Some(LogEntry {
            timestamp,
            rule: "ERROR".to_string(),
            fg: String::new(),
            parent: String::new(),
            mods: String::new(),
            title: String::new(),
            url: String::new(),
            exec: String::new(),
            raw: body.to_string(),
            is_error: true,
        });
    }

    Some(LogEntry {
        timestamp,
        rule: extract_quoted_field(body, "rule"),
        fg: extract_quoted_field(body, "fg"),
        parent: extract_quoted_field(body, "parent"),
        mods: extract_quoted_field(body, "mods"),
        title: extract_quoted_field(body, "title"),
        url: extract_quoted_field(body, "url"),
        exec: extract_quoted_field(body, "exec"),
        raw: trimmed.to_string(),
        is_error: false,
    })
}

pub fn read_recent_logs(path: &Path, limit: usize) -> Result<Vec<LogEntry>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let contents = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read log file '{}': {e}", path.display()))?;
    let mut entries: Vec<LogEntry> = contents.lines().filter_map(parse_log_line).collect();
    entries.reverse();
    entries.truncate(limit);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_log_line() {
        let line = r#"[2026-12-22T04:10:00Z] rule="Slack Atlassian" fg="Slack.exe" parent="Slack.exe" title="general - Team - Slack" url="https://team.atlassian.net/wiki" exec="C:\Program Files\Google\Chrome\Application\chrome.exe" args=["--profile-directory=Default", "https://team.atlassian.net/wiki"]"#;
        let entry = parse_log_line(line).expect("should parse");
        assert!(!entry.is_error);
        assert_eq!(entry.timestamp, "2026-12-22T04:10:00Z");
        assert_eq!(entry.rule, "Slack Atlassian");
        assert_eq!(entry.fg, "Slack.exe");
        assert_eq!(entry.parent, "Slack.exe");
        assert_eq!(entry.title, "general - Team - Slack");
        assert_eq!(entry.url, "https://team.atlassian.net/wiki");
        assert!(entry.exec.ends_with("chrome.exe"));
    }

    #[test]
    fn parses_error_log_line() {
        let line = "[2026-12-22T04:11:00Z] ERROR Failed to launch browser";
        let entry = parse_log_line(line).expect("should parse");
        assert!(entry.is_error);
        assert_eq!(entry.rule, "ERROR");
        assert!(entry.raw.contains("Failed to launch browser"));
    }
}
