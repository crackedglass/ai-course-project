use crate::collect::collect;
use crate::models::{Card, RunRecord, Settings};
use crate::rank::{rank, RankOptions};
use crate::render::render;
use chrono::{DateTime, Utc};
use sqlx::types::Json;
use sqlx::Row;
use sqlx::PgPool;
use tokio::sync::Mutex;

pub const SETTINGS_ID: i16 = 1;
pub const KEEP_RUNS: i64 = 100;

#[derive(Debug)]
pub enum RunError {
    Busy,
    NoSettings,
}

pub struct Pipeline {
    pub pool: PgPool,
    pub client: reqwest::Client,
    busy: Mutex<()>,
}

impl Pipeline {
    pub fn new(pool: PgPool, client: reqwest::Client) -> Self {
        Pipeline { pool, client, busy: Mutex::new(()) }
    }

    pub async fn load_settings(&self) -> Result<Option<Settings>, sqlx::Error> {
        let row = sqlx::query("SELECT data FROM settings WHERE id = $1")
            .bind(SETTINGS_ID)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|row| row.try_get::<Json<Settings>, _>("data").expect("jsonb settings").0))
    }

    pub async fn save_settings(&self, settings: &Settings) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO settings (id, data, updated_at) VALUES ($1, $2, now())
             ON CONFLICT (id) DO UPDATE SET data = EXCLUDED.data, updated_at = now()",
        )
        .bind(SETTINGS_ID)
        .bind(Json(settings))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Manual trigger: concurrent runs are rejected so the caller can
    /// answer 409 immediately.
    pub async fn run_manual(&self) -> Result<RunRecord, RunError> {
        let guard = self.busy.try_lock().map_err(|_| RunError::Busy)?;
        let result = self.execute("manual").await;
        drop(guard);
        result
    }

    /// Cron trigger: a tick while a run is in progress is skipped with
    /// a log line instead of erroring the schedule.
    pub async fn run_cron(&self) -> Option<RunRecord> {
        let Ok(guard) = self.busy.try_lock() else {
            tracing::info!("cron: пропуск, предыдущий сбор ещё работает");
            return None;
        };
        let record = self.execute("cron").await;
        drop(guard);
        match record {
            Ok(record) => Some(record),
            Err(RunError::NoSettings) => None,
            Err(RunError::Busy) => None,
        }
    }

    async fn execute(&self, trigger: &str) -> Result<RunRecord, RunError> {
        let settings = match self.load_settings().await {
            Ok(Some(settings)) => settings,
            Ok(None) => return Err(RunError::NoSettings),
            Err(e) => {
                tracing::error!("не удалось прочитать настройки: {e}");
                return Err(RunError::NoSettings);
            }
        };
        let mut record = RunRecord {
            id: None,
            trigger: trigger.to_string(),
            started_at: Utc::now(),
            finished_at: None,
            status: "ok".to_string(),
            collected: 0,
            cards: Vec::new(),
            text: String::new(),
            warnings: Vec::new(),
        };

        let (findings, warnings) = collect(&self.client, settings.days).await;
        record.warnings = warnings;
        record.collected = findings.len() as i32;
        let no_findings_at_all = findings.is_empty() && !record.warnings.is_empty();

        let cards = rank(findings, &RankOptions {
            tasks: &settings.tasks,
            days: settings.days,
            limit: settings.limit,
            include_unknown: settings.include_unknown,
            now: Utc::now(),
        });
        record.cards = cards.iter().map(|card| Card { finding: card.finding.clone(), score: card.score, reason: card.reason.clone() }).collect();
        record.text = if no_findings_at_all {
            format!("Не удалось получить находки. Отсутствие обновлений не подтверждено.\n{}", record.warnings.join("\n"))
        } else {
            let mut text = render(&cards, &settings, Utc::now());
            if !record.warnings.is_empty() {
                text.push_str(&format!(
                    "\n\nПредупреждения сбора (результат может быть неполным):\n{}",
                    record.warnings.join("\n")
                ));
            }
            text
        };
        record.status = if no_findings_at_all {
            "error".to_string()
        } else if !record.warnings.is_empty() {
            "partial".to_string()
        } else {
            "ok".to_string()
        };

        println!(
            "\n[{}] trigger={} destination=console\n{}",
            record.started_at.to_rfc3339(),
            record.trigger,
            record.text
        );

        record.finished_at = Some(Utc::now());
        if let Err(e) = self.record_run(&record).await {
            tracing::error!("не удалось сохранить запуск: {e}");
        }
        Ok(record)
    }

    async fn record_run(&self, record: &RunRecord) -> Result<i64, sqlx::Error> {
        let id = sqlx::query_scalar(
            "INSERT INTO runs (trigger_type, started_at, finished_at, status, collected, cards, text, warnings)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        )
        .bind(&record.trigger)
        .bind(record.started_at)
        .bind(record.finished_at)
        .bind(&record.status)
        .bind(record.collected)
        .bind(Json(&record.cards))
        .bind(&record.text)
        .bind(Json(&record.warnings))
        .fetch_one(&self.pool)
        .await?;
        sqlx::query("DELETE FROM runs WHERE id NOT IN (SELECT id FROM runs ORDER BY id DESC LIMIT $1)")
            .bind(KEEP_RUNS)
            .execute(&self.pool)
            .await?;
        Ok(id)
    }

    pub async fn recent_runs(&self, limit: i64) -> Result<Vec<RunRecord>, sqlx::Error> {
        let rows = sqlx::query_as::<
            _,
            (i64, String, DateTime<Utc>, Option<DateTime<Utc>>, String, i32, Json<Vec<Card>>, String, Json<Vec<String>>),
        >(
            "SELECT id, trigger_type, started_at, finished_at, status, collected, cards, text, warnings
             FROM runs ORDER BY id DESC LIMIT $1",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, trigger, started_at, finished_at, status, collected, cards, text, warnings)| RunRecord {
                id: Some(id),
                trigger,
                started_at,
                finished_at,
                status,
                collected,
                cards: cards.0,
                text,
                warnings: warnings.0,
            })
            .collect())
    }
}
