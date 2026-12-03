# Build Report — Pinora Studio `0.8.0-alpha-gpui-rc.1`

- **Build Date**: `2026-12-03`
- **Source Revision**: `ec42248ba061fa1af1b9ffc1de08d43fdccb5103` (`feature/ui-gpui-migration`)
- **Host Platform**: Windows (`x86_64-pc-windows-msvc`)
- **Compiler**: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1 (5f94df478 2026-08-27)`
- **Manifest**: `UI_GPUI/Cargo.toml` (`pinora-studio = "0.8.0-alpha"`, Rust edition `2024`, locked `UI_GPUI/Cargo.lock`)
- **Release Profile**: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`
- **Primary Frameworks**: `gpui-kit = "0.11.0"` (`gpui-pre =0.3.14`), `pinora-protocol` (`../protocol`, `features = ["auth"]`, `PROTOCOL_VERSION = 2`)

## Reproducible Build Commands

```powershell
$env:CARGO_TARGET_DIR = "C:\Dev\Pinora\Pinora_Templat\test\build\canopy"
cargo fmt --manifest-path UI_GPUI/Cargo.toml -- --check
cargo clippy --manifest-path UI_GPUI/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path UI_GPUI/Cargo.toml --release --locked
```

## Build Output & Quality Metrics

| Metric | Measured Value |
|---|---|
| Build Exit Code | `0` |
| Clippy Warnings (`--all-targets --locked -- -D warnings`) | **`0`** |
| Rustfmt Diffs (`--check`) | **`0`** |
| First-Party Rust Source (`UI_GPUI/src/`) | `44` files / `14,583` lines |
| Integration Test Source (`UI_GPUI/tests/`) | `6` files / `1,123` lines |
| Production `.unwrap()` / `.expect()` / `#[allow(...)]` / `unsafe` / `TODO` | **`0` / `0` / `0` / `0` / `0`** |
| Release Executable (`artifacts/pinora-studio.exe`) | `29,095,936` bytes (`27.75 MiB`) |
| Executable SHA-256 | `b9daf9fc4c692e0c82f580957f636bbf52939d1e14ef72960593f73f219de03d` |
| Version Authority Sync (`0.8.0-alpha`) | Verified identical across all 7 manifests (`pinora.toml`, `protocol`, `UI`, `UI/src-tauri`, `Firmware_Templates`, `tests/hardware-probe`, `UI_GPUI`) |
| Protected Paths Diff (`UI/`, `Firmware_Templates/`, `protocol/`) | `0` lines changed vs base `b4911cee6fb36bb2b2806b9d0b4caa6def2ab93a` |
