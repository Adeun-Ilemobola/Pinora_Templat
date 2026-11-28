# Repository Branch & Ref Audit — 2026-11-28

This document records every branch, remote, stash, and non-standard ref present in `Pinora_Templat` prior to the 2026-11-28 repository consolidation, so historical context and commit hashes remain preserved on `main` after obsolete branches are removed.

## Consolidation Policy

- **`main`** is the single source of truth for the repository (`0.8.0-alpha`, including the LiDAR image wiring commits `d5290a9` / `f596941` and Operation MERIDIAN remediation).
- Short-lived feature, phase, fix, and superseded rescue/migration branches are removed once merged or superseded.
- Future major migrations will be created on dedicated branches as needed.

## Complete Branch Inventory (Pre-Cleanup)

| Branch | Tip Commit | Date | Location | Relationship to `main` (`8c88c59`) | Unique Docs / Content | Disposition |
|---|---|---|---|---|---|---|
| `main` | `8c88c59` | 2026-11-05 | Local + `origin` | Baseline default branch | Current source of truth | **Kept & fast-forwarded** to include `feat/lidar-image-x-stride` + Operation MERIDIAN |
| `feat/lidar-image-x-stride` | `f596941` | 2026-11-28 | Local only | Strictly ahead (+2 commits: `d5290a9`, `f596941`) | Active LiDAR wiring, UI telemetry/sidebar updates, plus Operation MERIDIAN working tree | **Fast-forwarded into `main`**, then deleted |
| `phase-0/structural-reorganization` | `a2204b3` | 2026-10-31 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-1a/host-test-harness` | `ee600d6` | 2026-10-31 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-1b/command-safety` | `3578e79` | 2026-10-31 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-1c/trust-boundaries` | `e85b282` | 2026-10-31 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-1d/actuator-safety` | `daa3022` | 2026-10-31 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-2a/protocol-v1` | `b7dfe3a` | 2026-11-01 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-2b/transport-auth` | `3bf9e4c` | 2026-11-02 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-2c/runtime-sensors` | `a6c38af` | 2026-11-02 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-2d/desktop` | `c84ea0e` | 2026-11-02 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-2e/reproducible-builds` | `08bfeec` | 2026-11-02 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `phase-3a/cleanup` | `cf61f79` | 2026-11-02 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `fix/lidar-scan-position` | `ca8eede` | 2026-11-05 | Local only | Merged ancestor of `main` | Already on `main` | **Deleted locally** |
| `fix/floating-state` | `8cde3ae` | 2026-11-05 | Local only | Merged ancestor of `main` | Audit docs already in `docs/audits/` on `main` | **Deleted locally** |
| `feat/electrobun-architecture` | `31b5702` | 2026-08-18 | Local + `origin` + `upstream` | Merged ancestor of `main` (via PR #1 `2a6c2a6`) | Historical Electrobun transport scaffold; no unique docs beyond old `README.md`/`UI_Templates/README.md` | **Deleted locally & on `origin`** |
| `migration/slint-ui-protocol-workspace` | `2173c9b` | 2026-09-11 | Local + `origin` | Merged ancestor of `main` | Historical Slint UI migration commit; no unique docs beyond old `README.md`/`UI/README.md` | **Deleted locally & on `origin`** |
| `rescue/broken-main` | `1c93779` | 2026-09-11 | Local + `origin` | Unmerged (1 commit: *"Replace old UI and migrate project architecture"*) | Superseded initial Tauri/React UI replacement (later surpassed on `main`); no unique docs | **Deleted locally & on `origin`** |

## Other Cleaned Remotes, Stashes & Refs

- **Duplicate remote `upstream`** (`git@github.com:Adeun-Ilemobola/Pinora_Templat.git`): Pointed to the same repository as `origin` (`https://github.com/Adeun-Ilemobola/Pinora_Templat.git`) with stale refs from `2026-08-18` (`2a6c2a6`). **Removed**.
- **`stash@{0}`** (`e2a2d19`, *"On migration/slint-ui-protocol-workspace: main"*): Stale Sep 11 stash deleting 72 legacy Slint `.slint`/Rust UI files already removed from `main`. **Dropped**.
- **`refs/codex/turn-diffs/checkpoints/4240698d28fd2fbcb87bdd66e43031fa/0d70d6939cf3089e88260d7b7a99c341/1793923936015/ea70a2cd-1b26-41c5-a426-9927e15f52af`** (`2af7ae4`): Leftover automated checkpoint ref. **Deleted**.
