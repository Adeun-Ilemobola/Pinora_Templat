# Repair evidence

Phase 0 changed audit records and collected baseline evidence. Verification is organized by [issue](../ISSUE_REGISTER.md), [requirement](POLISH_REQUIREMENTS.md) and [test](POLISH_TEST_REPORT.md). Subsequent entries will link exact implementation, regression, visual evidence where applicable and disposition.

## Phase 1

ISS-0047 is verified for the host and mocked orchestration paths. The root justfile and scripts/pinora-esp32.ps1 add native workflows, separate compile-only runs from hardware writes and reuse the actual ESP-IDF image components. The Windows CI native job retains the legacy job and exercises native format, check, Clippy, tests and compilation plus the 17-case mock script. The physical flash path remains for the supervised ISS-0046 bench.

## Phases 2–3

| Issue | Repair and evidence |
|---|---|
| ISS-0048 | Responsive shell, accessible palette buttons, adaptive Logs and square LiDAR viewport. [Windows captures and headless geometry](UI_VISUAL_REVIEW.md). |
| ISS-0049 | Generation and peer checks before transport I/O. Deterministic stale worker test and a mutually authenticated TCP loopback replacement test. |
| ISS-0050 | Settings updates refresh the retained Dashboard inputs while preserving edited drafts. Headless native controls verify the visible baud value and live port validation. |
| ISS-0051 | Point-in-time export snapshot with encoding and writing off the foreground. Unique-file regression checks exact content retention and destination errors. |

## Phase 4

| Issue | Repair and evidence |
|---|---|
| ISS-0052 | Log retention advances a receipt boundary. A regression verifies that successive bounds evict only expired IDs and clear resets all expansion state. |
| ISS-0053 | Windows main returns failure until window creation succeeds. Timed simulation succeeds and malformed smoke configuration exits 1. The failure branch was reviewed against the resolved Windows GPUI run loop. |
| ISS-0054 | One refresh publishes both inventories and any errors. A failed SPP scan clears its stale list and leaves successful USB results intact in the headless test. |

## Phase 5 re-audit fixes

- ISS-0055 closes the USB-versus-SPP classification gap at both discovery and the USB open boundary. The committed-source suite exercises synthetic USB, Bluetooth and unclassified COM records. Physical validation remains under ISS-0046.
- ISS-0047 received a final test-runner correction. The workflow mock returns process exit 0 after all expected success and failure cases pass, and an unexpected assertion still fails the process.
- ISS-0056 removed a redundant Copy clone in the host authentication test fixture. Strict firmware-host Clippy and eight focused auth-gate tests verified the correction.
- ISS-0057 removes the expanded connection card from compact navigation. The existing headless navigation regression verifies collapse and re-expansion. The global status bar continues to carry connection details.
