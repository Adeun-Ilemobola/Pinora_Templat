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
