use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Frontmatter {
    pub title: Option<String>,
    pub date: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub summary: Option<String>,
    #[serde(default)]
    pub draft: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Post {
    pub title: String,
    pub slug: String,
    pub date: String,
    pub tags: Vec<String>,
    pub summary: String,
    pub reading_time_min: usize,
    pub html: String,
    pub url: String,
}

pub struct ParsedNotion {
    pub title: String,
    pub date: Option<String>,
    pub tags: Vec<String>,
    pub summary: Option<String>,
    pub draft: bool,
    pub body_markdown: String,
}

/// Removes Notion's trailing 32-character hex UUID from a filename stem.
/// Example: `"Introdução a Kubernetes 426c6fb061118066929ae901112d9673"` -> `"Introdução a Kubernetes"`
pub fn strip_notion_id(stem: &str) -> &str {
    let trimmed = stem.trim();
    if trimmed.len() > 33 {
        let split_idx = trimmed.len() - 32;
        let (prefix, suffix) = trimmed.split_at(split_idx);
        let is_hex = suffix.bytes().all(|b| b.is_ascii_hexdigit());
        if is_hex && prefix.ends_with([' ', '-', '_']) {
            return prefix[..prefix.len() - 1].trim();
        }
    }
    trimmed
}

/// Converts a title or filename into a URL-safe ASCII slug.
pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_dash = false;

    for ch in input.chars() {
        let mapped = match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            _ => {
                if !prev_dash && !out.is_empty() {
                    out.push('-');
                    prev_dash = true;
                }
                continue;
            }
        };
        out.push(mapped);
        prev_dash = false;
    }

    while out.ends_with('-') {
        out.pop();
    }

    if out.is_empty() {
        "post".to_string()
    } else {
        out
    }
}

/// Parses a Notion-exported Markdown document.
/// Supports both standard YAML frontmatter (`---`) and Notion's default
/// `# Title` + optional `Key: Value` property lines.
pub fn parse_notion_document(raw: &str, filename_stem: &str) -> ParsedNotion {
    let normalized = raw.replace("\r\n", "\n");
    let clean_stem = strip_notion_id(filename_stem);

    if let Some((fm, rest)) = extract_yaml_frontmatter(&normalized) {
        let (title_from_h1, body_after_h1) = extract_leading_h1(rest);
        let title = fm
            .title
            .filter(|t| !t.trim().is_empty())
            .or(title_from_h1)
            .unwrap_or_else(|| clean_stem.to_string());

        return ParsedNotion {
            title,
            date: fm.date.filter(|d| !d.trim().is_empty()),
            tags: fm.tags,
            summary: fm.summary.filter(|s| !s.trim().is_empty()),
            draft: fm.draft,
            body_markdown: body_after_h1.to_string(),
        };
    }

    let (title_from_h1, after_h1) = extract_leading_h1(&normalized);
    let (props, body) = extract_notion_properties(after_h1);

    ParsedNotion {
        title: title_from_h1.unwrap_or_else(|| clean_stem.to_string()),
        date: props.date,
        tags: props.tags,
        summary: props.summary,
        draft: props.draft,
        body_markdown: body.to_string(),
    }
}

fn extract_yaml_frontmatter(input: &str) -> Option<(Frontmatter, &str)> {
    let rest = input.strip_prefix("---\n")?;
    let end_idx = rest.find("\n---\n")?;
    let yaml_str = &rest[..end_idx];
    let body = &rest[end_idx + 5..];
    let fm: Frontmatter = serde_yaml::from_str(yaml_str).ok()?;
    Some((fm, body))
}

fn extract_leading_h1(input: &str) -> (Option<String>, &str) {
    let trimmed_start = input.trim_start_matches(['\n', ' ', '\t']);
    if let Some(after_hash) = trimmed_start.strip_prefix("# ") {
        if let Some(newline_idx) = after_hash.find('\n') {
            let title = after_hash[..newline_idx].trim().to_string();
            let rest = &after_hash[newline_idx + 1..];
            return (Some(title), rest);
        } else {
            return (Some(after_hash.trim().to_string()), "");
        }
    }
    (None, input)
}

fn extract_notion_properties(input: &str) -> (Frontmatter, &str) {
    let mut fm = Frontmatter::default();
    let mut offset = 0;
    let mut consumed_any = false;

    for line in input.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            offset += line.len();
            if consumed_any {
                break;
            }
            continue;
        }

        if let Some((key, val)) = trimmed.split_once(':') {
            let key_lc = key.trim().to_ascii_lowercase();
            let val_trimmed = val.trim();
            match key_lc.as_str() {
                "date" | "data" | "created" => {
                    if !val_trimmed.is_empty() {
                        fm.date = Some(val_trimmed.to_string());
                    }
                    offset += line.len();
                    consumed_any = true;
                    continue;
                }
                "tags" | "tag" => {
                    fm.tags = val_trimmed
                        .split(',')
                        .map(|t| t.trim().to_string())
                        .filter(|t| !t.is_empty())
                        .collect();
                    offset += line.len();
                    consumed_any = true;
                    continue;
                }
                "summary" | "resumo" | "description" => {
                    if !val_trimmed.is_empty() {
                        fm.summary = Some(val_trimmed.to_string());
                    }
                    offset += line.len();
                    consumed_any = true;
                    continue;
                }
                "draft" | "rascunho" => {
                    fm.draft = matches!(
                        val_trimmed.to_ascii_lowercase().as_str(),
                        "true" | "sim" | "yes" | "1"
                    );
                    offset += line.len();
                    consumed_any = true;
                    continue;
                }
                _ => {}
            }
        }

        break;
    }

    if consumed_any {
        (fm, &input[offset..])
    } else {
        (fm, input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_notion_uuid_from_filename() {
        let raw = "Introdução a Kubernetes 426c6fb061118066929ae901112d9673";
        assert_eq!(strip_notion_id(raw), "Introdução a Kubernetes");
        assert_eq!(slugify(strip_notion_id(raw)), "introducao-a-kubernetes");
    }

    #[test]
    fn parses_h1_without_frontmatter() {
        let md = "# Introdução a Kubernetes\n\nKubernetes é uma plataforma.";
        let parsed = parse_notion_document(md, "fallback 426c6fb061118066929ae901112d9673");
        assert_eq!(parsed.title, "Introdução a Kubernetes");
        assert_eq!(parsed.body_markdown.trim(), "Kubernetes é uma plataforma.");
    }
}
