//! Shared process-level helpers for the API binaries.

use std::{
    env,
    error::Error,
    path::{Path, PathBuf},
};

const API_ROOT: &str = env!("CARGO_MANIFEST_DIR");
use tracing_subscriber::EnvFilter;

/// Loads the workspace-local environment file before logging and config setup.
pub fn load_environment() {
    let env_path = Path::new(API_ROOT).join(".env");
    let _ = dotenvy::from_path(env_path);
}

/// Initializes daily file logging and returns the guard that keeps its writer alive.
pub async fn initialize_logging(
    file_name: &str,
) -> Result<tracing_appender::non_blocking::WorkerGuard, Box<dyn Error>> {
    let configured = env::var_os("LOG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("logs/api"));
    let log_directory = if configured.is_absolute() {
        configured
    } else {
        Path::new(API_ROOT).join("../..").join(configured)
    };
    tokio::fs::create_dir_all(&log_directory).await?;

    let file_writer =
        crate::logging::DailyDirectoryWriter::new(&log_directory, file_name)?;
    let (writer, guard) = tracing_appender::non_blocking(file_writer);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    Ok(guard)
}

/// Waits for the platform's graceful-shutdown signals for either API version.
pub async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};

        let mut terminate = match signal(SignalKind::terminate()) {
            Ok(signal) => signal,
            Err(error) => {
                tracing::error!(error = %error, "failed to listen for SIGTERM");
                return;
            }
        };

        tokio::select! {
            result = tokio::signal::ctrl_c() => match result {
                Ok(()) => tracing::info!(signal = "SIGINT", "shutdown signal received"),
                Err(error) => tracing::error!(error = %error, "failed to listen for SIGINT"),
            },
            _ = terminate.recv() => tracing::info!(signal = "SIGTERM", "shutdown signal received"),
        }
    }

    #[cfg(not(unix))]
    match tokio::signal::ctrl_c().await {
        Ok(()) => tracing::info!("shutdown signal received"),
        Err(error) => {
            tracing::error!(error = %error, "failed to listen for shutdown signal")
        }
    }
}
