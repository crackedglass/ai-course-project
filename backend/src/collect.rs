use crate::dedup::dedup;
use crate::models::Finding;
use crate::sources::{collect_registry, collect_skills};
use reqwest::Client;

/// Fetches bounded live sources and returns deduplicated findings plus
/// source warnings. One failing source leaves the other intact; the
/// caller decides how to grade the run status.
pub async fn collect(client: &Client, days: i64) -> (Vec<Finding>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut findings = Vec::new();

    match collect_registry(client, days).await {
        Ok((mut registry_findings, mut registry_warnings)) => {
            findings.append(&mut registry_findings);
            warnings.append(&mut registry_warnings);
        }
        Err(e) => warnings.push(format!("MCP Registry: ошибка сбора ({e}).")),
    }
    let (mut skill_findings, mut skill_warnings) = collect_skills(client).await;
    findings.append(&mut skill_findings);
    warnings.append(&mut skill_warnings);

    (dedup(findings), warnings)
}

#[cfg(test)]
mod tests {
    use crate::sources::{parse_page, SKILL_URLS};

    #[test]
    fn parses_registry_page_fixture() {
        let payload = r#"{
          "servers": [
            {
              "server": {"name": "io.github.demo/logs-server", "description": "Search log entries by request id", "version": "1.2.0"},
              "_meta": {"io.modelcontextprotocol.registry/official": {"status": "active", "isLatest": true, "publishedAt": "2026-12-10T08:00:00.000Z"}}
            },
            {
              "server": {"name": "io.github.demo/broken", "description": "", "version": "0.1.0"},
              "_meta": {"io.modelcontextprotocol.registry/official": {"status": "active", "isLatest": true, "publishedAt": "2026-12-10T08:00:00.000Z"}}
            },
            {
              "server": {"name": "io.github.demo/old", "description": "superseded", "version": "0.9.0"},
              "_meta": {"io.modelcontextprotocol.registry/official": {"status": "active", "isLatest": false, "publishedAt": "2026-11-01T08:00:00.000Z"}}
            }
          ],
          "metadata": {"nextCursor": "abc"}
        }"#;
        let page = parse_page(payload);
        assert_eq!(page.findings.len(), 1);
        assert_eq!(page.warnings.len(), 2, "empty description and non-latest are skipped with warnings");
        let finding = &page.findings[0];
        assert_eq!(finding.kind, "MCP");
        assert_eq!(finding.registry_id.as_deref(), Some("io.github.demo/logs-server"));
        assert!(finding.date.is_some());
        assert_eq!(finding.date_kind, "registry publication");
        assert!(finding.url.ends_with("/versions/1.2.0"));
        assert_eq!(page.next_cursor.as_deref(), Some("abc"));
    }

    #[test]
    fn malformed_payload_produces_warning_only() {
        let page = parse_page("not json at all");
        assert!(page.findings.is_empty());
        assert_eq!(page.warnings.len(), 1);
        assert!(page.next_cursor.is_none());
    }

    #[test]
    fn skill_list_is_curated_and_raw() {
        assert!(SKILL_URLS.iter().all(|url| url.starts_with("https://raw.githubusercontent.com/")));
        assert!(SKILL_URLS.iter().all(|url| url.ends_with("SKILL.md")));
    }
}
