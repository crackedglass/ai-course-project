//! Generates docs/examples: the shared finding set and two digests for
//! different profiles over the same findings. Deterministic — `now` is
//! pinned, so committed examples always match the ranking code.
use digest_backend::models::{Finding, TaskSpec};
use digest_backend::rank::{rank, RankOptions};
use digest_backend::render::render;
use chrono::{DateTime, TimeZone, Utc};

const NOW: &str = "2026-12-15T09:00:00Z";

fn fixture_findings() -> Vec<Finding> {
    let date = |ts: &str| DateTime::parse_from_rfc3339(ts).unwrap().with_timezone(&Utc);
    vec![
        Finding {
            kind: "Skill".into(),
            name: "test-fixtures".into(),
            description: "Помогает подготовить исходные данные для интеграционных тестов: генерирует и обновляет фикстуры".into(),
            url: "https://github.com/anthropics/skills/tree/main/skills/test-fixtures".into(),
            registry_id: None,
            date: Some(date("2026-12-12T10:00:00Z")),
            date_kind: "publication".into(),
            sources: vec!["https://github.com/anthropics/skills/tree/main/skills/test-fixtures".into()],
        },
        Finding {
            kind: "MCP".into(),
            name: "io.github.demo/logs-server".into(),
            description: "Позволяет искать записи логов по идентификатору запроса и собирать трейсовые цепочки".into(),
            url: "https://registry.modelcontextprotocol.io/v0.1/servers/io.github.demo%2Flogs-server/versions/1.2.0".into(),
            registry_id: Some("io.github.demo/logs-server".into()),
            date: Some(date("2026-12-11T08:30:00Z")),
            date_kind: "registry publication".into(),
            sources: vec!["https://registry.modelcontextprotocol.io/v0.1/servers/io.github.demo%2Flogs-server/versions/1.2.0".into()],
        },
        Finding {
            kind: "Skill".into(),
            name: "release-notes".into(),
            description: "Группирует изменения для публикации списка обновлений и черновиков релизов".into(),
            url: "https://github.com/anthropics/skills/tree/main/skills/release-notes".into(),
            registry_id: None,
            date: Some(date("2026-12-10T12:00:00Z")),
            date_kind: "publication".into(),
            sources: vec!["https://github.com/anthropics/skills/tree/main/skills/release-notes".into()],
        },
        Finding {
            kind: "MCP".into(),
            name: "io.github.demo/ci-analyst".into(),
            description: "Разбирает падения pipeline в CI и предлагает точечные исправления тестов".into(),
            url: "https://registry.modelcontextprotocol.io/v0.1/servers/io.github.demo%2Fci-analyst/versions/0.4.1".into(),
            registry_id: Some("io.github.demo/ci-analyst".into()),
            date: Some(date("2026-12-12T16:45:00Z")),
            date_kind: "registry publication".into(),
            sources: vec!["https://registry.modelcontextprotocol.io/v0.1/servers/io.github.demo%2Fci-analyst/versions/0.4.1".into()],
        },
    ]
}

fn profile_integration_tests() -> Vec<TaskSpec> {
    vec![
        TaskSpec {
            name: "Подготовка тестовых данных".into(),
            keywords: "фикстуры, тестовых данных, интеграционных тестов".into(),
            priority: 10,
        },
        TaskSpec {
            name: "Разбор сбоев CI".into(),
            keywords: "ci, pipeline, сбоев".into(),
            priority: 3,
        },
    ]
}

fn profile_incident_duty() -> Vec<TaskSpec> {
    vec![
        TaskSpec {
            name: "Диагностика инцидентов".into(),
            keywords: "логов, логи, инцидент".into(),
            priority: 10,
        },
        TaskSpec {
            name: "Разбор сбоев CI".into(),
            keywords: "ci, pipeline, сбоев".into(),
            priority: 8,
        },
    ]
}

fn run_profile(tasks: Vec<TaskSpec>) -> String {
    let now = DateTime::parse_from_rfc3339(NOW).unwrap().with_timezone(&Utc);
    let cards = rank(fixture_findings(), &RankOptions {
        tasks: &tasks,
        days: 7,
        limit: 10,
        include_unknown: true,
        now,
    });
    render(&cards, &digest_backend::models::Settings {
        role: String::new(),
        tasks,
        cron: "0 9 * * mon".into(),
        timezone: "Europe/Moscow".into(),
        days: 7,
        limit: 10,
        include_unknown: true,
        prompt: String::new(),
    }, now)
}

fn main() {
    let out_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("docs/examples");
    std::fs::create_dir_all(&out_dir).expect("docs/examples создаётся");

    let findings = fixture_findings();
    std::fs::write(out_dir.join("findings.json"), serde_json::to_string_pretty(&findings).unwrap())
        .expect("findings.json записан");

    let integration = run_profile(profile_integration_tests());
    std::fs::write(out_dir.join("profile-integration-tests.md"), integration).expect("profile-integration-tests.md записан");

    let incident = run_profile(profile_incident_duty());
    std::fs::write(out_dir.join("profile-incident-duty.md"), incident).expect("profile-incident-duty.md записан");

    println!("Примеры записаны в {}", out_dir.display());
}
