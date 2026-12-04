# Test report for Pinora Studio 0.8.0-alpha-gpui-rc.3

| Command or check | Result |
|---|---|
| `just check-ui` and `just build-ui` | Archived-source format, locked check, strict Clippy and debug build passed. |
| `just test-all` | 64 native, 34 protocol and 151 firmware-host tests passed from archived source. |
| `just test-ui release` and `just build-ui release` | 64 native tests passed, then the production executable linked successfully. |
| `pwsh -NoProfile -File tests/workflow/esp32-workflow.Tests.ps1` | 17 mocked cases passed, exit 0. |
| Staged release startup | Timed simulation initialized Direct3D 11.1 and exited 0. A malformed timer exited 1. |
| Staged release interaction | Connected to the simulator, switched between expanded and compact navigation, and rendered all 247 samples from the simulated LiDAR scan. In compact mode the bottom status bar showed the active connection. |

The firmware release build, partition parser and final cross-check passed earlier in POLISH. The Windows app and ESP32 LAN Wi-Fi require corresponding local configuration to use the physical link. No ESP32 was flashed. Physical USB provisioning, paired Bluetooth Classic SPP, authenticated ESP32 LAN Wi-Fi and the live LiDAR sweep are pending in ISS-0046.

See the [complete test matrix](../../audit/documentation/polish/POLISH_TEST_REPORT.md) and [supervised hardware bench checklist](../../UI_GPUI/README.md#hardware-verification-checklist-manual-bench-pass).
