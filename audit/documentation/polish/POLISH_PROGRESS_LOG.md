# POLISH progress

## 2026-12-03 — Phase 0

- Confirmed the expected migration branch and upstream at CANOPY Phase 7. Recorded baseline trees and SHA-256 of the seven pre-existing changes.
- Resolved version discrepancy with Windows-target Cargo metadata and Cargo.lock. Read CANOPY architecture, feature parity, protocol, theme, LiDAR, test and handoff records as historical evidence.
- Inspected the legacy developer entry points and the active ESP-IDF toolchain and runner. Traced shell, transport, state, LiDAR and log flows, with review depth by module in the coverage map.
- Ran locked build/test diagnostics and opened the hashed CANOPY binary for a native visual baseline. Recorded sandbox loopback failures separately from product findings.
- Assigned scoped repairs and follow-up verification across Phases 1–5. No product source was edited in this phase.

## 2026-12-03 — Phase 1

- Implemented native and legacy recipe groups, separate compile-only and flash-and-run workflows, a no-I/O prerequisite check and a native Windows CI job.
- Verified actual ESP-IDF artifacts and mirrored cargo-espflash's artifact selection while moving serial open after the firmware build. Validated no-device, multi-device, Bluetooth exclusion, re-enumeration, failure propagation and command order with mocks.
- Verified the firmware and native builds and a timed native launch. The pre-existing work hashes matched before checkpoint staging. See the test report for host and mock scope.
