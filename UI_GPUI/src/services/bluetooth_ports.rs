//! Serial and Windows outgoing Bluetooth Classic SPP virtual COM port discovery.
//!
//! `serialport` can classify paired Bluetooth SPP ports as `Unknown` on Windows.
//! To discover outgoing SPP ports reliably without blocking the GPUI UI thread
//! or flashing a console window, this module intersects `serialport::available_ports()`
//! with Windows `Win32_SerialPort` PnP metadata (`BTHENUM\*` excluding incoming
//! `_LOCALMFG&0000\` listeners), cached for [`CACHE_TTL`] (10 seconds).

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serialport::{SerialPortInfo, SerialPortType};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How long a Windows Bluetooth PnP port query stays cached.
pub const CACHE_TTL: Duration = Duration::from_secs(10);

/// Discovered COM port descriptor for display and stable selection identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortInfo {
    pub name: String,
    pub detail: String,
    pub is_bluetooth: bool,
}

impl PortInfo {
    pub fn display_label(&self) -> String {
        if self.detail.is_empty() {
            self.name.clone()
        } else {
            format!("{} — {}", self.name, self.detail)
        }
    }
}

/// Time-limited cache of one value (pure, clock-injectable for unit tests).
#[derive(Debug)]
pub struct TtlCache<T> {
    entry: Option<(Instant, T)>,
    ttl: Duration,
}

impl<T: Clone> TtlCache<T> {
    pub const fn new(ttl: Duration) -> Self {
        Self { entry: None, ttl }
    }

    /// Returns cached value if younger than TTL; otherwise runs `fetch()` and stamps
    /// the post-fetch timestamp so slow queries do not immediately expire.
    pub fn get_or_fetch_with_clock<E>(
        &mut self,
        mut clock: impl FnMut() -> Instant,
        fetch: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        let now = clock();
        if let Some((at, value)) = &self.entry
            && now.duration_since(*at) < self.ttl
        {
            return Ok(value.clone());
        }
        let value = fetch()?;
        self.entry = Some((clock(), value.clone()));
        Ok(value)
    }

    pub fn invalidate(&mut self) {
        self.entry = None;
    }
}

#[cfg(windows)]
static BT_PORT_CACHE: Mutex<TtlCache<Vec<String>>> = Mutex::new(TtlCache::new(CACHE_TTL));

/// Enumerates positively identified USB COM ports (blocking; call off the UI thread).
pub fn list_serial_ports() -> Result<Vec<PortInfo>, String> {
    let ports = serialport::available_ports()
        .map_err(|error| format!("Could not list serial ports: {error}"))?;
    Ok(usb_ports(ports))
}

fn usb_ports(ports: Vec<SerialPortInfo>) -> Vec<PortInfo> {
    ports
        .into_iter()
        .filter_map(|port| {
            let SerialPortType::UsbPort(info) = port.port_type else {
                return None;
            };
            let detail = info
                .product
                .or(info.manufacturer)
                .unwrap_or_else(|| format!("USB {:04X}:{:04X}", info.vid, info.pid));
            Some(PortInfo {
                name: port.port_name,
                detail,
                is_bluetooth: false,
            })
        })
        .collect()
}

/// Enumerates paired outgoing Bluetooth Classic SPP COM ports (blocking; call off the UI thread).
pub fn list_bluetooth_ports(refresh: bool) -> Result<Vec<PortInfo>, String> {
    let ports = serialport::available_ports()
        .map_err(|error| format!("Could not list paired Bluetooth COM ports: {error}"))?;
    #[cfg(windows)]
    let windows_bt = windows_bluetooth_ports(refresh)?;
    #[cfg(not(windows))]
    let _ = refresh;

    Ok(ports
        .into_iter()
        .filter(|port| {
            #[cfg(windows)]
            {
                windows_bt
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&port.port_name))
            }
            #[cfg(not(windows))]
            {
                matches!(port.port_type, SerialPortType::BluetoothPort)
            }
        })
        .map(|port| PortInfo {
            name: port.port_name,
            detail: format!(
                "Outgoing Bluetooth SPP ({})",
                pinora_protocol::bluetooth_config::SERVICE_NAME
            ),
            is_bluetooth: true,
        })
        .collect())
}

