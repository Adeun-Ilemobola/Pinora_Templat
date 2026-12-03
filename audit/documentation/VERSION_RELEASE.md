# Version & Release Status — Operation MERIDIAN

- **Release Version**: `0.8.0-alpha` (unchanged across all first-party packages; `tests/hardware-probe` synchronized from `0.1.0` to `0.8.0-alpha` for consistency).
- **Protocol Wire Version**: `2` (`PROTOCOL_VERSION = 2`), wire contracts `C-01`, `C-06`, `C-07`, and `protocol/tests/golden/wire_format.txt` preserved 100% unchanged.
- **Git Actions**: Authorized by the maintainer on 2026-11-28 to consolidate `feat/lidar-image-x-stride` and Operation MERIDIAN onto `main`, eliminate all obsolete local and remote branches, remove the duplicate `upstream` remote, drop stale `stash@{0}`, remove leftover checkpoint refs, and sync `main` with `origin`. See [BRANCH_AUDIT.md](BRANCH_AUDIT.md).

---

# Version & Release Policy — Operation CANOPY (`UI_GPUI/`)

- **Authoritative First-Party Version**: `0.8.0-alpha` (matching `pinora.toml`, `protocol/Cargo.toml`, `UI/package.json`, `UI/src-tauri/Cargo.toml`, `Firmware_Templates/Cargo.toml`, and `tests/hardware-probe/Cargo.toml`).
- **Protocol Wire Version**: `2` (`pinora_protocol::PROTOCOL_VERSION = 2`), linked directly from `../protocol` with zero wire-format drift.
- **Release Policy**: **Verified local candidate only** (`release/0.8.0-alpha-gpui-rc.1/` planned at CANOPY 7 with `MANIFEST.sha256`, `BUILD_REPORT.md`, `TEST_REPORT.md`, `RELEASE_NOTES.md`, and `SOURCE_REVISION.txt`). No external publication, Git tag push, or deployment without separate user authorization.
- **Current Candidate Status**: Not yet created (Phase 0 complete).
