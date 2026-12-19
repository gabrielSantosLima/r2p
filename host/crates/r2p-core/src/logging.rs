use std::fs;
use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::error::CoreError;

/// Initialises structured logging to stderr and, when a directory is provided,
/// to a non-blocking `host.log` file.
///
/// Keep the returned guard alive for as long as logging should be flushed.
pub fn init(log_dir: Option<&Path>) -> Result<Option<WorkerGuard>, CoreError> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            "r2p_host=info,r2p_core=info,r2p_protocol=info,r2p_media_windows=info,r2p_input_windows=info,r2p_gamepad_windows=info",
        )
    });
    let stderr_layer = tracing_subscriber::fmt::layer()
        .with_target(true)
        .with_writer(std::io::stderr);

    let (file_layer, guard) = match log_dir {
        Some(dir) => {
            fs::create_dir_all(dir).map_err(|source| CoreError::LogDirectory {
                path: dir.to_path_buf(),
                source,
            })?;
            let appender = tracing_appender::rolling::never(dir, "host.log");
            let (non_blocking, guard) = tracing_appender::non_blocking(appender);
            let layer = tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_target(true)
                .with_writer(non_blocking);
            (Some(layer), Some(guard))
        }
        None => (None, None),
    };

    tracing_subscriber::registry()
        .with(filter)
        .with(stderr_layer)
        .with(file_layer)
        .try_init()
        .map_err(|err| CoreError::Logging(err.to_string()))?;

    Ok(guard)
}
