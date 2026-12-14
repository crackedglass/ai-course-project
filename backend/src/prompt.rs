use crate::models::TaskSpec;

const THEMES: &[(&str, &[&str])] = &[
    (
        "Подготовка тестовых данных",
        &["фикстур", "тестовых данных", "тестовые данные", "fixture", "test data", "seed", "mock", "интеграционных тестов"],
    ),
    (
        "Диагностика инцидентов",
        &["инцидент", "лог", "лога", "логов", "диагностик", "incident", "logs", "logging", "observability"],
    ),
    (
        "Разбор сбоев CI",
        &["ci", "сбо", "падени", "pipeline", "конвейер"],
    ),
    (
        "Заметки о релизе",
        &["релиз", "release", "changelog"],
    ),
];

/// Turns a free-form prompt into tasks with descending priorities in
/// order of first mention: 10, 8, 6, 4. Unrecognized text is rejected
/// with a hint listing the known themes.
pub fn parse_prompt(prompt: &str) -> Result<Vec<TaskSpec>, String> {
    let trimmed = prompt.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 2000 {
        return Err("Введите промпт длиной от 1 до 2000 символов".to_string());
    }
    let text = trimmed.to_lowercase();
    let mut matched: Vec<(usize, &str, &[&str])> = Vec::new();
    for (name, terms) in THEMES {
        let mut position = usize::MAX;
        for term in *terms {
            if let Some(pos) = find_position(&text, term) {
                position = position.min(pos);
            }
        }
        if position != usize::MAX {
            matched.push((position, name, terms));
        }
    }
    if matched.is_empty() {
        return Err("Не распознаны темы: тестовые данные, логи/инциденты, CI или релизы. Укажите задачи в полях формы.".to_string());
    }
    matched.sort_by_key(|(position, _, _)| *position);
    Ok(matched
        .into_iter()
        .enumerate()
        .map(|(index, (_, name, terms))| TaskSpec {
            name: name.to_string(),
            keywords: terms.join(", "),
            priority: (10 - 2 * index as i32).max(2),
        })
        .collect())
}

fn find_position(text: &str, term: &str) -> Option<usize> {
    let mut offset = 0;
    while let Some(pos) = text[offset..].find(term) {
        let start = offset + pos;
        let end = start + term.len();
        let short = term.chars().count() <= 3;
        let boundary_ok = !short
            || text[..start].chars().next_back().map(|c| !c.is_alphanumeric()).unwrap_or(true)
                && text[end..].chars().next().map(|c| !c.is_alphanumeric()).unwrap_or(true);
        if boundary_ok {
            return Some(start);
        }
        offset = end;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rank::contains_term;

    #[test]
    fn homework_example_prompt_yields_two_tasks() {
        let prompt = "Сейчас добавляю интеграционные тесты. В первую очередь ищи инструменты для подготовки тестовых данных. Ниже в подборке можно показать что-нибудь полезное для разбора сбоев в CI.";
        let tasks = parse_prompt(prompt).unwrap();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].name, "Подготовка тестовых данных");
        assert_eq!(tasks[0].priority, 10);
        assert_eq!(tasks[1].name, "Разбор сбоев CI");
        assert_eq!(tasks[1].priority, 8);
    }

    #[test]
    fn incident_duty_profile() {
        let tasks = parse_prompt("Начинаю дежурство по сервису, разбираю логи и инциденты").unwrap();
        assert_eq!(tasks[0].name, "Диагностика инцидентов");
    }

    #[test]
    fn unrecognized_prompt_is_rejected() {
        assert!(parse_prompt("куплю пирожки").is_err());
        assert!(parse_prompt("").is_err());
    }

    #[test]
    fn order_follows_first_mention() {
        let tasks = parse_prompt("сначала релизы, потом тестовые данные").unwrap();
        assert_eq!(tasks[0].name, "Заметки о релизе");
        assert_eq!(tasks[0].priority, 10);
        assert_eq!(tasks[1].priority, 8);
    }

    #[test]
    fn ci_term_needs_word_boundary() {
        assert!(contains_term("scissors circle", "ci") == false);
        assert!(contains_term("breaks ci pipelines", "ci"));
    }
}
