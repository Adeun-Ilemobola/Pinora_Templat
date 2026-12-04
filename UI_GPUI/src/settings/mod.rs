//! Native settings persistence for Pinora Studio (`settings.json`).
//!
//! Stores user preferences (appearance mode, color palette, sidebar collapse,
//! default transport parameters) under the user's standard application data
//! directory (`%APPDATA%\PinoraStudio\settings.json` on Windows). Corrupt files
//! or unknown future values fall back safely to defaults without crashing.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::theme::{AppearanceMode, ColorPalette};

pub const SETTINGS_SCHEMA_VERSION: u32 = 1;
pub const SUPPORTED_BAUD_RATES: [u32; 4] = [115_200, 230_400, 460_800, 921_600];

/// Transport modes supported by Pinora Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TransportKind {
    Serial,
    /// Matches active firmware default (`Firmware_Templates/src/main.rs`).
    #[default]
    Bluetooth,
    Wifi,
    /// Opt-in in-process simulated ESP32 transport (always clearly badged).
    Simulated,
}

impl TransportKind {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Serial => "serial",
            Self::Bluetooth => "bluetooth",
            Self::Wifi => "wifi",
            Self::Simulated => "simulated",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Serial => "USB Serial",
            Self::Bluetooth => "Bluetooth SPP",
            Self::Wifi => "Wi-Fi TCP",
            Self::Simulated => "Simulated Device",
        }
    }
}

/// Persisted application preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub schema_version: u32,
    #[serde(deserialize_with = "deserialize_or_default")]
    pub appearance: AppearanceMode,
    #[serde(deserialize_with = "deserialize_or_default")]
    pub palette: ColorPalette,
    pub sidebar_collapsed: bool,
    #[serde(deserialize_with = "deserialize_or_default")]
    pub default_transport: TransportKind,
    pub default_baud_rate: u32,
    pub default_wifi_port: u16,
    pub default_wifi_bind: String,
    pub enable_simulation_mode: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            appearance: AppearanceMode::System,
            palette: ColorPalette::PinoraSage,
            sidebar_collapsed: false,
            default_transport: TransportKind::Bluetooth,
            default_baud_rate: 115_200,
            default_wifi_port: pinora_protocol::wifi_config::DESKTOP_PORT,
            default_wifi_bind: "0.0.0.0".to_string(),
            enable_simulation_mode: false,
        }
    }
}

impl AppSettings {
    /// Clamps or normalizes fields loaded from untrusted/older JSON files.
    pub fn sanitize(&mut self) {
        self.schema_version = SETTINGS_SCHEMA_VERSION;
        if self.default_transport == TransportKind::Simulated && !self.enable_simulation_mode {
            self.default_transport = TransportKind::default();
        }
        if !SUPPORTED_BAUD_RATES.contains(&self.default_baud_rate) {
            self.default_baud_rate = 115_200;
        }
        if self.default_wifi_port == 0 {
            self.default_wifi_port = pinora_protocol::wifi_config::DESKTOP_PORT;
        }
        if self.default_wifi_bind.trim().is_empty() {
            self.default_wifi_bind = "0.0.0.0".to_string();
        }
    }
}

/// Deserializes a field, returning `T::default()` if the JSON value is invalid or
/// came from an unknown/removed enum variant.
fn deserialize_or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

/// Returns the default Pinora Studio app data directory (`%APPDATA%\PinoraStudio`).
pub fn default_app_data_dir() -> Option<PathBuf> {
    dirs::config_dir()
        .or_else(dirs::data_dir)
        .map(|base| base.join("PinoraStudio"))
}

/// Returns the default settings file path (`%APPDATA%\PinoraStudio\settings.json`).
pub fn default_settings_path() -> Option<PathBuf> {
    default_app_data_dir().map(|dir| dir.join("settings.json"))
}

/// Owns in-memory [`AppSettings`] and optional atomic disk persistence.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: Option<PathBuf>,
    data: AppSettings,
}

impl Default for SettingsStore {
    fn default() -> Self {
        Self::in_memory()
    }
}

impl SettingsStore {
    /// Creates an in-memory store (used by headless tests or when no app data dir exists).
    pub fn in_memory() -> Self {
        Self {
            path: None,
            data: AppSettings::default(),
        }
    }

