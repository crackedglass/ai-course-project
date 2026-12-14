use crate::frontmatter::parse_frontmatter;
use crate::models::{parse_date, Finding, KIND_MCP, KIND_SKILL};
use chrono::{Duration, Utc};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration as StdDuration;

pub const REGISTRY_URL: &str = "https://registry.modelcontextprotocol.io/v0.1/servers";
pub const OFFICIAL_META: &str = "io.modelcontextprotocol.registry/official";
pub const MAX_PAGES: usize = 10;
pub const PAGE_SIZE: i64 = 100;
const REQUEST_TIMEOUT: StdDuration = StdDuration::from_secs(10);
const MAX_BYTES: usize = 2_000_000;

pub const SKILL_URLS: &[&str] = &[
    "https://raw.githubusercontent.com/anthropics/skills/main/skills/pdf/SKILL.md",
    "https://raw.githubusercontent.com/anthropics/skills/main/skills/docx/SKILL.md",
    "https://raw.githubusercontent.com/anthropics/skills/main/skills/xlsx/SKILL.md",
    "https://raw.githubusercontent.com/anthropics/skills/main/skills/frontend-design/SKILL.md",
    "https://raw.githubusercontent.com/obra/superpowers/main/skills/test-driven-development/SKILL.md",
    "https://raw.githubusercontent.com/obra/superpowers/main/skills/systematic-debugging/SKILL.md",
];

pub fn build_client() -> Client {
    Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .user_agent("MCP-Skill-Digest/1.0")
        .build()
        .expect("reqwest client builds without external state")
}

/// Fetches a URL with a hard body-size cap. Times out per request via
/// the shared client; oversized responses are rejected, never truncated.
pub async fn fetch_bounded(client: &Client, url: &str) -> Result<String, String> {
    let response = client
        .get(url)
        .header("Accept", "application/json, text/plain")
        .send()
        .await
        .map_err(|e| format!("сеть: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    let mut size = 0usize;
    let mut body: Vec<u8> = Vec::new();
    use futures_util::StreamExt;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("чтение ответа: {e}"))?;
        size += chunk.len();
        if size > MAX_BYTES {
            return Err("ответ превышает лимит размера".to_string());
        }
        body.extend_from_slice(&chunk);
    }
    let text = String::from_utf8_lossy(&body);
    Ok(text.trim_start_matches('\u{feff}').to_owned())
}

/// Converts one registry record into a finding. Active latest versions
/// only; `publishedAt` is the publication date in the registry, which
/// is not the same as a software release date.
pub fn entry_to_finding(entry: &Value) -> Result<Finding, String> {
    let server = entry.get("server").ok_or("нет server")?;
    let name = server.get("name").and_then(Value::as_str).unwrap_or("");
    let description = server.get("description").and_then(Value::as_str).unwrap_or("");
    let version = server.get("version").and_then(Value::as_str).unwrap_or("");
    if name.is_empty() || description.is_empty() {
        return Err("пустое name или description".to_string());
    }
    let meta = entry
        .get("_meta")
        .and_then(|meta| meta.get(OFFICIAL_META))
        .ok_or("нет _meta официального реестра")?;
    if meta.get("status").and_then(Value::as_str) != Some("active") {
        return Err("запись не активна".to_string());
    }
    if meta.get("isLatest").and_then(Value::as_bool) != Some(true) {
        return Err("запись не последняя версия".to_string());
    }
    let published = meta.get("publishedAt").and_then(Value::as_str).and_then(parse_date);
    let detail = format!("{REGISTRY_URL}/{}/versions/{}", encode_component(name), encode_component(version));
    Ok(Finding {
        kind: KIND_MCP.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        url: detail.clone(),
        registry_id: Some(name.to_string()),
        date: published,
        date_kind: if published.is_some() { "registry publication".to_string() } else { "unknown".to_string() },
        sources: vec![detail],
    })
}

fn encode_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Parses a registry page JSON into findings, skipping malformed records
/// with per-record warnings. Testable without network.
pub fn page_to_findings(payload: &str) -> (Vec<Finding>, Vec<String>) {
    let mut findings = Vec::new();
    let mut warnings = Vec::new();
    let value: Value = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(e) => return (findings, vec![format!("реестр: некорректный JSON ({e})")]),
    };
    let Some(records) = value.get("servers").and_then(Value::as_array) else {
        return (findings, vec!["реестр: нет массива servers".to_string()]);
    };
    for record in records {
        match entry_to_finding(record) {
            Ok(finding) => findings.push(finding),
            Err(reason) => warnings.push(format!("реестр: запись пропущена ({reason})")),
        }
    }
    (findings, warnings)
}

