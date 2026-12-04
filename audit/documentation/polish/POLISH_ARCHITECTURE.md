# Native architecture reviewed for POLISH

The Windows entry point initializes GPUI Kit, creates a single Entity<AppState> and opens a Root hosting AppShell. AppShell retains Dashboard, Logs and LiDAR entities and renders Settings from shared application state. Dashboard retains transport controls and per-module widgets. Theme application updates GPUI Kit's semantic theme and reacts to the OS appearance in System mode. Settings and device keys have distinct stores.

AppState owns connection status, transport selection for the active session, registry, typed auth state, logs, console and a FIFO outbound queue. SessionManager owns a mutex-protected active transport and shared key store. Serial and SPP share the USB/COM worker with distinct reset/auth rules. Wi-Fi has a listener and one accepted peer. MockTransport uses the same typed protocol and supports deterministic scenarios. Workers emit generation-tagged events. The foreground drain batches work and coalesces notifications. Baseline manager side effects still require a generation check before selecting or installing a transport.

The direct local protocol crate (auth feature) supplies framing, message types and HMAC. The canvas consumes typed LiDAR telemetry through the registry and keeps independent interaction and range-grid state. The UI build stays on the host toolchain, while firmware runs from Firmware_Templates with its ESP target, pinned IDF dependencies, ldproxy and short configured target path.

Sources: [GPUI Kit 0.11 documentation](https://gpui-kit.com/versions/v0.11.0/docs/), [CANOPY protocol map](../canopy/PROTOCOL_INTEGRATION.md), [CANOPY LiDAR design](../canopy/LIDAR_VISUALIZATION.md).
