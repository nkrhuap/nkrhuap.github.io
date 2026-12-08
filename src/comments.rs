use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const DEFAULT_TTL_DAYS: u64 = 7;
const MAX_COMMENTS: usize = 3;
const BRT_OFFSET_SECS: i64 = -3 * 3600;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentEntry {
    pub text: String,
    pub timestamp: u64,
    pub date: String,
    #[serde(default = "default_ttl_days")]
    pub ttl_days: u64,
}

fn default_ttl_days() -> u64 {
    DEFAULT_TTL_DAYS
}

/// Converts `<br>`, `</br>`, `<br/>` (and spacing/case variants) to real line breaks.
fn normalize_line_breaks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        match rest[start..].find('>') {
            Some(rel_end) => {
                let end = start + rel_end;
                let tag: String = rest[start + 1..end]
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                if matches!(tag.to_lowercase().as_str(), "br" | "/br" | "br/" | "/br/") {
                    out.push('\n');
                } else {
                    out.push_str(&rest[start..=end]);
                }
                rest = &rest[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }

    out.push_str(rest);
    out
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Renders a comment as safe HTML.
///
/// - A line starting with `>` (or `>>`, `>>>`...) is indented by that many levels.
/// - After the indentation, a line starting with `- ` is rendered as a bullet item.
///
/// The bullet marker requires a following space/tab and non-empty content, so text
/// such as `-3 graus` or `-> seta` is left untouched. Everything is escaped.
pub fn render_comment_html(text: &str) -> String {
    let mut rendered = Vec::new();

    for line in text.split('\n') {
        let mut depth = 0usize;
        let mut rest = line;

        loop {
            let trimmed = rest.trim_start();
            match trimmed.strip_prefix('>') {
                Some(after) => {
                    depth += 1;
                    rest = after;
                }
                None => {
                    rest = trimmed;
                    break;
                }
            }
        }

        let (is_bullet, rest) = match rest.strip_prefix('-') {
            Some(after) => {
                let after = after
                    .strip_prefix(' ')
                    .or_else(|| after.strip_prefix('\t'));
                match after {
                    Some(content) if !content.trim_start().is_empty() => {
                        (true, content.trim_start())
                    }
                    _ => (false, rest),
                }
            }
            None => (false, rest),
        };

        let escaped = escape_html(rest);
        let inner = if is_bullet {
            format!("<span class=\"comment-bullet\">{escaped}</span>")
        } else {
            escaped
        };

        if depth == 0 {
            rendered.push(inner);
        } else {
            let level = depth.min(4);
            rendered.push(format!(
                "<span class=\"comment-indent comment-indent-{level}\">{inner}</span>"
            ));
        }
    }

    rendered.join("<br>")
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Formats a Unix timestamp as `DD/MM/YYYY HH:MM` in BRT (UTC-3).
pub fn format_brt_date(unix_secs: u64) -> String {
    let local_secs = unix_secs as i64 + BRT_OFFSET_SECS;
    let days = local_secs.div_euclid(86_400);
    let secs_of_day = local_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;

    let (year, month, day) = civil_from_days(days);
    format!("{day:02}/{month:02}/{year:04} {hour:02}:{minute:02}")
}

/// Converts days since 1970-01-01 to (year, month, day).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

/// Loads active (non-expired) comments, optionally prepending a new build comment,
/// limiting the list to at most 3 entries.
pub fn sync_comments(path: &Path, new_comment: Option<&str>) -> Result<Vec<CommentEntry>> {
    let now = now_unix();
    let mut entries: Vec<CommentEntry> = if path.exists() {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        if raw.trim().is_empty() {
            Vec::new()
        } else {
            serde_yaml::from_str(&raw)
                .with_context(|| format!("Failed to parse {}", path.display()))?
        }
    } else {
        Vec::new()
    };

    let mut modified = false;

    for entry in &mut entries {
        let normalized = normalize_line_breaks(&entry.text);
        if normalized != entry.text {
            entry.text = normalized;
            modified = true;
        }
    }

    if let Some(text) = new_comment.map(str::trim).filter(|t| !t.is_empty()) {
        entries.insert(
            0,
            CommentEntry {
                text: normalize_line_breaks(text),
                timestamp: now,
                date: format_brt_date(now),
                ttl_days: DEFAULT_TTL_DAYS,
            },
        );
        modified = true;
    }

    let active = filter_and_limit(entries, now);

    if modified {
        let yaml = serde_yaml::to_string(&active)?;
        fs::write(path, yaml).with_context(|| format!("Failed to write {}", path.display()))?;
    }

    Ok(active)
}

pub fn filter_and_limit(entries: Vec<CommentEntry>, now: u64) -> Vec<CommentEntry> {
    entries
        .into_iter()
        .filter(|entry| {
            let ttl_secs = entry.ttl_days.saturating_mul(86_400);
            now <= entry.timestamp.saturating_add(ttl_secs)
        })
        .take(MAX_COMMENTS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_expired_and_limits_to_three() {
        let now = 1_700_000_000;
        let entries = vec![
            CommentEntry {
                text: "1".into(),
                timestamp: now - 100,
                date: "d1".into(),
                ttl_days: 7,
            },
            CommentEntry {
                text: "expired".into(),
                timestamp: now - (8 * 86_400),
                date: "old".into(),
                ttl_days: 7,
            },
            CommentEntry {
                text: "2".into(),
                timestamp: now - 200,
                date: "d2".into(),
                ttl_days: 7,
            },
            CommentEntry {
                text: "3".into(),
                timestamp: now - 300,
                date: "d3".into(),
                ttl_days: 7,
            },
            CommentEntry {
                text: "4".into(),
                timestamp: now - 400,
                date: "d4".into(),
                ttl_days: 7,
            },
        ];

        let active = filter_and_limit(entries, now);
        let texts: Vec<&str> = active.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, vec!["1", "2", "3"]);
    }

    #[test]
    fn normalizes_br_tags_to_line_breaks() {
        assert_eq!(
            normalize_line_breaks("a<br>b</br>c<BR/>d<br />e"),
            "a\nb\nc\nd\ne"
        );
        assert_eq!(normalize_line_breaks("keep <b>bold</b>"), "keep <b>bold</b>");
        assert_eq!(normalize_line_breaks("no tags"), "no tags");
    }

    #[test]
    fn renders_indentation_and_escapes_html() {
        assert_eq!(
            render_comment_html("intro\n> item\n>> sub\nplain <b>"),
            "intro<br><span class=\"comment-indent comment-indent-1\">item</span><br><span class=\"comment-indent comment-indent-2\">sub</span><br>plain &lt;b&gt;"
        );
    }

    #[test]
    fn renders_bullet_lists() {
        assert_eq!(
            render_comment_html("- um\n-\tdois"),
            "<span class=\"comment-bullet\">um</span><br><span class=\"comment-bullet\">dois</span>"
        );
        assert_eq!(
            render_comment_html("> - item\n>> - sub"),
            "<span class=\"comment-indent comment-indent-1\"><span class=\"comment-bullet\">item</span></span><br><span class=\"comment-indent comment-indent-2\"><span class=\"comment-bullet\">sub</span></span>"
        );
    }

    #[test]
    fn bullet_marker_does_not_swallow_ordinary_dashes() {
        assert_eq!(render_comment_html("-3 graus"), "-3 graus");
        assert_eq!(render_comment_html("-> seta"), "-&gt; seta");
        assert_eq!(render_comment_html("--flag"), "--flag");
        assert_eq!(render_comment_html("- "), "- ");
    }

    #[test]
    fn bullet_text_survives_yaml_roundtrip() {
        let entries = vec![CommentEntry {
            text: "- item um\n- item dois".into(),
            timestamp: 1_700_000_000,
            date: "01/01/2024 00:00".into(),
            ttl_days: 7,
        }];

        let yaml = serde_yaml::to_string(&entries).unwrap();
        let parsed: Vec<CommentEntry> = serde_yaml::from_str(&yaml).unwrap();

        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].text, entries[0].text);
    }
}
