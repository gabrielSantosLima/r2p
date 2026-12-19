use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Input permissions granted to a trusted device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Permissions {
    pub mouse: bool,
    pub keyboard: bool,
    pub gamepad: bool,
    /// XInput slot 1–4, or 0 when no slot is assigned.
    pub gamepad_slot: u8,
}

impl Permissions {
    pub fn any_input(&self) -> bool {
        self.mouse || self.keyboard || self.gamepad
    }
}

/// A client device trusted by the host after a successful PIN pairing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedDevice {
    pub device_id: String,
    pub display_name: String,
    pub platform: String,
    pub app_version: String,
    /// SubjectPublicKeyInfo DER of the client's EC P-256 device key.
    pub public_key: Vec<u8>,
    #[serde(default)]
    pub permissions: Permissions,
    pub created_at_ms: u64,
    pub last_seen_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct TrustFile {
    #[serde(default)]
    devices: Vec<TrustedDevice>,
}

/// JSON-backed registry of trusted devices.
#[derive(Debug, Clone)]
pub struct TrustStore {
    path: PathBuf,
    devices: Vec<TrustedDevice>,
}

impl TrustStore {
    pub fn load(path: impl Into<PathBuf>) -> Result<Self, CoreError> {
        let path = path.into();
        match fs::read_to_string(&path) {
            Ok(contents) => {
                let file: TrustFile =
                    serde_json::from_str(&contents).map_err(|source| CoreError::InvalidStore {
                        kind: "trust store",
                        path: path.clone(),
                        source,
                    })?;
                Ok(Self {
                    path,
                    devices: file.devices,
                })
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self {
                path,
                devices: Vec::new(),
            }),
            Err(source) => Err(CoreError::ReadStore {
                kind: "trust store",
                path,
                source,
            }),
        }
    }

    pub fn save(&self) -> Result<(), CoreError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|source| CoreError::WriteStore {
                kind: "trust store",
                path: self.path.clone(),
                source,
            })?;
        }
        let file = TrustFile {
            devices: self.devices.clone(),
        };
        let json =
            serde_json::to_string_pretty(&file).map_err(|source| CoreError::InvalidStore {
                kind: "trust store",
                path: self.path.clone(),
                source,
            })?;
        fs::write(&self.path, format!("{json}\n")).map_err(|source| CoreError::WriteStore {
            kind: "trust store",
            path: self.path.clone(),
            source,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn devices(&self) -> &[TrustedDevice] {
        &self.devices
    }

    pub fn get(&self, device_id: &str) -> Option<&TrustedDevice> {
        self.devices.iter().find(|d| d.device_id == device_id)
    }

    pub fn get_mut(&mut self, device_id: &str) -> Option<&mut TrustedDevice> {
        self.devices.iter_mut().find(|d| d.device_id == device_id)
    }

    pub fn upsert(&mut self, device: TrustedDevice) {
        if let Some(existing) = self.get_mut(&device.device_id) {
            let created = existing.created_at_ms;
            *existing = device;
            existing.created_at_ms = created;
        } else {
            self.devices.push(device);
        }
    }

    pub fn remove(&mut self, device_id: &str) -> Option<TrustedDevice> {
        let index = self.devices.iter().position(|d| d.device_id == device_id)?;
        Some(self.devices.remove(index))
    }

    pub fn update_last_seen(&mut self, device_id: &str, now_ms: u64) {
        if let Some(device) = self.get_mut(device_id) {
            device.last_seen_ms = now_ms;
        }
    }

    pub fn set_permissions(&mut self, device_id: &str, permissions: Permissions) -> bool {
        if let Some(device) = self.get_mut(device_id) {
            device.permissions = permissions;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_device(id: &str) -> TrustedDevice {
        TrustedDevice {
            device_id: id.to_owned(),
            display_name: "Phone".to_owned(),
            platform: "android".to_owned(),
            app_version: "0.1.0".to_owned(),
            public_key: vec![1, 2, 3, 4],
            permissions: Permissions::default(),
            created_at_ms: 100,
            last_seen_ms: 100,
        }
    }

    #[test]
    fn missing_file_starts_empty() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = TrustStore::load(dir.path().join("trusted.json")).expect("load");
        assert!(store.devices().is_empty());
    }

    #[test]
    fn upsert_save_and_load_round_trip() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("nested").join("trusted.json");
        let mut store = TrustStore::load(&path).expect("load");
        store.upsert(sample_device("device-1"));
        store.save().expect("save");

        let loaded = TrustStore::load(&path).expect("reload");
        assert_eq!(loaded.devices().len(), 1);
        assert_eq!(loaded.get("device-1"), Some(&sample_device("device-1")));
    }

    #[test]
    fn upsert_keeps_original_created_timestamp() {
        let mut store = TrustStore {
            path: PathBuf::from("unused.json"),
            devices: Vec::new(),
        };
        store.upsert(sample_device("device-1"));
        let mut updated = sample_device("device-1");
        updated.display_name = "Renamed".to_owned();
        updated.created_at_ms = 999;
        store.upsert(updated);

        let device = store.get("device-1").expect("device");
        assert_eq!(device.display_name, "Renamed");
        assert_eq!(device.created_at_ms, 100);
    }

    #[test]
    fn permissions_default_to_denied() {
        let permissions = Permissions::default();
        assert!(!permissions.any_input());
        assert_eq!(permissions.gamepad_slot, 0);
    }

    #[test]
    fn remove_and_permission_update() {
        let mut store = TrustStore {
            path: PathBuf::from("unused.json"),
            devices: Vec::new(),
        };
        store.upsert(sample_device("device-1"));
        let permissions = Permissions {
            mouse: true,
            keyboard: true,
            gamepad: true,
            gamepad_slot: 2,
        };
        assert!(store.set_permissions("device-1", permissions));
        assert_eq!(
            store.get("device-1").expect("device").permissions,
            permissions
        );
        assert!(store.remove("device-1").is_some());
        assert!(store.get("device-1").is_none());
    }
}
