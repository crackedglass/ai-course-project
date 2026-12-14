use crate::models::{Card, Finding, TaskSpec};
use chrono::{DateTime, Duration, Utc};

pub struct RankOptions<'a> {
    pub tasks: &'a [TaskSpec],
    pub days: i64,
    pub limit: i64,
    pub include_unknown: bool,
    pub now: DateTime<Utc>,
}

/// Deterministic ranking: the highest priority among matched tasks
/// dominates; the capped sum of per-task hits breaks ties downward.
/// Score expresses keyword relevance, not quality or safety.
pub fn rank(findings: Vec<Finding>, options: &RankOptions) -> Vec<Card> {
    let cutoff = options.now - Duration::days(options.days);
    let tasks: Vec<(String, i32, Vec<String>)> = options
        .tasks
        .iter()
        .map(|task| {
            let keywords: Vec<String> = task
                .keywords
                .split(',')
                .map(|word| word.trim().to_lowercase())
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .collect();
            (task.name.clone(), task.priority, keywords)
        })
        .collect();

    let mut cards = Vec::new();
    for finding in findings {
        match finding.date {
            Some(date) => {
                if date < cutoff || date > options.now {
                    continue;
                }
            }
            None => {
                if !options.include_unknown {
                    continue;
                }
            }
        }
        let text = format!("{} {}", finding.name, finding.description).to_lowercase();
        let mut matches: Vec<(String, i32, Vec<String>)> = Vec::new();
        for (name, priority, keywords) in &tasks {
            let hits: Vec<String> = keywords
                .iter()
                .filter(|word| contains_term(&text, word))
                .cloned()
                .collect();
            if !hits.is_empty() {
                matches.push((name.clone(), *priority, hits));
            }
        }
        matches.sort_by(|a, b| b.1.cmp(&a.1));
        let top_priority = matches.iter().map(|(_, priority, _)| *priority).max().unwrap_or(0);
        let hits_sum: i64 = matches.iter().map(|(_, priority, hits)| *priority as i64 * hits.len() as i64).sum();
        let score = top_priority as i64 * 100 + hits_sum.min(99);

        let mut reason_parts: Vec<String> = matches
            .iter()
            .map(|(name, priority, hits)| {
                format!("Задача «{name}» (приоритет {priority}): совпали слова {}.", hits.join(", "))
            })
            .collect();
        if reason_parts.is_empty() {
            reason_parts.push("Совпадений с ключевыми словами задач нет.".to_string());
        }
        if finding.date.is_none() {
            reason_parts.push("Дата неизвестна; свежесть не подтверждена.".to_string());
        }
        cards.push(Card { finding, score, reason: reason_parts.join(" ") });
    }

    cards.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(b.finding.date.cmp(&a.finding.date))
            .then(a.finding.name.to_lowercase().cmp(&b.finding.name.to_lowercase()))
            .then(a.finding.url.cmp(&b.finding.url))
    });
    cards.truncate(options.limit.max(0) as usize);
    cards
}

