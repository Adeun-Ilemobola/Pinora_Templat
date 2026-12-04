# Handoff — Operation POLISH (POLISH-2026-12-03)

Phases 0–7 are complete on `feature/ui-gpui-migration` (Phases 0–5 core hardening & RC.3 plus Phases 6–7 Native 3D LiDAR Point Map & Clear Scan extension). The [POLISH Git ledger](polish/GIT_CHECKPOINTS.md) records the verified checkpoints and fingerprints of the maintainer's starting changes, and [LIDAR_3D_POINT_MAP_DESIGN.md](polish/LIDAR_3D_POINT_MAP_DESIGN.md) documents the shared `RangeGrid -> {Heatmap, 3D Point Map}` architecture, spherical coordinate assumptions, ROI handoff, and Clear Scan stale-chunk policy. The local [RC.3 candidate](../../release/0.8.0-alpha-gpui-rc.3/RELEASE_NOTES.md) was built from archived commit `dd3b97e0220c2059eff41b3f61bf0895f84f74c4`; RC.2, CANOPY RC.1 and earlier audit records are retained.

| Task | Command |
|---|---|
| Launch native for development | `just ui` or `just run-ui` |
| Build explicitly | `just build-firmware`, `just build-ui`, or `just build-ui release` |
| Compile the full stack | `just build-all-only` |
| List flash candidates without opening them | `just doctor ports` |
| Build, flash the intended ESP32 and launch native | `just build-all COM3`, replacing COM3 with the target |
| Flash only | `just flash COM3` with monitor, or `just flash COM3 no-monitor` to exit after flashing |
| Verify | `just check-ui`, `just test-all`, and `just test-ui release` |
| Run the legacy app | `just legacy-ui-run` |

