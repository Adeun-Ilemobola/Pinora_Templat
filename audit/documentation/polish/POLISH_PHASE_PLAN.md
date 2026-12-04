# POLISH phased engineering plan

| Phase | Work and primary issues | Acceptance and rollback |
|---|---|---|
| 0 | Baseline, provenance, review depth and priority. REQ-P001 | Audit-only diff, current dependency and upstream evidence, protected fingerprints, baseline test/visual results and explicit gaps. Revert the documentation checkpoint to remove the new record set. |
| 1 | Native recipes, guarded ESP32 workflow, CI and guides. ISS-0047 | Dry-run, fake external programs for ordering/selection/failures, real UI build and firmware compile where feasible, host test paths free of flash. Revert the workflow commit. |
| 2 | Shell, page headers, content sizing, focus, resize and theme review. ISS-0048 | Inspect before/after screenshots and automated render/navigation across minimum, default and wider sizes. Revert affected visual hunks independently. |
| 3 | Session generation, transport preferences, logs export and module/LiDAR regression. ISS-0049–ISS-0051 | Deterministic stale transition/command tests, in-memory GPUI interaction, local Wi-Fi loopback, no hardware writes. Revert targeted changes with their regressions. |
| 4 | Bounded view state, fail-visible native smoke, and coordinated COM discovery. ISS-0052–ISS-0054 | Targeted lifecycle/rollover tests, equivalent LiDAR benchmark, strict Clippy and runtime result. Revert isolated changes. |
| 5 | Independent re-audit, bench handoff and eligible local RC. REQ-P009 and ISS-0055–ISS-0057 | Verify USB connection identity, CI mock process status, the firmware-host lint regression and compact navigation. Run the full host/native matrix and native Windows smoke, then check protected hashes, remote receipts, and candidate reproducibility. |

Finish each applicable technical gate before its checkpoint. Stage reviewed files by path and verify the remote branch after a normal fast-forward push. Record externally blocked checks explicitly. Phase 2 visual work shall use code paths disjoint from the maintainer's two modified LiDAR files in this checkout. If a correctness repair must touch those files, isolate it through an authorized clean source path or defer the overlapping part and document the boundary.
