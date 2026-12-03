# Pinora Studio (`UI_GPUI/`)

Native Rust desktop application for Pinora ESP32 hardware, built with **GPUI Kit (`0.11.0`)** and linked directly to the shared **`pinora-protocol`** crate (`../protocol`).

> **Status**: Active Operation CANOPY migration (see [audit/README.md](../audit/README.md)). Legacy `UI/` remains preserved in place.

## Prerequisites (Windows)

- Rust stable toolchain (`rustc 1.99+`, `x86_64-pc-windows-msvc`) with `rustfmt` and `clippy`.
- Windows 10/11 with DirectX graphics support for live GUI runs.
- Optional: Paired ESP32 running `Firmware_Templates` (`Pinora Dev ESP32` / `Pinora SPP`, Wi-Fi TCP, or USB CP210x serial).

## Build, Run, and Test

All commands run from the repository root (or inside `UI_GPUI/` without `--manifest-path`):

```powershell
# Check formatting
cargo fmt --manifest-path UI_GPUI/Cargo.toml -- --check

# Type-check all targets
cargo check --manifest-path UI_GPUI/Cargo.toml --all-targets

# Run unit & headless GPUI UI integration tests
cargo test --manifest-path UI_GPUI/Cargo.toml

# Run Clippy with warnings denied
cargo clippy --manifest-path UI_GPUI/Cargo.toml --all-targets -- -D warnings

# Launch Pinora Studio natively
cargo run --manifest-path UI_GPUI/Cargo.toml

# Optimized release build
cargo build --manifest-path UI_GPUI/Cargo.toml --release --locked
```

*(Note: `protocol/build.rs` automatically falls back to `protocol/src/wifi_config.example.rs` if the git-ignored local `protocol/src/wifi_config.rs` is absent.)*

## Architecture & Developer Guide

See [CANOPY_ARCHITECTURE.md](../audit/documentation/canopy/CANOPY_ARCHITECTURE.md) and [GPUI_API_REFERENCES.md](../audit/documentation/canopy/GPUI_API_REFERENCES.md). This README will expand through Phases 2–7 with concrete code walkthroughs from the completed application.
