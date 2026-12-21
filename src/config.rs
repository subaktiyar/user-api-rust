use anyhow::{Result, bail};
use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub name: String,
    pub port: String,
    pub env: String,
    pub db_test_url: String,
    pub jwt_secret: String,
}

impl Config {
    pub fn load() -> Result<Self> {
        // Abaikan error jika file .env tidak ada (misalnya saat di production/Docker)
        let _ = dotenvy::dotenv();

        let port = get_env_or_default("APP_PORT", "8080");
        let name = get_env_or_default("APP_NAME", "service");
        let app_env = get_env_or_default("APP_ENV", "development");

        let db_test_url = get_env_non_empty("DB_TEST_URL")
            .ok_or_else(|| anyhow::anyhow!("DB_TEST_URL wajib diisi"))?;

        let jwt_secret = get_env_non_empty("JWT_SECRET")
            .ok_or_else(|| anyhow::anyhow!("JWT_SECRET wajib diisi"))?;

        if db_test_url.is_empty() {
            bail!("DB_TEST_URL wajib diisi");
        }

        Ok(Self {
            name,
            port,
            env: app_env,
            db_test_url,
            jwt_secret,
        })
    }
}

fn get_env_non_empty(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.is_empty())
}

fn get_env_or_default(key: &str, default: &str) -> String {
    get_env_non_empty(key).unwrap_or_else(|| default.to_string())
}