    /// Loads settings from the default platform path, falling back gracefully on error.
    pub fn load_default() -> Self {
        match default_settings_path() {
            Some(path) => Self::load(path),
            None => {
                log::warn!("No application config directory found; settings stay in memory");
                Self::in_memory()
            }
        }
    }

    /// Loads settings from `path`; missing or invalid files fall back to safe defaults.
    pub fn load(path: PathBuf) -> Self {
        let mut data = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<AppSettings>(&bytes).unwrap_or_else(|error| {
                log::warn!(
                    "Ignoring unreadable settings file {}: {error}",
                    path.display()
                );
                AppSettings::default()
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => AppSettings::default(),
            Err(error) => {
                log::warn!("Could not read settings file {}: {error}", path.display());
                AppSettings::default()
            }
        };
        data.sanitize();
        Self {
            path: Some(path),
            data,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn data(&self) -> &AppSettings {
        &self.data
    }

    /// Applies `edit`, sanitizes the result, and persists atomically if backed by disk.
    pub fn update(&mut self, edit: impl FnOnce(&mut AppSettings)) -> Result<(), String> {
        let previous = self.data.clone();
        edit(&mut self.data);
        self.data.sanitize();
        if let Err(error) = self.save() {
            self.data = previous;
            return Err(error);
        }
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        let bytes = serde_json::to_vec_pretty(&self.data).map_err(|error| error.to_string())?;
        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, bytes).map_err(|error| error.to_string())?;
        std::fs::rename(&temp, path).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_settings_path(tag: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!(
                "pinora-studio-settings-test-{}-{tag}",
                std::process::id()
            ))
            .join("settings.json")
    }

    #[test]
    fn settings_round_trip_persists_theme_and_sidebar() {
        let path = temp_settings_path("roundtrip");
        let _ = std::fs::remove_dir_all(path.parent().expect("parent dir"));

        let mut store = SettingsStore::load(path.clone());
        assert_eq!(store.data().appearance, AppearanceMode::System);
        assert_eq!(store.data().palette, ColorPalette::PinoraSage);
        assert!(!store.data().sidebar_collapsed);

        store
            .update(|s| {
                s.appearance = AppearanceMode::Dark;
                s.palette = ColorPalette::AmberLab;
                s.sidebar_collapsed = true;
                s.default_wifi_port = 9000;
                s.default_baud_rate = 460_800;
            })
            .expect("save settings");

        let reloaded = SettingsStore::load(path.clone());
        assert_eq!(reloaded.data().appearance, AppearanceMode::Dark);
        assert_eq!(reloaded.data().palette, ColorPalette::AmberLab);
        assert!(reloaded.data().sidebar_collapsed);
        assert_eq!(reloaded.data().default_wifi_port, 9000);
        assert_eq!(reloaded.data().default_baud_rate, 460_800);

        let _ = std::fs::remove_dir_all(path.parent().expect("parent dir"));
    }

    #[test]
    fn corrupt_and_unknown_values_fall_back_safely() {
        let path = temp_settings_path("corrupt");
        let dir = path.parent().expect("parent dir");
        std::fs::create_dir_all(dir).expect("create dir");

        std::fs::write(&path, b"{not valid json").expect("write corrupt");
        let loaded = SettingsStore::load(path.clone());
        assert_eq!(loaded.data(), &AppSettings::default());

        // Partial/unknown enum variants & out-of-range numeric values
        std::fs::write(
            &path,
            br#"{"appearance":"neon-future","palette":"removed-theme","default_baud_rate":123,"default_wifi_port":0,"default_wifi_bind":"   ","sidebar_collapsed":true}"#,
        )
        .expect("write legacy/unknown");
        let sanitized = SettingsStore::load(path.clone());
        assert_eq!(sanitized.data().appearance, AppearanceMode::System);
        assert_eq!(sanitized.data().palette, ColorPalette::PinoraSage);
        assert_eq!(sanitized.data().default_baud_rate, 115_200);
        assert_eq!(
            sanitized.data().default_wifi_port,
            pinora_protocol::wifi_config::DESKTOP_PORT
        );
        assert_eq!(sanitized.data().default_wifi_bind, "0.0.0.0");
        assert!(sanitized.data().sidebar_collapsed);

        let _ = std::fs::remove_dir_all(dir);
    }
}
