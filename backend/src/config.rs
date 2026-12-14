#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> Result<Config, String> {
        let database_url = std::env::var("DATABASE_URL").map_err(|_| {
            "Не задана переменная окружения DATABASE_URL. Скопируйте .env.example в .env и укажите строку подключения к PostgreSQL.".to_string()
        })?;
        let port = std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(8080);
        Ok(Config { database_url, port })
    }
}
