use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const KIND_MCP: &str = "MCP";
pub const KIND_SKILL: &str = "Skill";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSpec {
    pub name: String,
    pub keywords: String,
    pub priority: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub role: String,
    #[serde(default)]
    pub tasks: Vec<TaskSpec>,
    pub cron: String,
    pub timezone: String,
    pub days: i64,
    pub limit: i64,
    pub include_unknown: bool,
    #[serde(default)]
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub kind: String,
    pub name: String,
    pub description: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registry_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub date_kind: String,
    #[serde(default)]
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    #[serde(flatten)]
    pub finding: Finding,
    pub score: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    pub trigger: String,
    pub started_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    pub status: String,
    pub collected: i32,
    pub cards: Vec<Card>,
    pub text: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptInput {
    pub prompt: String,
}

pub const DATE_LABELS: &[(&str, &str)] = &[
    ("registry publication", "публикация в Registry"),
    ("publication", "публикация"),
    ("metadata date", "дата из метаданных"),
    ("file update", "обновление файла"),
    ("unknown", "дата неизвестна"),
];

pub fn date_label(date_kind: &str) -> &str {
    DATE_LABELS
        .iter()
        .find(|(key, _)| *key == date_kind)
        .map(|(_, label)| *label)
        .unwrap_or(date_kind)
}

pub fn parse_date(raw: &str) -> Option<DateTime<Utc>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(dt) = chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        return dt.and_hms_opt(0, 0, 0).map(|naive| {
            naive.and_utc()
        });
    }
    if let Ok(dt) = DateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S") {
        return Some(dt.with_timezone(&Utc));
    }
    None
}
