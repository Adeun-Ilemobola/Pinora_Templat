# Pinora Studio `0.8.0-alpha-gpui-rc.1` — Release Notes

- **Operation**: Operation CANOPY (`CANOPY-2026-12-03`)
- **Date**: `2026-12-03`
- **Status**: **Verified Local Release Candidate** (Windows `x86_64-pc-windows-msvc`; NOT published, NOT tagged, NOT merged to `main`)
- **Application Path**: `UI_GPUI/` (original React/Tauri `UI/` preserved completely unmodified)

## Highlights

1. **100% Native Rust + GPUI Kit Desktop Architecture**:
   - Built on `gpui-kit = "0.11.0"` with Direct3D 11.1 rendering (`29.1 MB` standalone native binary, zero WebView2 / Node / Bun / Tauri runtime dependencies).
   - Links directly in-process to `pinora-protocol = { path = "../protocol", features = ["auth"] }` (protocol wire version `2`), removing legacy TypeScript Zod schemas and JSON-over-IPC serialization layers.
2. **Application Shell & Two-Axis Multi-Theme Design System**:
   - Persistent collapsible `Sidebar` (`Pinora.`), header breadcrumb & quick theme controls, live `StatusBar`, and keyboard shortcuts (`Ctrl+1..4`, `Ctrl+,`, `Ctrl+B`, `Ctrl+Shift+T`).
   - `System` (live Windows OS appearance sync), `Light`, and `Dark` modes × **5 selectable color palettes** (**Pinora Sage** default, **Canopy Moss**, **Slate Blueprint**, **Amber Lab**, **Cobalt Telemetry**) applied live without restart and persisted atomically to `%APPDATA%\PinoraStudio\settings.json`.
3. **Complete Native Transports & Protocol v2 Authentication**:
   - **USB Serial** (baud selection, DTR/RTS reset pulse, 8 KiB `LineFramer`, USB-only `ProvisionKey` / `ClearKey`).
   - **Bluetooth Classic SPP** (off-UI Windows `CREATE_NO_WINDOW` PnP `BTHENUM\*` outgoing port discovery with 10 s `TtlCache`, no reset pulse, firmware identity guidance, protocol v2 HMAC handshake).
   - **Wi-Fi TCP Listener** (configurable port + optional bind address, `PINORA-AUTH 1 <DEV_TOKEN>` 5 s deadline, max 4 pending peers, peer replacement, mutual HMAC).
   - **Opt-In Simulated ESP32 Mode** (unambiguously badged `Simulated`, running real `DeviceSession` + `LineFramer` across all 9 desktop module families and chunked LiDAR sweeps).
   - Atomic paired-device key persistence (`%APPDATA%\PinoraStudio\device-keys.json`) with read-only first-run import from legacy `%APPDATA%\com.owner.ui\device-keys.json` and paired-device Forget management in Settings & Device Security.
4. **Full Feature Parity & Targeted Improvements**:
   - **Dashboard**: Transport card, ESP32 Statistics card (version mismatch + duplicate lookup alerts + 6 memory/flash tiles), Device Security card, and all 8 Dashboard module families (`LED`, `Servo` with native `PivotSlider` + pivot limits, `Button`, `IMU`, `Rangefinder`, `Remote Receiver`, `RFID`, `Stepper` with multi-turn `StepperDial` + `Move to 0°` + `Move to origin` + pivot/mode settings).
   - **Native GPU LiDAR Workspace**: 181×181 angular range heatmap (`pivot = 90 - grid`, 40-band cyan→violet HSL color scale, `0 mm` validity, `Hover > ROI > Range > Empty` precedence), horizontal scanline run compression (`5.4×` GPU quad reduction, `0.11 ms` release grid rebuild, `191 KiB` fixed memory), zoom `1×..4×`, Shift/middle-drag pan, `Reset view`, 2-corner ROI selection, keyboard nav, `parent_id`-first child resolution with `PartialLidarNotice`, dual X/Y child servo sliders, and VL53L1X rangefinder telemetry.
   - **Virtualized Logs & Device Console**: 5,000-entry bounded `v_virtual_list` Protocol Traffic viewer (category/priority/search filters, expandable pretty JSON, native JSON file export) + dedicated 2,000-entry **Device Console** sub-tab for non-protocol firmware lines.

## Known Limitations (Disclosed)

- **Physical ESP32 Hardware Bench Verification Pending (`ISS-0046`)**: Automated host tests (`58/58`), loopback Wi-Fi TCP auth tests, 120 golden protocol wire vectors, simulated 14-module sessions, and live Windows Direct3D 11.1 graphical runs passed; physical USB Serial, Bluetooth Classic SPP (`Pinora Dev ESP32`), Wi-Fi ESP32, and physical LiDAR sweeps require attached hardware (manual bench checklist in `UI_GPUI/README.md`).
- **Legacy Tauri Host Cache (`ISS-0046`)**: Host Cargo cache corruption in `brotli-8.0.4` affects only legacy `UI/src-tauri` baseline builds and does not affect `UI_GPUI/`.
