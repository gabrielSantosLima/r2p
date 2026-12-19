//! Shared host foundation types: configuration, paths, errors and logging.

pub mod config;
pub mod error;
pub mod logging;
pub mod paths;

pub use config::{ConfigStore, DEFAULT_LISTEN_PORT, HostConfig};
pub use error::CoreError;

pub const HOST_VERSION: &str = env!("CARGO_PKG_VERSION");
