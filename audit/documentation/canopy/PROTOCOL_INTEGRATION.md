# Operation CANOPY — Shared Protocol & Firmware Integration Specification

- **Operation ID**: `CANOPY-2026-12-03`
- **Authoritative Protocol Crate**: `protocol/Cargo.toml` (`name = "pinora-protocol"`, `version = "0.8.0-alpha"`, `edition = "2024"`)
- **Protected Scope**: `protocol/` and `Firmware_Templates/` are **read-only**. `UI_GPUI/` conforms to every existing wire contract verbatim.

## 1. Cargo Dependency Integration

`UI_GPUI/Cargo.toml` links the existing shared crate directly via relative path dependency (matching the repository's standalone-crate pattern used by `UI/src-tauri/Cargo.toml` and `tests/firmware-host/Cargo.toml`):

```toml
[dependencies]
pinora-protocol = { path = "../protocol", features = ["auth"] }
```

### Feature Flags & Build Script Behavior
- **`auth` feature (enabled)**: Pulls `hmac = "=0.12.1"` and `sha2 = "=0.10.9"` (with `default-features = false`) and exposes `pinora_protocol::auth::{Key, Nonce, DeviceSession, ClientSession, AuthStatus, hmac_sha256, device_proof, desktop_proof, session_key, command_mac}`.
- **`protocol/build.rs`**: Reads local git-ignored `protocol/src/wifi_config.rs` if present, otherwise automatically falls back to `protocol/src/wifi_config.example.rs` (emitting a Cargo warning) and generates `$OUT_DIR/wifi_config.rs`. Fresh checkouts build cleanly without secrets.
- **No duplicate schemas**: Legacy `UI/src/lib/protocol/*.ts` and per-module Zod `schema.ts` files are **completely eliminated** in `UI_GPUI/`. Wire deserialization happens once, in Rust, directly into `pinora_protocol::ProtocolMessage`.

## 2. Locked Wire Compatibility Contracts

All wire quirks locked by `protocol/tests/golden/wire_format.txt` (120 golden vectors) are preserved verbatim by depending directly on `pinora-protocol`:

1. **Line framing (`protocol/src/framing.rs`)**:
   - Newline-delimited JSON (`\n`, optional trailing `\r` stripped, blank lines skipped).
   - `MAX_LINE_BYTES = 8192` (`bluetooth_config::MAX_MESSAGE_BYTES`) in both directions across all transports.
   - `MAX_AUTH_LINE_BYTES = 512` for Wi-Fi pre-protocol token exchange.
   - `LineFramer` reports `Frame::Overflow` once per oversized line and resynchronizes at the next `\n`.
   - `encode_line(&T)` serializes JSON, enforces `<= MAX_LINE_BYTES`, and appends `\n`.
2. **Envelope & Serde tagging**:
   - Inbound (Firmware → Desktop): `ProtocolMessage::{Registration, ModuleEvent, System, Auth}`.
   - Outbound (Desktop → Firmware): `IncomingCommand { id, command: ModuleCommand }` (or `SignedCommand { seq, mac, signed }` once authenticated on radio links).
   - Enums are externally tagged **except** `ImuEvent` (`#[serde(tag = "event_type")]`).
   - Unit command variants (`RangefinderCommandPayload::{StartRanging, StopRanging}`) serialize as bare strings.
3. **Wire spellings (displayed human-friendly in UI, never renamed on wire)**:
   - `Registration::lool_up_id` (display as module name)
   - `ButtonEvent::Ckick {}` (display as click event)
   - `ScanState::Idol` (display as `"Idle"`)
   - `RangPoint::distant` (display as distance in `mm`)
   - `Registration::parent_id == ""` indicates a top-level module; non-empty indicates a child module owned by that parent UUID.
4. **Protocol version & reserved IDs**:
   - `PROTOCOL_VERSION = 2`. Pre-v1 firmware omits `SystemInfo.protocol_version`, which deserializes as `0`.
   - `SYSTEM_COMMAND_ID = "SSI"`. Reserved source `"log"` emits `SysLog` without a module store.
   - Rediscovery command sent automatically after every connection: `{"id":"SSI","command":{"System":{"Rediscover":{}}}}`.

## 3. End-to-End Bidirectional Data Lifecycle

### Inbound (Firmware → UI)
```text
ESP32 Module / TransportEmitter (128-slot sync_channel)
  → Active Firmware Transport (Bluetooth Classic SPP [default] | Wi-Fi TCP | USB UART0)
  → Native UI_GPUI Reader Thread (serialport / TcpStream / MockTransport)
  → pinora_protocol::framing::LineFramer (8 KiB bound)
  → line_classifier::classify():
      • ProtocolMessage::Auth(msg)  → AuthLink::on_auth_message() + DeviceKeys (never exposed to UI logs!)
                                      → writes AuthResponse if needed; sends AuthStatus/PairingEvent to session channel
      • ProtocolMessage::System/Registration/ModuleEvent → sent typed over channel to AppState
      • Unparseable / ESP-IDF logs  → sent as ConsoleLine to Console buffer (never crashes protocol path)
  → AppState (GPUI Entity, foreground thread) drains bounded batches:
      • Appends to bounded 5,000-entry LogHistory (with receipt timestamp + monotonic ID)
      • Routes System → system_info
      • Routes Registration → insertion-ordered ModuleRegistry (preserves existing state on rediscovery; flags duplicate lookup IDs)
      • Routes ModuleEvent → target module state (SysLog stays in LogHistory only)
  → cx.notify() triggers reactive redraw of observing GPUI views
```

### Outbound (UI → Firmware)
```text
GPUI Control Interaction (e.g., LED slider commit, LiDAR StartScan, Servo SetAngle)
  → Command eligibility gate (can_send_commands: Connected && !has_parent && (USB || Auth in {Authenticated, Unprovisioned, Idle}))
  → Typed pinora_protocol::IncomingCommand constructed directly in Rust
  → SessionService::send_command(IncomingCommand)
  → AuthLink::prepare_outgoing(&IncomingCommand):
      • Rejects reserved system commands (ProvisionKey, ClearKey, AuthBegin, AuthResponse) from normal UI path; allows SystemCommand::Rediscover
      • Signs as SignedCommand { seq, mac, signed } when authenticated on Bluetooth/Wi-Fi; plain otherwise
      • Enforces MAX_LINE_BYTES via pinora_protocol::framing::encode_line
  → Active transport writer flushes framed JSON line to COM port / TCP socket / MockTransport
  → Transport error returned directly to caller (and triggers disconnect event on fatal socket/COM failure)
```

## 4. Transport & Security Contracts

### Bluetooth Classic SPP (Default Firmware Image)
- Firmware (`Firmware_Templates/src/main.rs`) selects `TransportType::Bluetooth` (`Pinora Dev ESP32`, service `Pinora SPP`, RFCOMM SPP UUID `0x1101`).
- Uncommitted working-tree enhancements in `Firmware_Templates/src/core/transport/bluetooth.rs` additionally configure Classic BR/EDR Class of Device (`0x880510`), EIR payload (including manufacturer data `0x02E5` + `Pinora`), and SDP DIP record (`0x1200`). Windows's `bthspp.inf` still maps the paired SPP service to a virtual COM port labeled `Standard Serial over Bluetooth link (COMx)`.
- Desktop discovery: intersect `serialport::available_ports()` with Windows `Win32_SerialPort` PnP query (`PNPDeviceID -like 'BTHENUM\*' -and -notmatch '_LOCALMFG&0000\\'`) executed off-UI-thread with `CREATE_NO_WINDOW` and a 10-second post-fetch TTL cache.
- Opening SPP port: baud rate `115200` (ignored by Windows SPP), **no DTR/RTS reset pulse**. Starts protocol v2 `AuthBegin` handshake immediately once reader thread is listening, then sends `Rediscover`.

### Wi-Fi TCP Listener
- Desktop listens on `(bind_address, port)` (default `0.0.0.0`, port `pinora_protocol::wifi_config::DESKTOP_PORT = 7878`).
- ESP32 connects as TCP client and sends `PINORA-AUTH 1 <DEV_TOKEN>\n` within a strict 5-second overall deadline (`MAX_PENDING_AUTH = 4`).
- Desktop validates constant-time token match and replies `PINORA-AUTH OK\n` or `PINORA-AUTH REJECT\n`.
- Newly authenticated device replaces any previous Wi-Fi session cleanly. Desktop initiates protocol v2 `AuthBegin` handshake and emits `Connected` → `Rediscover`.

### USB Serial
- Opens selected COM port at chosen baud rate (`115200`, `230400`, `460800`, `921600`).
- Performs ESP32 DTR/RTS reset pulse (`DTR=false`, `RTS=true`, sleep 100 ms, `RTS=false`).
- Never runs radio HMAC handshake; **exclusive transport** permitted to send `SystemCommand::ProvisionKey {}` and `SystemCommand::ClearKey {}` and store incoming `AuthMessage::Key`.

### Key Persistence & Legacy Compatibility
- `UI_GPUI` stores paired device keys in `%APPDATA%\PinoraStudio\device-keys.json` (same JSON schema `{"devices":{"<12-hex-mac>":"<64-hex-key>"}}`, atomic `.json.tmp` write + rename, `0o600` on Unix, in-memory rollback on save error).
- On first startup, if `%APPDATA%\PinoraStudio\device-keys.json` does not exist and legacy `%APPDATA%\com.owner.ui\device-keys.json` exists, `UI_GPUI` performs a **read-only import** (copying into its own file without modifying or deleting the legacy Tauri file).
- Keys are **never** logged, printed in `Debug`, or displayed in UI widgets.

## 5. Active Firmware Hardware Configuration (Read-Only Reference)

From `Firmware_Templates/src/board/mod.rs`:
- `led1` (GPIO12, LEDC ch0), `led2` (GPIO14, LEDC ch1), `led3` (GPIO27, LEDC ch2)
- `lidar` composite (I²C0 SDA GPIO21 / SCL GPIO22, 100 kHz):
  - `servo_x` (PCA9685 C1, `parent_id = lidar.id`)
  - `servo_y` (PCA9685 C0, `parent_id = lidar.id`)
  - `rangefinder` (VL53L1X, `parent_id = lidar.id`)
- Other compiled firmware modules (`Button`, `Imu`, `RemoteReceiver`, `Rfid`, `StepperMotor`, `JoyStick`) exist in `Firmware_Templates/src/modules/` and `board/disabled_wiring.rs`; `UI_GPUI` supports all 9 desktop-facing module families.

## 6. Compatibility Validation Plan

1. **Golden wire fixture test (`UI_GPUI/tests/protocol_compat.rs`)**: Reads `../protocol/tests/golden/wire_format.txt` directly (all 120 entries) and verifies `UI_GPUI`'s classifier, command builder, auth link, log describer, and module state router handle every single golden line identically.
2. **Auth & framing negative tests**: Truncated JSON, invalid UTF-8, oversized >8 KiB lines (resynchronization), radio-link `AuthMessage::Key` rejection, reserved system command rejection, tampered MAC, replayed sequence numbers, protocol v0 (`protocol_version = 0`) firmware downgrade warning.
3. **Loopback Wi-Fi & simulated device tests**: End-to-end TCP listener test with mock `DeviceSession` verifying token handshake, mutual HMAC handshake, signed commands, peer replacement, and trickling timeout.
4. **Hardware verification limitation**: Physical ESP32 board is not connected during autonomous execution; on-device USB/Bluetooth/Wi-Fi validation is explicitly tracked as pending manual verification.
