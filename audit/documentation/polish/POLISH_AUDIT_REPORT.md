# POLISH 0 independent baseline

Operation POLISH-2026-12-03 reviews the native Windows app and developer tooling delivered by CANOPY. The checkout started at cdf3ca74c6ff6b14a6a86a4885f967b7bc5c8941 on feature/ui-gpui-migration. The local upstream and an independent GitHub ref lookup agreed. The CANOPY range from b4911cee6fb36bb2b2806b9d0b4caa6def2ab93a has no tracked changes under UI, Firmware_Templates or protocol.

The Phase 0 review found that root desktop recipes and CI still target Tauri, a canceled backend connection can race a newer session, Settings transport defaults are captured once by Dashboard, log export can replace a previous export, and the smoke timer can yield exit 0 after window creation fails. The Logs and Settings layout uses fixed content sizes that leave space unused or crowd narrower viewports. Detailed evidence and confidence are in the issue register and coverage map.

The manifest, lockfile, Windows-target Cargo metadata and registry source resolve GPUI Kit 0.11.0, gpui-pre 0.3.14, GPUI Base 0.11.0, GPUI Component 0.11.0 and GPUI Kit Assets 0.11.0. CANOPY's 0.12.0 references describe an earlier attempted stack recorded in DEC-C09. No dependency upgrade is planned from this discrepancy. The CANOPY Phase 7 receipt is reconciled in the historical checkpoint ledger.

The three firmware edits, two LiDAR edits, original migration prompt and audit archive were already present when POLISH started. Their initial hashes are recorded in the checkpoint ledger. The LiDAR edits add a home action and a simulated regression. Exclude them from POLISH checkpoints and attribute any test result from this worktree accordingly.

The previous physical bench and legacy Cargo cache limitation remain tracked by ISS-0046. ISS-0036 stays deferred for the legacy lockfiles. Detailed test outcomes and remaining checks are in the [test report](POLISH_TEST_REPORT.md) and [visual review](UI_VISUAL_REVIEW.md).

## Final disposition

Phases 0–5 verified ISS-0047 through ISS-0057 in their recorded scopes. The repairs cover root workflow orchestration, responsive native layouts, connection identity and cancellation, settings synchronization, log export, bounded row expansion, startup status, discovery ordering, USB identity validation, and a hosted firmware-host lint failure. The [canonical register](../ISSUE_REGISTER.md) has 57 issues, 55 verified, one partial and one open.

Final committed-source tests passed with 64 native cases per profile, 34 protocol cases, and 151 firmware-host cases. The full replay counted 151 firmware-host cases in both the source archive and the working tree, correcting the earlier POLISH tally of 142. Historical CANOPY records retain their original results. GPUI Kit stayed at 0.11.0 with gpui-pre 0.3.14.

The [local RC.3 build](../../../release/0.8.0-alpha-gpui-rc.3/BUILD_REPORT.md) follows a real Windows recheck that exposed a clipped card in compact navigation. The protected committed trees are identical to the CANOPY baseline. The original changes remain in the checkout and are excluded from the candidate image. Physical validation and the local legacy Cargo cache limitation remain in ISS-0046, and the legacy lockfile work remains partial in ISS-0036.
