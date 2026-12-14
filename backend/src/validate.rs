use crate::models::{Settings, TaskSpec};
use chrono_tz::Tz;
use croner::Cron;
use std::str::FromStr;

pub fn validate_settings(data: &Settings) -> Result<Settings, String> {
    let role = data.role.trim();
    if role.is_empty() || role.chars().count() > 120 {
        return Err("Укажите роль (до 120 символов)".to_string());
    }

    let cron = data.cron.trim();
    if cron.split_whitespace().count() != 5 {
        return Err("Cron-выражение должно состоять из 5 полей, например «0 9 * * mon»".to_string());
    }
    Cron::from_str(cron).map_err(|e| format!("Некорректное cron-выражение: {e}"))?;

    let timezone = data.timezone.trim();
    Tz::from_str(timezone)
        .map_err(|_| "Укажите корректную таймзону IANA, например Europe/Moscow".to_string())?;

    if !(1..=365).contains(&data.days) {
        return Err("days: ожидается число от 1 до 365".to_string());
    }
    if !(1..=30).contains(&data.limit) {
        return Err("limit: ожидается число от 1 до 30".to_string());
    }

    let mut tasks = Vec::new();
    if data.tasks.is_empty() || data.tasks.len() > 20 {
        return Err("Добавьте от 1 до 20 задач".to_string());
    }
    for task in &data.tasks {
        let name = task.name.trim();
        if name.is_empty() || name.chars().count() > 150 {
            return Err("Укажите название задачи (до 150 символов)".to_string());
        }
        let keywords = task.keywords.trim();
        if keywords.is_empty() || keywords.chars().count() > 500 {
            return Err("Укажите ключевые слова через запятую (до 500 символов)".to_string());
        }
        if keywords.split(',').all(|word| word.trim().is_empty()) {
            return Err("Ключевые слова не могут состоять только из запятых".to_string());
        }
        if !(1..=10).contains(&task.priority) {
            return Err("Приоритет должен быть от 1 до 10".to_string());
        }
        tasks.push(TaskSpec {
            name: name.to_string(),
            keywords: keywords.to_string(),
            priority: task.priority,
        });
    }

    Ok(Settings {
        role: role.to_string(),
        tasks,
        cron: cron.to_string(),
        timezone: timezone.to_string(),
        days: data.days,
        limit: data.limit,
        include_unknown: data.include_unknown,
        prompt: data.prompt.trim().chars().take(2000).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Settings {
        Settings {
            role: "Разработчик".to_string(),
            tasks: vec![TaskSpec {
                name: "Тестовые данные".to_string(),
                keywords: "фикстуры, test data".to_string(),
                priority: 10,
            }],
            cron: "0 9 * * mon".to_string(),
            timezone: "Europe/Moscow".to_string(),
            days: 7,
            limit: 10,
            include_unknown: true,
            prompt: String::new(),
        }
    }

    #[test]
    fn accepts_valid_settings_and_trims() {
        let mut s = base();
        s.role = "  Разработчик  ".to_string();
        let out = validate_settings(&s).unwrap();
        assert_eq!(out.role, "Разработчик");
        assert_eq!(out.cron, "0 9 * * mon");
    }

    #[test]
    fn rejects_bad_cron() {
        let mut s = base();
        s.cron = "99 99 * * *".to_string();
        assert!(validate_settings(&s).is_err());
        s.cron = "0 9 * mon".to_string();
        assert!(validate_settings(&s).is_err());
    }

    #[test]
    fn rejects_bad_timezone_and_bounds() {
        let mut s = base();
        s.timezone = "Mars/Olympus".to_string();
        assert!(validate_settings(&s).is_err());
        s = base();
        s.days = 0;
        assert!(validate_settings(&s).is_err());
        s = base();
        s.limit = 31;
        assert!(validate_settings(&s).is_err());
    }

    #[test]
    fn rejects_empty_role_and_comma_only_keywords() {
        let mut s = base();
        s.role = "   ".to_string();
        assert!(validate_settings(&s).is_err());
        s = base();
        s.tasks[0].keywords = " , ,".to_string();
        assert!(validate_settings(&s).is_err());
    }

    #[test]
    fn rejects_task_priority_bounds() {
        let mut s = base();
        s.tasks[0].priority = 11;
        assert!(validate_settings(&s).is_err());
    }
}
