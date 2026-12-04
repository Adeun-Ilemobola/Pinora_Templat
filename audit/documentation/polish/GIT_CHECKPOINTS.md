# POLISH Git checkpoints

Operation POLISH-2026-12-03 started on feature/ui-gpui-migration with HEAD and upstream cdf3ca74c6ff6b14a6a86a4885f967b7bc5c8941. origin fetch and push are https://github.com/Adeun-Ilemobola/Pinora_Templat.git. The sandbox DNS request failed. A permitted host git ls-remote independently verified the exact migration ref at that SHA. No staged changes existed at startup.

| Protected path | Starting HEAD tree |
|---|---|
| Firmware_Templates | 69b89e2e73631d493b41d17d83c0b2b64dc39ae3 |
| UI | 239e6408cfc311559bdb0610f8d0be20a59d63b7 |
| protocol | 8d07dbee70e1b0839729ba716eb23a5a3fef3bbf |

| Starting status | File | SHA-256 |
|---|---|---|
| Modified | Firmware_Templates/BLUETOOTH_TRANSPORT.md | 132FDC72251D4A295254E6E1623B120F14049C5BFAFC61A1D984DF1A09220FFC |
| Modified | Firmware_Templates/sdkconfig.defaults | DF993B10FDC4B37D42FBF796C680B07904C3670A341F88C02947CB57FCED8E4F |
| Modified | Firmware_Templates/src/core/transport/bluetooth.rs | FE13BAB375F01BDBACAC8541F31C7C990AE350077912A39D5E124E164BBDF3C4 |
| Modified | UI_GPUI/src/pages/lidar.rs | 16F3666275740E79D9F30A67DDB988C1BD526706EB9BDE6BBEC51EB72436684E |
| Modified | UI_GPUI/tests/lidar_viz_and_bench.rs | BB6429B7203EF065EE3BF12032EEB8BB2AD3721AA7258EB5593C4B38F27E61DB |
| Untracked | PINORA_GPUI_MIGRATION_MASTER_PROMPT.md | 2B1864CCD015654031C9335B4FD54AFACA77609704038314F12CC768FCC60E88 |
| Untracked | audit.zip | 2E5B76DD6C0A6E6A592E320B0172B33F30B1256E48B6C3B7369863A937FCF950 |

| Phase | Commit | Remote verification |
|---|---|---|
| 0 | 682973a31bb103d3ba37b814329289a66c1a5097 | GitHub push succeeded and git ls-remote returned this exact SHA on the migration ref. |
| 1 | 57b169984efed87dadd1e44bcf12cf43e8c7b1ac | GitHub push succeeded and git ls-remote returned this exact SHA on the migration ref. |
| 2 | fda06e334961d2b0a07bf5ba874b44b5f14fbf41 | GitHub push succeeded and git ls-remote returned this exact SHA on the migration ref. |
| 3 | 8b89b90bf708a57a252b05c26fd43337890711b7 | GitHub push succeeded and git ls-remote returned this exact SHA on the migration ref. |
| 4 | 8fc1143ec6d577869794f30a6b3dd044e57f234a | GitHub push succeeded and git ls-remote returned this exact SHA on the migration ref. |
| 5 source | 36e951a2ac81c235a83ebd0984bd1cf6f860597e | GitHub push succeeded and git ls-remote matched. RC.2 uses the archive of this commit. |
| 5 RC.2 delivery | cecd452635870b52d15b68f1209e31e89abbd7c3 | GitHub push succeeded and git ls-remote matched. Includes the firmware-host test-only lint fix. |
| 5 RC.3 source | dd3b97e0220c2059eff41b3f61bf0895f84f74c4 | Pushed in the verified RC.3 delivery. The compact navigation repair and regression are in this archived build source. |
| 5 RC.3 delivery | 89eb5934ede3b4ef116b0f68d74591571dd2298c | GitHub push succeeded and git ls-remote returned the exact SHA on the migration ref. |
| Arch / Homing baseline | 0eede923f304b2a4d2aa749a794765989a97dd3f | Pushed to `origin/feature/ui-gpui-migration`: LiDAR Home sensors (`0°, 0°`) + modular `Service` / `ModuleHandler` / `AppCommand` refactor. |
| 6 (3D Point Map & Clear Scan) | 8e7ffaaac0e12a69ba1423adc8df05df77fc2da8 | Native 3D `PointCloud` + `PointMapViewport`, shared `RangeGrid`, `LidarVisualizationMode`, ROI auto-handoff, `AppCommand::ClearLidarScan`, and `LIDAR_3D_POINT_MAP_DESIGN.md`. Zero edits to `protocol/`, `Firmware_Templates/`, `UI/`, or `Cargo.lock`. |
| 7 (Verification, visuals & docs) | Delivered in follow-up Phase 7 commit | `71/71` debug & release tests, `0` Clippy warnings, `0` prod hygiene hits, `16/16` workflow tests, 32,761-point 3D release benchmark (`0.20 ms/frame`), live Windows Direct3D 11.1 visual captures (`test/runs/polish-3d-2026-12-04/`), `13.81 GiB` build cleanup, and reconciled POLISH documentation. |

[GitHub Actions run 25](https://github.com/Adeun-Ilemobola/Pinora_Templat/actions/runs/47270137272) passed all three jobs on the RC.2 delivery checkpoint. It verified native GPUI, legacy Tauri, and the protocol/firmware-host suite and strict Clippy after the test-only correction.

[GitHub Actions run 26](https://github.com/Adeun-Ilemobola/Pinora_Templat/actions/runs/47271740972) passed all three jobs on the RC.3 delivery checkpoint. The committed protected trees, all seven initial file fingerprints, and all five manifest entries for each of RC.1, RC.2 and RC.3 verified.
