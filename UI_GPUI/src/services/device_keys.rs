//! Paired-device HMAC key persistence (`device-keys.json`).
//!
//! Keys are stored in `%APPDATA%\PinoraStudio\device-keys.json` using the same
//! JSON schema as legacy Tauri (`{"devices":{"<12-hex-mac>":"<64-hex-key>"}}`).
//! On first launch, if the native key file does not yet exist and legacy
//! `%APPDATA%\com.owner.ui\device-keys.json` is present, keys are imported
//! read-only without modifying or deleting the legacy file (`DEC-C05`).
//!
//! Keys never enter UI logs, status strings, or `Debug` output.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pinora_protocol::auth::{Key, from_hex};
use serde::{Deserialize, Serialize};

use crate::settings::default_app_data_dir;

#[derive(Debug, Default, Serialize, Deserialize)]
struct KeyFile {
    devices: BTreeMap<String, String>,
}

/// Manages paired-device HMAC-SHA256 keys.
#[derive(Debug, Default)]
pub struct DeviceKeys {
    /// `None` for in-memory test instances or hosts without an app data directory.
    path: Option<PathBuf>,
    file: KeyFile,
}

/// Device IDs are the ESP32 base MAC as 12 hex digits.
pub fn is_device_id(text: &str) -> bool {
    from_hex::<6>(text).is_some()
}

/// Returns the default native key store path (`%APPDATA%\PinoraStudio\device-keys.json`).
pub fn default_device_keys_path() -> Option<PathBuf> {
    default_app_data_dir().map(|dir| dir.join("device-keys.json"))
}

/// Returns the legacy Tauri key store path (`%APPDATA%\com.owner.ui\device-keys.json`)
/// for optional read-only first-run import.
pub fn legacy_tauri_keys_path() -> Option<PathBuf> {
    dirs::data_dir()
        .or_else(dirs::config_dir)
        .map(|base| base.join("com.owner.ui").join("device-keys.json"))
}

impl DeviceKeys {
    /// Loads the default native key store, performing a one-time read-only import
    /// from the legacy Tauri store if the native file does not exist yet.
    pub fn load_default() -> Self {
        match default_device_keys_path() {
            Some(path) => Self::load_with_legacy_import(path, legacy_tauri_keys_path()),
            None => {
                log::warn!("No app data directory available; paired keys kept in memory only");
                Self::default()
            }
        }
    }

    /// Loads keys from `path`; missing or corrupt files default to empty.
    pub fn load(path: PathBuf) -> Self {
        let file = read_key_file(&path).unwrap_or_default();
        Self {
            path: Some(path),
            file,
        }
    }

    /// Loads from `path`, importing read-only from `legacy_path` if `path` does not exist.
    pub fn load_with_legacy_import(path: PathBuf, legacy_path: Option<PathBuf>) -> Self {
        if path.exists() {
            return Self::load(path);
        }
        if let Some(legacy) = legacy_path
            && legacy.exists()
            && let Some(imported) = read_key_file(&legacy)
            && !imported.devices.is_empty()
        {
            let mut store = Self {
                path: Some(path.clone()),
                file: KeyFile::default(),
            };
            for (device_id, key_hex) in imported.devices {
                if is_device_id(&device_id)
                    && let Some(key) = Key::from_hex(&key_hex)
                {
                    store
                        .file
                        .devices
                        .insert(device_id.to_ascii_lowercase(), key.to_hex());
                }
            }
            if !store.file.devices.is_empty() {
                if let Err(error) = store.save() {
                    log::warn!("Imported legacy device keys into memory (save deferred): {error}");
                } else {
                    log::info!(
                        "Imported {} paired device key(s) read-only from legacy Pinora store",
                        store.file.devices.len()
                    );
                }
            }
            return store;
        }
        Self {
            path: Some(path),
            file: KeyFile::default(),
        }
    }

    pub fn get(&self, device_id: &str) -> Option<Key> {
        let id = device_id.to_ascii_lowercase();
        self.file
            .devices
            .get(&id)
            .and_then(|hex| Key::from_hex(hex))
    }

    pub fn device_ids(&self) -> Vec<String> {
        self.file.devices.keys().cloned().collect()
    }