pub fn contains_term(haystack: &str, term: &str) -> bool {
    if term.is_empty() {
        return false;
    }
    let short = term.chars().count() <= 3;
    let mut offset = 0usize;
    while let Some(pos) = haystack[offset..].find(term) {
        let start = offset + pos;
        let end = start + term.len();
        let boundary_ok = |before: Option<char>, after: Option<char>| {
            !short
                || before.map(|c| !c.is_alphanumeric()).unwrap_or(true)
                    && after.map(|c| !c.is_alphanumeric()).unwrap_or(true)
        };
        if boundary_ok(haystack[..start].chars().next_back(), haystack[end..].chars().next()) {
            return true;
        }
        offset = end;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn finding(kind: &str, name: &str, description: &str, url: &str, age_days: Option<i64>) -> Finding {
        Finding {
            kind: kind.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            url: url.to_string(),
            registry_id: None,
            date: age_days.map(|days| Utc::now() - Duration::days(days)),
            date_kind: if age_days.is_some() { "publication".into() } else { "unknown".into() },
            sources: vec![url.to_string()],
        }
    }

    fn task(name: &str, keywords: &str, priority: i32) -> TaskSpec {
        TaskSpec { name: name.into(), keywords: keywords.into(), priority }
    }

    fn options(tasks: &[TaskSpec]) -> RankOptions<'_> {
        RankOptions { tasks, days: 7, limit: 10, include_unknown: true, now: Utc::now() }
    }

    /// Homework's canonical pair: "integration tests" vs "incident duty".
    #[test]
    fn two_profiles_order_differently_over_same_findings() {
        let findings = vec![
            finding("Skill", "test-fixtures", "Помогает подготовить исходные данные для интеграционных тестов", "https://skills.example/fixtures", None),
            finding("MCP", "logs-server", "Позволяет искать записи логов по идентификатору запроса", "https://mcp.example/logs", None),
            finding("Skill", "release-notes", "Группирует изменения для публикации списка обновлений", "https://skills.example/release", None),
        ];
        let profile_a = rank(findings.clone(), &options(&[task("Подготовка тестовых данных", "фикстуры, тестовых данных, интеграционных тестов", 10)]));
        let profile_b = rank(findings, &options(&[task("Диагностика инцидентов", "логи, логов, инцидент", 10)]));
        assert!(profile_a[0].finding.name.contains("fixtures"), "{:?}", profile_a.iter().map(|c| &c.finding.name).collect::<Vec<_>>());
        assert!(profile_b[0].finding.name.contains("logs"));
        // Unmatched findings stay eligible with score 0 below the matched ones.
        assert!(profile_a.iter().filter(|c| c.finding.name.contains("logs")).all(|c| c.score == 0));
        assert!(profile_b.iter().filter(|c| c.finding.name.contains("fixtures")).all(|c| c.score == 0));
        assert!(profile_a[0].score > 100 && profile_b[0].score > 100);
    }

    #[test]
    fn high_priority_dominates_hit_count() {
        let findings = vec![
            finding("Skill", "many-hits", "фикстуры фикстуры фикстуры", "https://x/1", None),
            finding("Skill", "one-hit", "единственное совпадение: логов", "https://x/2", None),
        ];
        let tasks = vec![task("Диагностика", "логов", 9), task("Тесты", "фикстуры", 3)];
        let cards = rank(findings, &options(&tasks));
        assert_eq!(cards[0].finding.name, "one-hit");
        assert!(cards[0].score > cards[1].score);
    }

    #[test]
    fn period_window_and_future_dates_are_filtered() {
        let now = Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap();
        let findings = vec![
            finding("Skill", "fresh", "фикстуры", "https://x/fresh", Some(1)),
            finding("Skill", "stale", "фикстуры", "https://x/stale", Some(10)),
        ];
        let cards = rank(findings.clone(), &RankOptions { tasks: &[task("Тесты", "фикстуры", 5)], days: 7, limit: 10, include_unknown: true, now });
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].finding.name, "fresh");
        let mut future = findings;
        future[1].date = Some(now + Duration::days(2));
        future[1].name = "future".into();
        let cards = rank(future, &RankOptions { tasks: &[task("Тесты", "фикстуры", 5)], days: 7, limit: 10, include_unknown: true, now });
        assert!(!cards.iter().any(|c| c.finding.name == "future"));
    }

    #[test]
    fn unknown_dates_follow_the_flag() {
        let findings = vec![finding("Skill", "undated", "фикстуры", "https://x/u", None)];
        let tasks = vec![task("Тесты", "фикстуры", 5)];
        let included = rank(findings.clone(), &RankOptions { tasks: &tasks, days: 7, limit: 10, include_unknown: true, now: Utc::now() });
        assert_eq!(included.len(), 1);
        assert!(included[0].reason.contains("Дата неизвестна"));
        let excluded = rank(findings, &RankOptions { tasks: &tasks, days: 7, limit: 10, include_unknown: false, now: Utc::now() });
        assert!(excluded.is_empty());
    }

    #[test]
    fn short_terms_require_word_boundaries() {
        let tasks = vec![task("CI", "ci", 5)];
        let findings = vec![
            finding("Skill", "noise", "scissors cut circles", "https://x/n", None),
            finding("Skill", "good", "runs in ci pipelines", "https://x/g", None),
        ];
        let cards = rank(findings, &options(&tasks));
        assert_eq!(cards.len(), 2, "unmatched stay eligible with score 0");
        assert_eq!(cards[0].finding.name, "good");
        assert_eq!(cards[1].score, 0, "scissors/circles must not match ci");
    }

    #[test]
    fn limit_truncates() {
        let findings: Vec<Finding> = (0..15)
            .map(|i| finding("Skill", &format!("n{i}"), "фикстуры", &format!("https://x/{i}"), None))
            .collect();
        let cards = rank(findings, &RankOptions { tasks: &[task("Тесты", "фикстуры", 5)], days: 7, limit: 5, include_unknown: true, now: Utc::now() });
        assert_eq!(cards.len(), 5);
    }
}