The [test report](polish/POLISH_TEST_REPORT.md) records `71/71` native tests per profile (debug and release), `0` Clippy warnings, `0` production hygiene hits, `16/16` mocked workflow cases, the 32,761-point 3D release benchmark (`0.20 ms/frame`), and live Windows Direct3D 11.1 visual captures under `test/runs/polish-3d-2026-12-04/` (Heatmap, 3D Point Map, orbited 3D perspective, and post-Clear-Scan state). To continue ISS-0046, identify the intended ESP32 and follow the [supervised bench checklist](../../UI_GPUI/README.md#hardware-verification-checklist-manual-bench-pass) for USB provisioning, outgoing paired Bluetooth Classic SPP, authenticated ESP32 LAN Wi-Fi and a physical LiDAR sweep across both Heatmap and 3D Point Map modes. Configure the desktop and device Wi-Fi settings consistently before that pass. The historical local Tauri cache concern is also in ISS-0046. The legacy lockfile work in ISS-0036 remains partial.

---

# Handoff — Completed Operation CANOPY (`CANOPY-2026-12-03`)

- **Operation ID**: `CANOPY-2026-12-03` (`AUTONOMOUS`, `AUDIT + CHANGE PLANNING`)
- **Overall Status**: **COMPLETE (Phases CANOPY 0–7 Executed, Verified, Committed & Pushed)**
- **Repository Root**: `c:\Dev\Pinora\Pinora_Templat`
- **Migration Branch**: `feature/ui-gpui-migration` (branched from `main` @ `b4911cee6fb36bb2b2806b9d0b4caa6def2ab93a`; remote `origin` synced)
- **Pre-existing Uncommitted User Work (Preserved Untouched — NEVER Staged)**:
  - `M Firmware_Templates/BLUETOOTH_TRANSPORT.md`
  - `M Firmware_Templates/sdkconfig.defaults`
  - `M Firmware_Templates/src/core/transport/bluetooth.rs`
  - `?? PINORA_GPUI_MIGRATION_MASTER_PROMPT.md`
- **Protected Read-Only Paths Verified Untouched**: `UI/`, `Firmware_Templates/`, `protocol/` (`git diff b4911cee..HEAD` = 0 lines)
- **Verified Local Release Candidate**: `release/0.8.0-alpha-gpui-rc.1/` (`pinora-studio.exe` `29,095,936` bytes, SHA-256 `b9daf9fc4c692e0c82f580957f636bbf52939d1e14ef72960593f73f219de03d`, `5/5` manifest hashes verified, staged RC smoke exit `0`; executable kept local via `release/.gitignore`, metadata & manifest tracked in Git; **NOT published, NOT tagged, NOT merged to `main`**)
- **Final Automated Verification**:
  - `UI_GPUI/` debug & release tests: **58/58 passed, 0 failed** (44 unit + 14 integration incl. 120 golden wire vectors, Wi-Fi loopback auth, 14-module simulated session, 100k bounded log rollover, headless GPUI Dashboard/Logs/LiDAR/hardening workflows)
  - Release LiDAR 32,761-cell sweep benchmark: **`31.07 ms` ingest / `0.11 ms` grid rebuild / `5.4×` quad reduction / `191 KiB` RAM**
  - `cargo fmt --check` (0 diffs), `cargo clippy --all-targets --locked -- -D warnings` (0 warnings), `0` production `.unwrap()`/`.expect()`/`#[allow]`/`unsafe`/`TODO` across `44` files (`14,583` lines)
  - `pinora-protocol` re-audit: **34/34 pass**; `tests/firmware-host` re-audit: **142/142 pass**
  - Live Windows Direct3D 11.1 graphical smoke: `test/runs/canopy-2026-12-03/dashboard-live.png` + `SMOKE_SUMMARY.md`
- **Remaining Manual / Maintainer Actions (Requires Physical Hardware or Explicit Authorization)**:
  1. **Physical ESP32 Hardware Bench Pass (`ISS-0046`)**: Follow the checklist in `UI_GPUI/README.md` with an attached ESP32 to verify live USB Serial provisioning (`ProvisionKey`/`ClearKey`), paired Bluetooth Classic SPP (`Pinora Dev ESP32`), live ESP32 Wi-Fi TCP (`PINORA-AUTH`), and a physical VL53L1X + pan/tilt servo LiDAR sweep.
  2. **Optional Host Cargo Cache Repair (`ISS-0046`)**: If running legacy `UI/src-tauri` Cargo tests locally, clear/re-download the corrupt `%USERPROFILE%\.cargo\registry\src\*\brotli-8.0.4` cache directory (does not affect `UI_GPUI/`).
  3. **Release Promotion / Merge Decision**: Review `feature/ui-gpui-migration` and `release/0.8.0-alpha-gpui-rc.1/` before authorizing any merge to `main`, Git tag, or external release publication.
- **Key Entry Points**:
  - [UI_GPUI/README.md](../../UI_GPUI/README.md) — Developer, build, test, maintenance & hardware bench guide
  - [release/0.8.0-alpha-gpui-rc.1/RELEASE_NOTES.md](../../release/0.8.0-alpha-gpui-rc.1/RELEASE_NOTES.md) — Local release candidate notes & manifest
  - [audit/README.md](../README.md) — Master control root & reconciled issue counts
  - [LEGACY_FEATURE_MATRIX.md](canopy/LEGACY_FEATURE_MATRIX.md) — Complete parity matrix (`FEAT-01`–`FEAT-21`)
  - [GIT_CHECKPOINTS.md](canopy/GIT_CHECKPOINTS.md) — Parent-phase commits & remote sync ledger

---

# Preserved Historical Handoff — Operation MERIDIAN

Operation MERIDIAN (`MERIDIAN 0`–`MERIDIAN 5`) is **complete** with **40 of 41** tracked issues verified and **1 partially fixed** (`ISS-0036`, online lockfile prune only). All automated host builds, linters, formatters, ESP32 cross-compilation (`cargo +esp-1.93 check --frozen`), and 391 automated tests pass with zero warnings.

## Recommended Maintainer Follow-Ups (Outside Autonomous / Offline Scope)

1. **Review & Commit Working Tree**:
   - Inspect `git status` and `git diff` on `feat/lidar-image-x-stride`.
   - Commit the MERIDIAN changes (kept uncommitted per operational boundary).
2. **Online Dependency Prune (`ISS-0036` remainder)**:
   - When online, remove unused packages whose code/runtime usage has already been eliminated:
     - `UI/package.json`: `@phosphor-icons/react`, `@hugeicons/core-free-icons`, `@hugeicons/react`, `@radix-ui/react-slider`, `@tauri-apps/plugin-opener`, and unused `@fontsource-variable/*` fonts (`ibm-plex-sans`, `raleway`, `space-grotesk`), then run `cd UI && bun install` to refresh `UI/bun.lock`.
     - `UI/src-tauri/Cargo.toml`: remove `tauri-plugin-opener = "2"` (already removed from `lib.rs` and `capabilities/default.json`) and run `cargo +stable update --manifest-path UI/src-tauri/Cargo.toml` to refresh `UI/src-tauri/Cargo.lock`.
3. **On-Hardware Verification**:
   - Flash the updated `Firmware_Templates` image to an ESP32 and run `just hw-test <usb-port> <bluetooth-port>` plus a supervised bench check of the active LiDAR (`board/mod.rs`) pan/tilt servos and VL53L1X rangefinder.
4. **Desktop WebView Smoke Check**:
   - Run `cd UI && bun run tauri dev` and visually confirm light/dark theme toggle from `system` default, `SidebarFooter` / `DeviceSecurityCard` contrast, `ModuleCard` lookup names, LED slider keyboard focus labels, sidebar collapse persistence across reload, and LiDAR canvas rendering.
