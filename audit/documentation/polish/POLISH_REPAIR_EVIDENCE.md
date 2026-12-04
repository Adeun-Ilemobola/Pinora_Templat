# Repair evidence

Phase 0 changed audit records and collected baseline evidence. Verification is organized by [issue](../ISSUE_REGISTER.md), [requirement](POLISH_REQUIREMENTS.md) and [test](POLISH_TEST_REPORT.md). Subsequent entries will link exact implementation, regression, visual evidence where applicable and disposition.

## Phase 1

ISS-0047 is verified for the host and mocked orchestration paths. The root justfile and scripts/pinora-esp32.ps1 add native workflows, separate compile-only runs from hardware writes and reuse the actual ESP-IDF image components. The Windows CI native job retains the legacy job and exercises native format, check, Clippy, tests and compilation plus the 17-case mock script. The physical flash path remains for the supervised ISS-0046 bench.
