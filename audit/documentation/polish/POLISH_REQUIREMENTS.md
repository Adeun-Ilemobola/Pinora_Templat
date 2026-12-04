# POLISH requirements

| ID | Outcome | Regression links | Gate |
|---|---|---|---|
| REQ-P001 | Record actual branch, dependencies, coverage and protected hashes | REQ-C001–C004 | Phase 0 evidence and remote receipt |
| REQ-P002 | Root native build, run, check and test commands with profiles | FEAT-01–21 | Phase 1 command tests and actual native compile |
| REQ-P003 | Explicit ESP32 flash and launch workflow with port validation and preserved ESP-IDF artifacts | C-10, C-17, ISS-0014 | Phase 1 orchestration tests and hardware-free firmware build |
| REQ-P004 | Hardware-free CI and independently callable legacy recipes | REQ-C017–C020 | Phase 1 recipe and workflow checks |
| REQ-P005 | Responsive GPUI pages, legible semantic colors, stable focus and layout | FEAT-01–04, 18–21 | Phase 2 before/after evidence at feasible sizes and palette checks |
| REQ-P006 | Transport selection, auth, session lifetime and user feedback follow active state | FEAT-05–10 | Phase 3 deterministic regression, simulated and Wi-Fi loopback |
| REQ-P007 | Module controls, settings persistence, Logs, console and LiDAR remain usable | FEAT-11–21 | Phase 3 offline regression and explicit hardware disposition |
| REQ-P008 | Retained state and render, event and storage costs remain bounded | REQ-C010, C015–C017 | Phase 4 representative workload comparison and strict Clippy |
| REQ-P009 | Final re-audit, version and protected-path verification, local candidate if eligible | REQ-C018–C020 | Phase 5 full suite, Windows smoke and GitHub checkpoint |

## Acceptance evidence

| Requirements | Result |
|---|---|
| REQ-P001 | Recorded the verified CANOPY starting SHA, locked dependency resolution, protected tree hashes and original file fingerprints. |
| REQ-P002–P004 | Exercised normal native commands, parsed the built ESP32 image's partition table, passed 17 mocked workflow cases, and verified the legacy and native CI paths. |
| REQ-P005 | Verified real Windows captures and headless viewport, theme, keyboard and scaling coverage. |
| REQ-P006–P007 | Verified settings, authentication, generation and peer ownership, module controls, export and LiDAR under loopback, simulation and targeted tests. Physical ESP32 and LiDAR remain in ISS-0046. |
| REQ-P008 | Verified history eviction and event draining in the code and tests. The 32,761-cell LiDAR benchmark retained its previous memory and run count. |
| REQ-P009 | Passed the final host test matrix, staged RC.2 startup and checksum checks. Git evidence is recorded in the checkpoint ledger. |

See the [test report](POLISH_TEST_REPORT.md), [workflow](BUILD_WORKFLOW.md), [repair evidence](POLISH_REPAIR_EVIDENCE.md) and [checkpoint ledger](GIT_CHECKPOINTS.md).
