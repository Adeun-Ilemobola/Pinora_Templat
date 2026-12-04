# Test report for Pinora Studio 0.8.0-alpha-gpui-rc.2

| Check | Result |
|---|---|
| Native format, locked check, strict Clippy, debug and release builds | Passed from archived source |
| Native debug and release tests | 64 passed per profile, 49 unit and 15 integration |
| Protocol and firmware-host tests | 34 and 151 passed respectively |
| ESP32 workflow tests | 17 mocked scenarios passed, process exit 0 |
| ESP32 compilation | Release build and partition validation passed during the workflow phase. The final firmware compile check passed. |
| Staged release startup | Timed simulation initialized Direct3D 11.1 on the Windows host and exited 0. Malformed timer exited 1. |

Authenticated Wi-Fi TCP, peer replacement, module controls, and LiDAR math and rendering were exercised with local loopback, simulation, and tests. Windows visual evidence includes Dashboard, Logs, Settings, and a simulated LiDAR scan. The archival release build used the example Wi-Fi configuration.

Physical ESP32 flashing, USB provisioning, paired Bluetooth Classic SPP, ESP32 LAN Wi-Fi and a live LiDAR sweep are pending. Follow the [supervised bench checklist](../../UI_GPUI/README.md#hardware-verification-checklist-manual-bench-pass). Build details and the complete host matrix are in the [POLISH test report](../../audit/documentation/polish/POLISH_TEST_REPORT.md).
