# Operation CANOPY — Cleanup & Disposable Artifact Log

- **Operation ID**: `CANOPY-2026-12-03`
- **Final Cleanup Date**: `2026-12-03` (CANOPY 7)

## Disposable Outputs Created & Cleaned

| Date | Path | Purpose | Final Status | Reclaimed Space |
|---|---|---|---|---|
| 2026-12-03 | `test/build/canopy/` | Isolated `CARGO_TARGET_DIR` for `UI_GPUI/` debug, release, test, and Clippy builds | **Deleted (CANOPY 7)** | `16,697,322,622` bytes (`15,923.81 MiB`) |
| 2026-12-03 | `test/build/canopy-baseline/` | Isolated `CARGO_TARGET_DIR` for `protocol` & `tests/firmware-host` baseline + re-audit | **Deleted (CANOPY 7)** | `543,047,532` bytes (`517.89 MiB`) |
| 2026-12-03 | `test/build/canopy-baseline-tauri/` | Isolated `CARGO_TARGET_DIR` for Phase 0 legacy `UI/src-tauri` baseline check | **Deleted (CANOPY 7)** | `505,436,823` bytes (`482.02 MiB`) |
| 2026-12-03 | `test/runs/canopy-2026-12-03/windows-runtime-{stdout,stderr}.log` | Redundant split logs duplicated by `windows-runtime-smoke.log` | **Deleted (CANOPY 6)** | `545` bytes |
| **Total Reclaimed** | — | — | — | **`17,745,807,522` bytes (`16,923.72 MiB` / `16.53 GiB`)** |

## Preserved Evidence & Retained Artifacts

| Path | Status | Reason |
|---|---|---|
| `test/runs/canopy-2026-12-03/dashboard-live.png` | **Preserved & tracked in Git** | Live Windows Direct3D 11.1 graphical smoke screenshot (`1296×859`) |
| `test/runs/canopy-2026-12-03/SMOKE_SUMMARY.md` | **Preserved & tracked in Git** | Phase 6 graphical smoke & hardening summary |
| `test/runs/canopy-2026-12-03/windows-runtime-smoke.log` | **Preserved locally** (`*.log` git-ignored) | Raw Direct3D 11.1 / DirectWrite launch log |
| `test/build/ui-audit-2026-11-05/` | **Preserved untouched** | Pre-existing artifact from prior UI audit (`2026-11-05`) |
| `release/0.8.0-alpha-gpui-rc.1/` | **Preserved** (`artifacts/pinora-studio.exe` local-only via `release/.gitignore`; metadata & `MANIFEST.sha256` tracked in Git) | Verified local release candidate (`29,095,936` bytes, `5/5` SHA-256 verified) |

No tracked source files, historical audit records, protected paths (`UI/`, `Firmware_Templates/`, `protocol/`), or pre-existing uncommitted user files were modified or deleted during cleanup.