pub struct RegistryPage {
    pub findings: Vec<Finding>,
    pub warnings: Vec<String>,
    pub next_cursor: Option<String>,
    pub oversized_page: bool,
}

pub fn parse_page(payload: &str) -> RegistryPage {
    let (mut findings, mut warnings) = page_to_findings(payload);
    let value: Value = serde_json::from_str(payload).unwrap_or(Value::Null);
    let cursor = value
        .get("metadata")
        .and_then(|meta| meta.get("nextCursor"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|cursor| !cursor.is_empty() && cursor.len() <= 4096);
    let oversized = value
        .get("servers")
        .and_then(Value::as_array)
        .map(|array| array.len() > PAGE_SIZE as usize)
        .unwrap_or(false);
    if oversized {
        warnings.push("реестр: размер страницы превышен; часть записей пропущена.".to_string());
    }
    findings.truncate(PAGE_SIZE as usize);
    RegistryPage { findings, warnings, next_cursor: cursor, oversized_page: oversized }
}

pub async fn collect_registry(
    client: &Client,
    days: i64,
) -> Result<(Vec<Finding>, Vec<String>), String> {
    let since = (Utc::now() - Duration::days(days)).to_rfc3339_opts(chrono::format::SecondsFormat::Millis, true);
    let mut params = vec![
        ("updated_since".to_string(), since),
        ("version".to_string(), "latest".to_string()),
        ("limit".to_string(), PAGE_SIZE.to_string()),
    ];
    let mut seen_cursors = std::collections::HashSet::new();
    let mut all_findings = Vec::new();
    let mut warnings = Vec::new();
    for page in 0..MAX_PAGES {
        let query = params
            .iter()
            .map(|(key, value)| format!("{}={}", key, urlencode(value)))
            .collect::<Vec<_>>()
            .join("&");
        let url = format!("{REGISTRY_URL}?{query}");
        let payload = match fetch_bounded(client, &url).await {
            Ok(payload) => payload,
            Err(e) => {
                warnings.push(format!("{url}: ошибка получения ({e}); сбор Registry неполный."));
                return Ok((all_findings, warnings));
            }
        };
        let parsed = parse_page(&payload);
        warnings.extend(parsed.warnings);
        all_findings.extend(parsed.findings);
        match parsed.next_cursor {
            Some(cursor) if !seen_cursors.contains(&cursor) => {
                seen_cursors.insert(cursor.clone());
                params.retain(|(key, _)| key != "cursor");
                params.push(("cursor".to_string(), cursor));
                if page == MAX_PAGES - 1 {
                    warnings.push(format!("MCP Registry: достигнут лимит {MAX_PAGES} страниц; сбор неполный."));
                }
            }
            Some(_) => {
                warnings.push("реестр: повторный курсор; сбор неполный.".to_string());
                break;
            }
            None => break,
        }
    }
    Ok((all_findings, warnings))
}

pub async fn collect_skills(client: &Client) -> (Vec<Finding>, Vec<String>) {
    let mut findings = Vec::new();
    let mut warnings = Vec::new();
    for url in SKILL_URLS {
        match fetch_bounded(client, url).await.and_then(|text| parse_frontmatter(&text)) {
            Ok(fields) => {
                let date_key = ["publishedAt", "date", "updatedAt"]
                    .into_iter()
                    .find(|key| fields.get(*key).is_some_and(|value| !value.trim().is_empty()));
                let date = date_key.and_then(|key| parse_date(&fields[key]));
                let date_kind = match (date_key, date.is_some()) {
                    (Some("publishedAt"), true) => "publication",
                    (Some("date"), true) => "metadata date",
                    (Some("updatedAt"), true) => "file update",
                    _ => "unknown",
                };
                if date.is_none() {
                    warnings.push(format!("{url}: дата неизвестна; навык не считается свежим без подтверждения."));
                }
                findings.push(Finding {
                    kind: KIND_SKILL.to_string(),
                    name: fields["name"].clone(),
                    description: fields["description"].clone(),
                    url: (*url).to_string(),
                    registry_id: None,
                    date,
                    date_kind: date_kind.to_string(),
                    sources: vec![(*url).to_string()],
                });
            }
            Err(e) => warnings.push(format!("{url}: ошибка получения навыка ({e}).")),
        }
    }
    warnings.push("Skills: используется ограниченная подборка, не полный каталог; даты коммитов не считаются датами релиза.".to_string());
    (findings, warnings)
}

fn urlencode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
