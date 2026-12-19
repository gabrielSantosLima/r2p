use std::path::PathBuf;

use directories::BaseDirs;

/// Directory that stores the host configuration.
pub fn config_dir() -> PathBuf {
    BaseDirs::new()
        .map(|base| base.config_dir().join("r2p"))
        .unwrap_or_else(|| PathBuf::from("r2p-config"))
}

/// Default path of the host configuration file.
pub fn default_config_path() -> PathBuf {
    config_dir().join("host.json")
}

/// Directory that stores structured host logs.
pub fn log_dir() -> PathBuf {
    BaseDirs::new()
        .map(|base| base.data_local_dir().join("r2p").join("logs"))
        .unwrap_or_else(|| PathBuf::from("r2p-logs"))
}
