use std::sync::Arc;

use tokio::{net::TcpListener, signal};
use tracing_subscriber::{EnvFilter, fmt};

use user_api_rust::{
    config::Config,
    database,
    repository::user_repository::PgUserRepository,
    router,
    service::{auth_service::AuthServiceImpl, user_service::UserServiceImpl},
};

#[tokio::main]
async fn main() {
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    fmt().json().with_env_filter(env_filter).init();

    let cfg = match Config::load() {
        Ok(cfg) => cfg,
        Err(err) => {
            tracing::error!(error = %err, "gagal load config");
            std::process::exit(1);
        }
    };

    let db_pool = match database::new_postgres_pool(&cfg.db_test_url).await {
        Ok(pool) => pool,
        Err(err) => {
            tracing::error!(error = ?err, "gagal koneksi database");
            std::process::exit(1);
        }
    };

    if let Err(err) = database::run_migrations(&db_pool).await {
        tracing::error!(error = ?err, "gagal menjalankan migrasi");
        db_pool.close().await;
        std::process::exit(1);
    }

    // Manual Dependency Injection (wiring)
    let user_repo = Arc::new(PgUserRepository::new(db_pool.clone()));
    let user_service = Arc::new(UserServiceImpl::new(user_repo.clone()));
    let auth_service = Arc::new(AuthServiceImpl::new(user_repo, cfg.jwt_secret.clone()));

    let app = router::new(user_service, auth_service, cfg.jwt_secret);

    let addr = format!("0.0.0.0:{}", cfg.port);
    let listener = match TcpListener::bind(&addr).await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!(error = %err, addr = %addr, "gagal bind port");
            db_pool.close().await;
            std::process::exit(1);
        }
    };

    tracing::info!(
        app = %cfg.name,
        env = %cfg.env,
        port = %cfg.port,
        "server berjalan"
    );

    if let Err(err) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        tracing::error!(error = %err, "server error");
        db_pool.close().await;
        std::process::exit(1);
    }

    tracing::info!("mematikan server...");
    db_pool.close().await;
    tracing::info!("server berhenti");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = signal::ctrl_c().await {
            tracing::error!(error = %err, "gagal memasang handler SIGINT");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match signal::unix::signal(signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "gagal memasang handler SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
