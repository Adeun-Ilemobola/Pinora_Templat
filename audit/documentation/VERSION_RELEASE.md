# Version & Release Status — Operation MERIDIAN

## Operation POLISH release status

Source authority is 0.8.0-alpha in `pinora.toml` and `UI_GPUI/Cargo.toml`, with protocol wire version 2. The final local [POLISH RC.3 build](../../release/0.8.0-alpha-gpui-rc.3/BUILD_REPORT.md) uses source `dd3b97e0220c2059eff41b3f61bf0895f84f74c4`. Its Windows x64 executable is 28,840,448 bytes with SHA-256 `292ab0a939453bf73a0e5dea400d0b91175cf6555dd522242a8d7dc67d33aadb`. All five manifest entries, startup, compact navigation and a simulated LiDAR scan were verified. The executable stays local and the candidate metadata is versioned on the migration branch. Physical verification remains pending. CANOPY RC.1 and POLISH RC.2 are retained.

## Historical MERIDIAN release status

- **Release Version**: `0.8.0-alpha` (unchanged across all first-party packages; `tests/hardware-probe` synchronized from `0.1.0` to `0.8.0-alpha` for consistency).
- **Protocol Wire Version**: `2` (`PROTOCOL_VERSION = 2`), wire contracts `C-01`, `C-06`, `C-07`, and `protocol/tests/golden/wire_format.txt` preserved 100% unchanged.
- **Git Actions**: Authorized by the maintainer on 2026-11-28 to consolidate `feat/lidar-image-x-stride` and Operation MERIDIAN onto `main`, eliminate all obsolete local and remote branches, remove the duplicate `upstream` remote, drop stale `stash@{0}`, remove leftover checkpoint refs, and sync `main` with `origin`. See [BRANCH_AUDIT.md](BRANCH_AUDIT.md).

---

# Version & Release Policy — Operation CANOPY (`UI_GPUI/`)

- **Authoritative First-Party Version**: `0.8.0-alpha` (matching `pinora.toml`, `protocol/Cargo.toml`, `UI/package.json`, `UI/src-tauri/Cargo.toml`, `Firmware_Templates/Cargo.toml`, and `tests/hardware-probe/Cargo.toml`).
- **Protocol Wire Version**: `2` (`pinora_protocol::PROTOCOL_VERSION = 2`), linked directly from `../protocol` with zero wire-format drift.
- **Release Policy**: **Verified local candidate only** (`release/0.8.0-alpha-gpui-rc.1/` planned at CANOPY 7 with `MANIFEST.sha256`, `BUILD_REPORT.md`, `TEST_REPORT.md`, `RELEASE_NOTES.md`, and `SOURCE_REVISION.txt`). No external publication, Git tag push, or deployment without separate user authorization.
- **Current Candidate Status**: **Verified local candidate assembled (`release/0.8.0-alpha-gpui-rc.1/`)** on `2026-12-03` from `feature/ui-gpui-migration` @ `ec42248ba061fa1af1b9ffc1de08d43fdccb5103` (`pinora-studio.exe` `29,095,936` bytes, SHA-256 `b9daf9fc4c692e0c82f580957f636bbf52939d1e14ef72960593f73f219de03d`, `5/5` manifest hashes verified, `58/58` release tests passed, staged RC binary smoke exit `0`). Executable is retained locally on disk and excluded from Git via `release/.gitignore`; metadata and checksums are tracked in Git. **Not published, not tagged, not merged to `main`.**
