use digest_backend::{api, config::Config, pipeline::Pipeline, scheduler, sources};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use std::time::Duration;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("Ошибка конфигурации: {message}");
            std::process::exit(1);
        }
    };

    let mut pool = None;
    for attempt in 1..=30 {
        match PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(Duration::from_secs(5))
            .connect(&config.database_url)
            .await
        {
            Ok(connected) => {
                pool = Some(connected);
                break;
            }
            Err(e) => {
                tracing::warn!("попытка {attempt}/30: БД недоступна ({e}), ждём 2 с");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    }
    let pool = pool.expect("не удалось подключиться к PostgreSQL после 30 попыток");

    if let Err(e) = sqlx::migrate!().run(&pool).await {
        eprintln!("Ошибка миграций: {e}");
        std::process::exit(1);
    }

    let pipeline = Arc::new(Pipeline::new(pool.clone(), sources::build_client()));
    let control = Arc::new(scheduler::SchedulerControl::new());
    scheduler::spawn(pipeline.clone(), control.clone());

    let app = api::router(api::AppState { pipeline, control });
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", config.port))
        .await
        .expect("порт 8080 должен быть свободен внутри контейнера");
    tracing::info!("бэкенд слушает 0.0.0.0:{}", config.port);
    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("Ошибка сервера: {e}");
        std::process::exit(1);
    }
}
