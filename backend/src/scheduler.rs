use crate::pipeline::Pipeline;
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use croner::Cron;
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::time::Duration;

const TICK_SECONDS: u64 = 5;

pub struct SchedulerControl {
    generation: AtomicU64,
    next_run: Mutex<Option<DateTime<Utc>>>,
}

impl SchedulerControl {
    pub fn new() -> Self {
        SchedulerControl { generation: AtomicU64::new(0), next_run: Mutex::new(None) }
    }

    pub fn bump(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    pub fn set_next(&self, next: Option<DateTime<Utc>>) {
        *self.next_run.lock().expect("next_run lock") = next;
    }

    pub fn next(&self) -> Option<DateTime<Utc>> {
        *self.next_run.lock().expect("next_run lock")
    }
}

impl Default for SchedulerControl {
    fn default() -> Self {
        Self::new()
    }
}

pub fn compute_next(settings: &crate::models::Settings, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let tz = Tz::from_str(&settings.timezone).ok()?;
    let cron = Cron::from_str(settings.cron.trim()).ok()?;
    let next = cron.find_next_occurrence(&now.with_timezone(&tz), false).ok()?;
    Some(next.with_timezone(&Utc))
}

/// Re-reads cron + timezone from the database on start, after each
/// settings save (generation bump) and after every fired run. Fires at
/// most once per computed target; ticks during an active run are
/// skipped inside the pipeline.
pub fn spawn(pipeline: Arc<Pipeline>, control: Arc<SchedulerControl>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut generation_seen = u64::MAX;
        loop {
            let generation = control.generation.load(Ordering::SeqCst);
            if generation != generation_seen {
                generation_seen = generation;
                let settings = pipeline.load_settings().await.ok().flatten();
                let next = settings.as_ref().and_then(|settings| compute_next(settings, Utc::now()));
                control.set_next(next);
                match next {
                    Some(next) => tracing::info!("планировщик: следующий запуск {next}"),
                    None => tracing::info!("планировщик: настройки не заданы, ожидание онбординга"),
                }
            }
            if let Some(target) = control.next() {
                if Utc::now() >= target {
                    control.set_next(None);
                    if let Some(record) = pipeline.run_cron().await {
                        tracing::info!(
                            "cron-запуск завершён: статус {}, собрано {}, карточек в выдаче {}",
                            record.status,
                            record.collected,
                            record.cards.len()
                        );
                    }
                    generation_seen = u64::MAX;
                }
            }
            tokio::time::sleep(Duration::from_secs(TICK_SECONDS)).await;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Settings, TaskSpec};

    fn settings(cron: &str, timezone: &str) -> Settings {
        Settings {
            role: "r".into(),
            tasks: vec![TaskSpec { name: "t".into(), keywords: "k".into(), priority: 5 }],
            cron: cron.into(),
            timezone: timezone.into(),
            days: 7,
            limit: 10,
            include_unknown: true,
            prompt: String::new(),
        }
    }

    /// Task 5.1 contract: Monday 09:00 Europe/Moscow is 06:00 UTC.
    #[test]
    fn monday_morning_moscow_is_monday_six_utc() {
        let now = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, 11, 12, 0, 0).unwrap(); // Friday
        let next = compute_next(&settings("0 9 * * mon", "Europe/Moscow"), now).unwrap();
        let expected = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, 14, 6, 0, 0).unwrap(); // Monday
        assert_eq!(next, expected);
    }

    #[test]
    fn minute_cron_fires_within_the_next_minute() {
        let now = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, 11, 12, 0, 30).unwrap();
        let next = compute_next(&settings("* * * * *", "UTC"), now).unwrap();
        assert_eq!(next, now + chrono::Duration::seconds(30));
    }

    #[test]
    fn invalid_cron_or_zone_is_none() {
        let now = Utc::now();
        assert!(compute_next(&settings("99 99 * * *", "UTC"), now).is_none());
        assert!(compute_next(&settings("0 9 * * mon", "Nowhere/Nothing"), now).is_none());
    }
}
