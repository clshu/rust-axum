use rust_axum::config::{self, Env};
use rust_axum::dev_db;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load env files first, so everything below (incl. RUST_LOG for tracing) sees them.
    config::load_env_files().expect("Load env files failed!");

    tracing_subscriber::fmt()
        .without_time() // For early local development
        .with_target(false)
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let cfg = config::build().expect("Read env var failed!");

    // Dev: create the database and tables if needed, with the seed data.
    if cfg.env == Env::Dev {
        dev_db::init_dev(&cfg).await?;
    }

    // The dev server. The integration tests in `tests/` start their own, on port 8081.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
    rust_axum::serve(cfg, listener, shutdown_signal()).await
}

/// Completes on Ctrl-C (SIGINT), or on SIGTERM (e.g. `kill`, `cargo watch` restarts).
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("install Ctrl-C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("->> SHUTDOWN signal received");
}
