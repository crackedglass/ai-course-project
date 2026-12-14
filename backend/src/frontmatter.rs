use std::collections::HashMap;

const FIELDS: &[&str] = &["name", "description", "date", "publishedAt", "updatedAt"];
const MAX_FRONTMATTER_LINES: usize = 300;

/// Reads only top-level scalar fields from `SKILL.md` frontmatter.
/// Plain, quoted (single/double) and `|`/`>` block scalars are supported;
/// tags, aliases and nested objects are rejected. This deliberately is not
/// a general YAML parser: fetched content is data, never code.
pub fn parse_frontmatter(text: &str) -> Result<HashMap<String, String>, String> {
    let lines: Vec<&str> = text.lines().collect();
    let first = lines.first().ok_or("файл пуст")?.trim_end_matches('\r');
    if first.trim() != "---" {
        return Err("frontmatter отсутствует".to_string());
    }
    let end = lines[1..MAX_FRONTMATTER_LINES.min(lines.len())]
        .iter()
        .position(|line| line.trim() == "---")
        .map(|pos| pos + 1)
        .ok_or("frontmatter не закрыт или слишком велик")?;

    let mut fields = HashMap::new();
    let mut i = 1;
    while i < end {
        let line = lines[i];
        i += 1;
        let Some((key, value)) = split_key(line) else { continue };
        if !FIELDS.contains(&key.as_str()) {
            continue;
        }
        let mut continuation: Vec<&str> = Vec::new();
        while i < end && (lines[i].trim().is_empty() || lines[i].starts_with(char::is_whitespace)) {
            continuation.push(lines[i]);
            i += 1;
        }
        let parsed = if is_block_marker(&value) {
            let block = dedent(&continuation.join("\n"));
            if value.starts_with('|') {
                block.trim().to_string()
            } else {
                block.split_whitespace().collect::<Vec<_>>().join(" ")
            }
        } else {
            let joined = format!("{} {}", value, continuation.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" "))
                .trim()
                .to_string();
            if joined.is_empty() {
                String::new()
            } else if joined.starts_with('"') {
                serde_json::from_str::<String>(&joined)
                    .map_err(|_| format!("поле {key}: не поддерживаемая кавычка"))?
            } else if joined.starts_with('\'') {
                unquote_single(&joined).ok_or(format!("поле {key}: незакрытая кавычка"))?
            } else if joined.starts_with(['!', '&', '*', '[', '{']) {
                return Err(format!("поле {key}: вложенные структуры не поддерживаются"));
            } else {
                strip_comment(&joined)
            }
        };
        if parsed.is_empty() {
            return Err(format!("поле {key} пусто"));
        }
        fields.insert(key.to_string(), parsed);
    }
    if !fields.contains_key("name") || !fields.contains_key("description") {
        return Err("нужны поля name и description".to_string());
    }
    Ok(fields)
}

fn split_key(line: &str) -> Option<(String, String)> {
    let rest = line.trim_start();
    let (key, value) = rest.split_once(':')?;
    let key = key.trim();
    if key.is_empty()
        || !key.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    Some((key.to_string(), value.trim().to_string()))
}

fn is_block_marker(value: &str) -> bool {
    value == "|" || value == ">" || value == "|-" || value == ">-" || value == "|+" || value == ">+"
}

fn dedent(block: &str) -> String {
    let indent = block
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    block
        .lines()
        .map(|line| line.get(indent..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

fn unquote_single(value: &str) -> Option<String> {
    let inner = value.strip_prefix('\'')?.strip_suffix('\'')?;
    Some(inner.replace("''", "'"))
}

fn strip_comment(value: &str) -> String {
    match value.find(" #") {
        Some(pos) => value[..pos].trim_end().to_string(),
        None => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_scalars() {
        let fields = parse_frontmatter(
            "---\nname: pdf\ndescription: PDF document handler\n---\n# Body",
        )
        .unwrap();
        assert_eq!(fields["name"], "pdf");
        assert_eq!(fields["description"], "PDF document handler");
    }

    #[test]
    fn parses_quoted_and_block_scalars() {
        let md = "---\nname: \"docx\"\ndescription: >\n  Create and edit\n  Word files\n---\nbody";
        let fields = parse_frontmatter(md).unwrap();
        assert_eq!(fields["name"], "docx");
        assert_eq!(fields["description"], "Create and edit Word files");

        let md2 = "---\nname: 'it''s fine'\ndescription: |\n  Line one\n  Line two\n---\n";
        let fields2 = parse_frontmatter(md2).unwrap();
        assert_eq!(fields2["name"], "it's fine");
        assert_eq!(fields2["description"], "Line one\nLine two");
    }

    #[test]
    fn strips_comment_and_reads_dates() {
        let md = "---\nname: x\ndescription: y # inline comment\npublishedAt: 2026-12-01T00:00:00Z # note\n---\n";
        let fields = parse_frontmatter(md).unwrap();
        assert_eq!(fields["description"], "y");
        assert_eq!(fields["publishedAt"], "2026-12-01T00:00:00Z");
    }

    #[test]
    fn rejects_missing_or_nested_or_oversized() {
        assert!(parse_frontmatter("no frontmatter here").is_err());
        assert!(parse_frontmatter("---\ndescription: only\n---\n").is_err());
        let alias = "---\nname: x\ndescription: *alias\n---\n";
        assert!(parse_frontmatter(alias).is_err(), "anchors/aliases in known fields are rejected");
        let nested_map = "---\nname: x\ndescription: {a: b}\n---\n";
        assert!(parse_frontmatter(nested_map).is_err(), "nested maps in known fields are rejected");
        let many = format!("---\n{}\n---\n", "filler: x\n".repeat(400));
        assert!(parse_frontmatter(&many).is_err());
    }
}
