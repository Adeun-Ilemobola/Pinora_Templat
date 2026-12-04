# Pinora Studio 0.8.0-alpha-gpui-rc.2

Local Windows x64 candidate prepared on December 3, 2026 after the native GPUI migration audit.

- The root Just workflow builds the ESP32 image, flashes the selected port, builds Pinora Studio, and launches the app. Compile-only, flash-only, run and test recipes are available separately.
- Dashboard, Logs, Settings and LiDAR adapt to smaller windows. Palette options and LiDAR expose visible keyboard focus.
- Transport cancellation, discovery, authentication and command dispatch respect the active connection. USB discovery verifies OS identity before offering or opening the port. Setting changes update connection defaults while preserving draft edits.
- Logs keep expanded-row state within retained history. Export writes a point-in-time snapshot in the background and picks a new name. Native startup propagates a failure exit code if a window cannot open.

Use `artifacts/pinora-studio.exe --simulate` for the local demo. For firmware commands and physical verification, see the [native README](../../UI_GPUI/README.md). Physical tests remain pending, and ESP32 Wi-Fi requires matching device and desktop configuration.
