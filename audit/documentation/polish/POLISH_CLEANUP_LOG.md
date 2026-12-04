# Cleanup and retained artifacts

- Keep Phase 0 test targets under test/build/polish-* for incremental validation.
- Keep reviewed screenshots under test/runs/polish-2026-12-03. Screenshots containing host port or paired-device identifiers are excluded from shared evidence.
- Keep the working tree's pre-existing files, CANOPY RC.1 and the original CANOPY and MERIDIAN audit records.
- No files or caches removed in Phase 0.

## Final disposition

- Retained ignored POLISH Cargo targets, archived source, local logs and the two smoke staging directories under test/build. These hold the test provenance and keep incremental builds useful.
- Tracked the reviewed visual captures and the RC.2 and RC.3 metadata. The release ignore rule covers both local executables.
- The seven original checkout fingerprints and the prior RC.1 release remain recoverable in place. No developer caches or earlier audit records were removed.
