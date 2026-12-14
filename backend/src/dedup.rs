use crate::models::{Finding, KIND_MCP};
use std::collections::HashSet;

/// Normalizes an http(s) URL for deduplication: lowercase scheme/host,
/// drop default ports, userinfo and trailing slash. Returns "" for
/// anything that is not a plain http(s) URL.
pub fn normalize_url(value: &str) -> String {
    let Ok(url) = url::Url::parse(value.trim()) else {
        return String::new();
    };
    if !matches!(url.scheme(), "http" | "https") {
        return String::new();
    }
    let Some(host) = url.host_str() else {
        return String::new();
    };
    if url.username() != "" || url.password().is_some() {
        return String::new();
    }
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_lowercase()
    };
    let authority = match url.port() {
        Some(port) if !is_default_port(url.scheme(), port) => format!("{host}:{port}"),
        _ => host,
    };
    let path = url.path().trim_end_matches('/').to_string();
    let query = url.query().unwrap_or("");
    format!("{}://{}{}{}", url.scheme(), authority, path, if query.is_empty() { String::new() } else { format!("?{query}") })
}

fn is_default_port(scheme: &str, port: u16) -> bool {
    (scheme == "http" && port == 80) || (scheme == "https" && port == 443)
}

fn identity_keys(finding: &Finding) -> HashSet<String> {
    let mut keys = HashSet::new();
    let url = normalize_url(&finding.url);
    if !url.is_empty() {
        keys.insert(format!("url|{}|{}", finding.kind, url));
    }
    if finding.kind == KIND_MCP {
        if let Some(id) = &finding.registry_id {
            keys.insert(format!("registry|{id}"));
        }
    }
    keys
}

fn older_date(a: &Option<chrono::DateTime<chrono::Utc>>, b: &Option<chrono::DateTime<chrono::Utc>>) -> Option<chrono::DateTime<chrono::Utc>> {
    match (a, b) {
        (Some(x), Some(y)) => Some(*x.min(y)),
        (Some(x), None) => Some(*x),
        (None, Some(y)) => Some(*y),
        (None, None) => None,
    }
}

/// Merges duplicate findings (same normalized URL or same registry id)
/// into one record carrying the union of sources and the older of the
/// two dates — a conservative choice for the freshness window.
pub fn dedup(findings: Vec<Finding>) -> Vec<Finding> {
    let mut groups: Vec<(HashSet<String>, Finding)> = Vec::new();
    for finding in findings {
        let mut keys = identity_keys(&finding);
        let mut merged_sources = finding.sources.clone();
        let mut item = finding;
        let mut absorbed: Vec<usize> = Vec::new();
        for (index, (group_keys, group_item)) in groups.iter().enumerate() {
            if keys.is_disjoint(group_keys) {
                continue;
            }
            keys.extend(group_keys.iter().cloned());
            merged_sources.extend(group_item.sources.iter().cloned());
            item.date = older_date(&item.date, &group_item.date);
            absorbed.push(index);
        }
        for index in absorbed.into_iter().rev() {
            groups.remove(index);
        }
        merged_sources.sort();
        let mut seen_urls = HashSet::new();
        merged_sources.retain(|source| {
            seen_urls.insert(if normalize_url(source).is_empty() { source.clone() } else { normalize_url(source) })
        });
        item.sources = merged_sources;
        groups.push((keys, item));
    }
    groups.into_iter().map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn finding(kind: &str, name: &str, url: &str, date: Option<i64>) -> Finding {
        Finding {
            kind: kind.to_string(),
            name: name.to_string(),
            description: format!("desc {name}"),
            url: url.to_string(),
            registry_id: (kind == "MCP").then(|| name.to_string()),
            date: date.map(|ts| chrono::Utc.timestamp_opt(ts, 0).unwrap()),
            date_kind: if date.is_some() { "publication".to_string() } else { "unknown".to_string() },
            sources: vec![url.to_string()],
        }
    }

    #[test]
    fn normalizes_urls() {
        assert_eq!(
            normalize_url("HTTPS://Example.COM:443/a/b/?x=1"),
            "https://example.com/a/b?x=1"
        );
        assert_eq!(normalize_url("https://example.com"), "https://example.com");
        assert_eq!(normalize_url("https://user:pw@example.com/"), "");
        assert_eq!(normalize_url("ftp://example.com"), "");
        assert_eq!(normalize_url("not a url"), "");
    }

    #[test]
    fn merges_duplicates_and_unions_sources() {
        let a = finding("MCP", "logs-server", "https://example.com/a/", None);
        let mut b = finding("MCP", "logs-server", "https://EXAMPLE.com/a", Some(100));
        b.sources.push("https://mirror.example.com/logs".to_string());
        let c = finding("MCP", "other", "https://example.com/other", None);
        let out = dedup(vec![a, b, c]);
        assert_eq!(out.len(), 2);
        let merged = out.iter().find(|f| f.name == "logs-server").unwrap();
        assert_eq!(merged.sources.len(), 2);
        assert!(merged.date.is_some(), "older of the two dates wins");
    }

    #[test]
    fn keeps_different_kinds_apart() {
        let a = finding("MCP", "same-name", "https://a.example.com", None);
        let b = finding("Skill", "same-name", "https://a.example.com", None);
        assert_eq!(dedup(vec![a, b]).len(), 2);
    }
}
