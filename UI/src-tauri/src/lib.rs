//! Pinora desktop backend: owns device connections and bridges them to the React
//! frontend.
//!
//! * `commands`: the IPC surface (`invoke` names are a contract, C-06).
//! * `serial_transport`: USB serial / Bluetooth SPP COM ports.
//! * `bluetooth_ports`: Windows discovery of outgoing SPP ports.
//! * `line_classifier`: splits COM/Wi-Fi lines into protocol, auth, and console lines.
//! * `wifi_transport`: authenticated TCP listener for the Wi-Fi firmware transport.
//! * `auth_link`: backend-only protocol v2 mutual authentication & command signing.
//! * `device_keys`: local persistence of paired-device HMAC keys (never sent to UI).
//! * `events`: `EventSink` abstraction for Tauri event emission and unit testing.
//!
//! Events emitted to the frontend: `espState` (one validated protocol line),
//! `espConsole` (any other COM line, added in Phase 1C), `deviceAuth` (authentication
//! status and USB pairing outcomes, added in Phase 2B), and `wifiConnection`,
//! `bluetoothConnection` and `serialConnection` (added in Phase 2A; `"Disconnected"`
//! only) with `"Connected"` / `"Disconnected"`, contract C-07.

mod auth_link;
mod bluetooth_ports;
mod commands;
mod device_keys;
mod events;
mod line_classifier;
mod serial_transport;
mod wifi_transport;

use std::sync::{Arc, Mutex};
use tauri::Manager;

use device_keys::DeviceKeys;
use serial_transport::AppState;
use wifi_transport::WifiTransport;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(tauri_plugin_log::log::LevelFilter::Info)
                .clear_targets()
                .target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::Stdout,
                ))
                .format(|out, message, record| {
                    out.finish(format_args!(
                        "[{}][{}] {}",
                        chrono::Local::now().format("%H:%M:%S"),
                        record.level(),
                        message
                    ))
                })
                .build(),
        )
        .setup(|app| {
            // Paired-device keys (Phase 2B); never exposed to the WebView.
            let keys = match app.path().app_data_dir() {
                Ok(dir) => DeviceKeys::load(dir.join("device-keys.json")),
                Err(error) => {
                    log::warn!(
                        "No app data directory ({error}); paired keys are kept in memory only"
                    );
                    DeviceKeys::default()
                }
            };
            let keys = Arc::new(Mutex::new(keys));
            app.manage(Arc::clone(&keys));
            app.manage(Mutex::new(AppState::new(keys)));
            app.manage(Mutex::new(None::<WifiTransport>));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::start_port,
            commands::get_available_ports,
            commands::get_available_bluetooth_ports,
            commands::start_bluetooth_port,
            commands::send_data,
            commands::stop_port,
            commands::start_wifi_listener,
            commands::stop_wifi_listener,
            commands::get_wifi_listener_status,
            commands::provision_device_key,
            commands::clear_device_key,
            commands::forget_device_key,
            commands::list_paired_devices,
            commands::get_auth_status
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
