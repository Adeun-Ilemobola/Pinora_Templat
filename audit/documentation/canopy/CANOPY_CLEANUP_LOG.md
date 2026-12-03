# Operation CANOPY — Cleanup & Disposable Artifact Log

- **Operation ID**: `CANOPY-2026-12-03`

## Disposable Outputs Created & Status

| Date | Path | Purpose | Status | Notes |
|---|---|---|---|---|
| 2026-12-03 | `test/build/canopy-baseline/` | Isolated `CARGO_TARGET_DIR` for Phase 0 `protocol` & `tests/firmware-host` baseline | Retained temporarily (git-ignored by `test/.gitignore`) | Will be cleaned at CANOPY 7 |
| 2026-12-03 | `test/build/canopy-baseline-tauri/` | Isolated `CARGO_TARGET_DIR` for Phase 0 legacy `UI/src-tauri` baseline check | Retained temporarily (git-ignored by `test/.gitignore`) | Will be cleaned at CANOPY 7 |
| 2026-12-03 | `test/build/canopy/` | Isolated `CARGO_TARGET_DIR` for `UI_GPUI/` incremental debug/test/clippy builds | Active (git-ignored by `test/.gitignore`) | Cleaned at CANOPY 7 |

No tracked or user-owned artifacts were modified or deleted during Phase 0.
