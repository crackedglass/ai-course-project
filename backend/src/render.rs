use crate::models::{date_label, Card, Settings};
use chrono::{DateTime, Utc};

/// Strips control characters so fetched text cannot forge digest
/// structure (plain text is sent to Telegram without parse_mode).
pub fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_control() && c != '\t' {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn render(cards: &[Card], settings: &Settings, now: DateTime<Utc>) -> String {
    let mut lines = Vec::new();
    lines.push("# Дайджест MCP и Skills".to_string());
    lines.push(format!("Роль: {}.", sanitize(&settings.role)));
    lines.push(format!(
        "Период: {} дн. (на {} UTC).",
        settings.days,
        now.format("%Y-%m-%d")
    ));
    lines.push(String::new());
    if cards.is_empty() {
        lines.push("За этот период подходящих обновлений нет.".to_string());
    }
    for card in cards {
        let kind = &card.finding.kind;
        let name = sanitize(&card.finding.name);
        lines.push(format!("## [{kind}] {name}"));
        let date_line = match card.finding.date {
            Some(date) => format!("Дата: {} ({}).", date.format("%Y-%m-%d"), date_label(&card.finding.date_kind)),
            None => "Дата: неизвестна.".to_string(),
        };
        lines.push(date_line);
        lines.push(format!("Почему: {}", sanitize(card.reason.trim_end())));
        for source in &card.finding.sources {
            lines.push(format!("Источник: {}", sanitize(source)));
        }
        lines.push(String::new());
    }
    lines.join("\n").trim_end().to_string() + "\n"
}

pub fn format_next_run(next: Option<DateTime<Utc>>) -> String {
    next.map(|dt| dt.to_rfc3339()).unwrap_or_else(|| "расписание не задано".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Finding, TaskSpec};
    use crate::rank::{rank, RankOptions};

    fn settings() -> Settings {
        Settings {
            role: "Разработчик".into(),
            tasks: vec![TaskSpec { name: "Тесты".into(), keywords: "фикстуры".into(), priority: 10 }],
            cron: "0 9 * * mon".into(),
            timezone: "Europe/Moscow".into(),
            days: 7,
            limit: 10,
            include_unknown: true,
            prompt: String::new(),
        }
    }

    fn card(name: &str, url: &str, dated: bool) -> Card {
        let finding = Finding {
            kind: "Skill".into(),
            name: name.into(),
            description: "фикстуры для тестов".into(),
            url: url.into(),
            registry_id: None,
            date: dated.then(|| Utc::now()),
            date_kind: if dated { "publication".into() } else { "unknown".into() },
            sources: vec![url.into()],
        };
        rank(vec![finding], &RankOptions {
            tasks: &settings().tasks,
            days: 7,
            limit: 10,
            include_unknown: true,
            now: Utc::now(),
        })
        .remove(0)
    }

    #[test]
    fn empty_state_message() {
        let text = render(&[], &settings(), Utc::now());
        assert!(text.contains("За этот период подходящих обновлений нет."));
    }

    #[test]
    fn card_contains_reason_date_and_source() {
        let cards = vec![card("pdf-tools", "https://example.com/pdf", true)];
        let text = render(&cards, &settings(), Utc::now());
        assert!(text.contains("[Skill] pdf-tools"));
        assert!(text.contains("Дата:"));
        assert!(text.contains("Задача «Тесты»"));
        assert!(text.contains("Источник: https://example.com/pdf"));
    }

    #[test]
    fn unknown_date_is_explicit() {
        let cards = vec![card("undated", "https://example.com/u", false)];
        let text = render(&cards, &settings(), Utc::now());
        assert!(text.contains("Дата: неизвестна."));
    }

    #[test]
    fn control_characters_are_sanitized() {
        assert_eq!(sanitize("a\nb\rc\u{7}d  e"), "a b c d e");
        let mut evil = card("bad\u{2028}name", "https://example.com/x", true);
        evil.reason = "line1\nline2".into();
        let text = render(&[evil], &settings(), Utc::now());
        assert!(!text.contains('\u{2028}'));
        assert!(!text.contains("line1\nline2"), "reason newlines collapse into one line");
        assert!(text.contains("Почему: line1 line2"));
    }
}
