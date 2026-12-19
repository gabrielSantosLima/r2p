//! Shared host foundation types: configuration, paths, errors, pairing,
//! trust storage, session state and logging.

pub mod config;
pub mod error;
pub mod gamepad;
pub mod logging;
pub mod pairing;
pub mod paths;
pub mod session;
pub mod trust;

pub use config::{ConfigStore, DEFAULT_LISTEN_PORT, HostConfig};
pub use error::CoreError;

pub const HOST_VERSION: &str = env!("CARGO_PKG_VERSION");