#[cfg(windows)]
fn windows_bluetooth_ports(refresh: bool) -> Result<Vec<String>, String> {
    let mut cache = BT_PORT_CACHE.lock().map_err(|error| error.to_string())?;
    if refresh {
        cache.invalidate();
    }
    cache.get_or_fetch_with_clock(Instant::now, query_windows_bluetooth_ports)
}

#[cfg(windows)]
fn query_windows_bluetooth_ports() -> Result<Vec<String>, String> {
    let output = std::process::Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$ErrorActionPreference = 'Stop'; Get-CimInstance Win32_SerialPort | Where-Object { $_.PNPDeviceID -like 'BTHENUM\\*' -and $_.PNPDeviceID -notmatch '_LOCALMFG&0000\\\\' } | Select-Object -ExpandProperty DeviceID",
        ])
        .output()
        .map_err(|error| format!("Could not inspect Windows Bluetooth COM ports: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Could not inspect Windows Bluetooth COM ports: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_inventory_excludes_bluetooth_and_unidentified_com_ports() {
        let ports = usb_ports(vec![
            SerialPortInfo {
                port_name: "COM1".into(),
                port_type: SerialPortType::BluetoothPort,
            },
            SerialPortInfo {
                port_name: "COM2".into(),
                port_type: SerialPortType::Unknown,
            },
            SerialPortInfo {
                port_name: "COM8".into(),
                port_type: SerialPortType::UsbPort(serialport::UsbPortInfo {
                    vid: 0x10c4,
                    pid: 0xea60,
                    serial_number: None,
                    manufacturer: None,
                    product: None,
                }),
            },
        ]);
        assert_eq!(ports.len(), 1);
        assert_eq!(ports[0].name, "COM8");
        assert_eq!(ports[0].detail, "USB 10C4:EA60");
    }

    #[test]
    fn cache_reuses_fresh_values_refetches_stale_and_does_not_cache_errors() {
        let mut cache = TtlCache::new(Duration::from_secs(10));
        let start = Instant::now();
        let mut calls = 0u32;

        let first = cache.get_or_fetch_with_clock(
            || start,
            || {
                calls += 1;
                Ok::<_, &str>(vec!["COM5".to_string()])
            },
        );
        assert_eq!(first, Ok(vec!["COM5".to_string()]));

        let cached = cache.get_or_fetch_with_clock(
            || start + Duration::from_secs(9),
            || {
                calls += 1;
                Ok::<_, &str>(vec!["COM9".to_string()])
            },
        );
        assert_eq!(cached, Ok(vec!["COM5".to_string()]));
        assert_eq!(calls, 1);

        let expired = cache.get_or_fetch_with_clock(
            || start + Duration::from_secs(10),
            || {
                calls += 1;
                Ok::<_, &str>(vec!["COM9".to_string()])
            },
        );
        assert_eq!(expired, Ok(vec!["COM9".to_string()]));
        assert_eq!(calls, 2);

        cache.invalidate();
        let err = cache.get_or_fetch_with_clock(
            || start + Duration::from_secs(11),
            || Err::<Vec<String>, &str>("pnp failed"),
        );
        assert_eq!(err, Err("pnp failed"));
        let recovered = cache.get_or_fetch_with_clock(
            || start + Duration::from_secs(11),
            || {
                calls += 1;
                Ok::<_, &str>(vec!["COM12".to_string()])
            },
        );
        assert_eq!(recovered, Ok(vec!["COM12".to_string()]));
        assert_eq!(calls, 3);
    }
}
