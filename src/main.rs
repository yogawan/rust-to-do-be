use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::signal;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

use rust_to_do_be::config::Config;
use rust_to_do_be::db::{AppState, init_db_pool};
use rust_to_do_be::repositories::PgTodoRepository;
use rust_to_do_be::routes::create_router;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "rust_to_do_be=debug,tower_http=debug,info".into()),
        )
        .with(fmt::layer())
        .init();

    let config = Config::from_env().unwrap_or_else(|err| {
        tracing::error!(error = %err, "Failed to load configuration");
        std::process::exit(1);
    });

    let addr = config.socket_addr().unwrap_or_else(|err| {
        tracing::error!(error = %err, "Invalid bind address");
        std::process::exit(1);
    });

    let pool = init_db_pool(&config.database_url)
        .await
        .unwrap_or_else(|err| {
            tracing::error!(error = %err, "Failed to initialize database pool");
            std::process::exit(1);
        });

    let repo = Arc::new(PgTodoRepository::new(pool));
    let state = AppState::new(repo);
    let app = create_router(state);

    let listener = TcpListener::bind(addr).await.unwrap_or_else(|err| {
        tracing::error!(error = %err, %addr, "Failed to bind TCP listener");
        std::process::exit(1);
    });

    tracing::info!("Server listening on http://{addr}");
    tracing::info!("Scalar API docs available at http://{addr}/docs");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap_or_else(|err| {
            tracing::error!(error = %err, "Server exited with error");
            std::process::exit(1);
        });
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("Shutdown signal received, shutting down gracefully");
}
