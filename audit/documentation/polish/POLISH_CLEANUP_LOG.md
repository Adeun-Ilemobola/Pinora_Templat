# Cleanup and retained artifacts

- Keep Phase 0 test targets under test/build/polish-* for incremental validation.
- Keep reviewed screenshots under test/runs/polish-2026-12-03. Screenshots containing host port or paired-device identifiers are excluded from shared evidence.
- Keep the working tree's pre-existing files, CANOPY RC.1 and the original CANOPY and MERIDIAN audit records.
- No files or caches removed in Phase 0.

## Final disposition

- Retained ignored POLISH Cargo targets, archived source, local logs and the two smoke staging directories under test/build. These hold the test provenance and keep incremental builds useful.
- Tracked the reviewed visual captures and the RC.2 and RC.3 metadata. The release ignore rule covers both local executables.
- The seven original checkout fingerprints and the prior RC.1 release remain recoverable in place. No developer caches or earlier audit records were removed.

## Phase 7 cleanup (`2026-12-04`)

- Removed disposable isolated Cargo target directory `test/build/polish-3d`, reclaiming `14,833,001,362` bytes (`13.81 GiB` / `14,145.9 MiB`).
- Retained reviewed live Direct3D 11.1 visual captures and smoke summary under `test/runs/polish-3d-2026-12-04/` (`01-lidar-heatmap-populated.png`, `02-lidar-3d-point-map.png`, `03-lidar-3d-orbited.png`, `04-lidar-3d-after-clear.png`, `SMOKE_SUMMARY.md`). No host port or paired-device identifiers appear in these simulated captures.
- Preserved all pre-existing dirty user files (`Firmware_Templates/{BLUETOOTH_TRANSPORT.md,sdkconfig.defaults,src/core/transport/bluetooth.rs}`, `PINORA_GPUI_MIGRATION_MASTER_PROMPT.md`, `audit.zip`) completely untouched.
