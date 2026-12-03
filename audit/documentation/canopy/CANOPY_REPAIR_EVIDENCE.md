# Operation CANOPY — Issue & Requirement Traceability Ledger

- **Operation ID**: `CANOPY-2026-12-03`

## CANOPY Issue-to-Verification Matrix (`ISS-0042`–`ISS-0046`)

| Issue ID | Severity | Baseline Observation | Assigned Phase | Changed Files | Verification Check & Result | Status |
|---|---|---|---|---|---|---|
| `ISS-0042` | Medium | Legacy `UI/` duplicates wire protocol in TS Zod + JSON-over-IPC + 9 fragmented Zustand stores | CANOPY 3–4 | *(pending Phase 3)* | *(pending)* | Planned |
| `ISS-0043` | Medium | Windows Classic SPP virtual COM ports require off-UI PnP `BTHENUM\*` discovery; firmware adds BR/EDR identity metadata | CANOPY 3–4 | *(pending Phase 3)* | *(pending)* | Planned |
| `ISS-0044` | Medium | Legacy theme/sidebar in browser storage; paired keys in `%APPDATA%\com.owner.ui\device-keys.json` | CANOPY 2–3 | *(pending Phase 2–3)* | *(pending)* | Planned |
| `ISS-0045` | Medium | Missing Settings/multi-palette UI, paired-device management, Wi-Fi bind field, Servo pivot limits, Stepper `MoveToOrigin`, `parent_id` LiDAR child discovery | CANOPY 2, 4, 5 | *(pending Phase 2–5)* | *(pending)* | Planned |
| `ISS-0046` | Low | Host Cargo cache `brotli-8.0.4` corrupt (blocks legacy Tauri test) & no physical ESP32 attached | Tracked (Env Limitation) | N/A | Documented in `CANOPY_TEST_REPORT.md` | Open (Env Limitation) |
