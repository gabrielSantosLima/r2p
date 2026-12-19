use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Default control-channel port reserved for the host.
pub const DEFAULT_LISTEN_PORT: u16 = 47820;

/// Host settings persisted as JSON in the application data directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostConfig {
    pub display_name: String,
    pub listen_port: u16,
    /// Closing the window hides it to the tray instead of exiting.
    pub minimize_to_tray_on_close: bool,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            display_name: "r2p Host".to_owned(),
            listen_port: DEFAULT_LISTEN_PORT,
            minimize_to_tray_on_close: true,
        }
    }
}

/// File-backed store for [`HostConfig`].
#[derive(Debug, Clone)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads the config, returning defaults when the file does not exist yet.
    pub fn load(&self) -> Result<HostConfig, CoreError> {
        match fs::read_to_string(&self.path) {
            Ok(contents) => {
                serde_json::from_str(&contents).map_err(|source| CoreError::InvalidConfig {
                    path: self.path.clone(),
                    source,
                })
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(HostConfig::default()),
            Err(source) => Err(CoreError::ReadConfig {
                path: self.path.clone(),
                source,
            }),
        }
    }

    /// Writes the config as pretty JSON, creating parent directories if needed.
    pub fn save(&self, config: &HostConfig) -> Result<(), CoreError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|source| CoreError::WriteConfig {
                path: self.path.clone(),
                source,
            })?;
        }

        let json =
            serde_json::to_string_pretty(config).map_err(|source| CoreError::InvalidConfig {
                path: self.path.clone(),
                source,
            })?;

        fs::write(&self.path, format!("{json}\n")).map_err(|source| CoreError::WriteConfig {
            path: self.path.clone(),
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_host_contract() {
        let config = HostConfig::default();
        assert_eq!(config.display_name, "r2p Host");
        assert_eq!(config.listen_port, DEFAULT_LISTEN_PORT);
        assert!(config.minimize_to_tray_on_close);
    }

    #[test]
    fn missing_file_returns_defaults() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = ConfigStore::new(dir.path().join("host.json"));
        assert_eq!(store.load().expect("load"), HostConfig::default());
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = ConfigStore::new(dir.path().join("nested").join("host.json"));
        let config = HostConfig {
            display_name: "Desk PC".to_owned(),
            listen_port: 48000,
            minimize_to_tray_on_close: false,
        };

        store.save(&config).expect("save");
        assert_eq!(store.load().expect("load"), config);
    }

    #[test]
    fn partial_config_keeps_defaults() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("host.json");
        fs::write(&path, r#"{"display_name":"Office"}"#).expect("write");
        let store = ConfigStore::new(path);

        let config = store.load().expect("load");
        assert_eq!(config.display_name, "Office");
        assert_eq!(config.listen_port, DEFAULT_LISTEN_PORT);
        assert!(config.minimize_to_tray_on_close);
    }

    #[test]
    fn invalid_json_returns_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("host.json");
        fs::write(&path, "{not-json").expect("write");
        let store = ConfigStore::new(path);

        assert!(matches!(store.load(), Err(CoreError::InvalidConfig { .. })));
    }
}