    pub fn insert(&mut self, device_id: &str, key: &Key) -> Result<(), String> {
        if !is_device_id(device_id) {
            return Err(format!("Invalid device id {device_id:?}"));
        }
        let id = device_id.to_ascii_lowercase();
        let previous = self.file.devices.insert(id.clone(), key.to_hex());
        if let Err(error) = self.save() {
            match previous {
                Some(old) => {
                    self.file.devices.insert(id, old);
                }
                None => {
                    self.file.devices.remove(&id);
                }
            }
            return Err(error);
        }
        Ok(())
    }

    /// Removes a device key locally. Returns whether the device was known.
    pub fn remove(&mut self, device_id: &str) -> Result<bool, String> {
        let id = device_id.to_ascii_lowercase();
        let Some(previous) = self.file.devices.remove(&id) else {
            return Ok(false);
        };
        if let Err(error) = self.save() {
            self.file.devices.insert(id, previous);
            return Err(error);
        }
        Ok(true)
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        let json = serde_json::to_vec_pretty(&self.file).map_err(|error| error.to_string())?;
        let temp = path.with_extension("json.tmp");
        write_private_file(&temp, &json).map_err(|error| error.to_string())?;
        std::fs::rename(&temp, path).map_err(|error| error.to_string())
    }
}

fn read_key_file(path: &Path) -> Option<KeyFile> {
    match std::fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<KeyFile>(&bytes) {
            Ok(parsed) => Some(parsed),
            Err(error) => {
                log::warn!("Ignoring unreadable {}: {error}", path.display());
                None
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            log::warn!("Could not read {}: {error}", path.display());
            None
        }
    }
}

fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(bytes)
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinora_protocol::auth::KEY_BYTES;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!(
                "pinora-gpui-keys-test-{}-{name}",
                std::process::id()
            ))
            .join("device-keys.json")
    }

    #[test]
    fn keys_persist_across_loads_and_can_be_forgotten() {
        let path = temp_path("persist");
        let root = path.parent().expect("parent").to_path_buf();
        let _ = std::fs::remove_dir_all(&root);
        let key = Key::from_bytes([7; KEY_BYTES]);

        let mut keys = DeviceKeys::load(path.clone());
        assert!(keys.get("a1b2c3d4e5f6").is_none());
        keys.insert("A1B2C3D4E5F6", &key).expect("insert key");

        let mut reloaded = DeviceKeys::load(path.clone());
        assert_eq!(reloaded.get("a1b2c3d4e5f6"), Some(key));
        assert_eq!(reloaded.device_ids(), vec!["a1b2c3d4e5f6".to_string()]);
        assert!(reloaded.remove("a1b2c3d4e5f6").expect("remove"));
        assert!(!reloaded.remove("a1b2c3d4e5f6").expect("second remove"));
        assert!(DeviceKeys::load(path).get("a1b2c3d4e5f6").is_none());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn read_only_legacy_import_preserves_original_file() {
        let legacy = temp_path("legacy-src");
        let native = temp_path("native-dst");
        let legacy_dir = legacy.parent().expect("legacy dir");
        let native_dir = native.parent().expect("native dir");
        let _ = std::fs::remove_dir_all(legacy_dir);
        let _ = std::fs::remove_dir_all(native_dir);

        let key = Key::from_bytes([4; KEY_BYTES]);
        let mut legacy_store = DeviceKeys::load(legacy.clone());
        legacy_store
            .insert("aabbccddeeff", &key)
            .expect("seed legacy");
        let original_bytes = std::fs::read(&legacy).expect("read legacy");

        let imported = DeviceKeys::load_with_legacy_import(native.clone(), Some(legacy.clone()));
        assert_eq!(imported.get("aabbccddeeff"), Some(key));
        assert!(native.exists());
        assert_eq!(
            std::fs::read(&legacy).expect("legacy untouched"),
            original_bytes
        );

        let _ = std::fs::remove_dir_all(legacy_dir);
        let _ = std::fs::remove_dir_all(native_dir);
    }

    #[test]
    fn failed_save_rolls_back_and_rejects_bad_device_ids() {
        let mut mem = DeviceKeys::default();
        let key = Key::from_bytes([5; KEY_BYTES]);
        assert!(mem.insert("../escape", &key).is_err());

        let dir = temp_path("rollback-dir");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let mut keys = DeviceKeys::load(dir.clone());
        assert!(keys.insert("a1b2c3d4e5f6", &key).is_err());
        assert!(keys.get("a1b2c3d4e5f6").is_none());
        let _ = std::fs::remove_dir_all(dir.parent().expect("parent"));
    }
}
