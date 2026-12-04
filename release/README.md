# Release Workspace

Versioned local release candidates and their immutable evidence live here.

## Active Local Candidates

- **`0.8.0-alpha-gpui-rc.1/`** — Operation CANOPY (`CANOPY-2026-12-03`) verified local Windows release candidate for native Pinora Studio (`UI_GPUI/`, `pinora-studio 0.8.0-alpha`).
  - Contains `RELEASE_NOTES.md`, `BUILD_REPORT.md`, `TEST_REPORT.md`, `SOURCE_REVISION.txt`, and `MANIFEST.sha256` (all tracked in Git).
  - The built executable `artifacts/pinora-studio.exe` (`29,095,936` bytes, SHA-256 verified in `MANIFEST.sha256`) is retained locally on disk and excluded from Git via `release/.gitignore`.
  - **Release status**: Local verified candidate only — NOT published, NOT tagged, NOT merged to `main`.
- [0.8.0-alpha-gpui-rc.2](0.8.0-alpha-gpui-rc.2/RELEASE_NOTES.md) is the local POLISH Windows candidate. Git tracks the reports, source provenance and checksums. The 28,840,448-byte executable is stored locally and its checksum is in the manifest. Physical bench verification is pending.
- [0.8.0-alpha-gpui-rc.3](0.8.0-alpha-gpui-rc.3/RELEASE_NOTES.md) is the final local POLISH Windows candidate, with the compact navigation repair. RC.1 and RC.2 retain their original artifacts and evidence.

## Historical Note

Prior operations (UI Audit `2026-11-05` and Operation MERIDIAN `2026-11-28`) produced no release candidates or binaries.
