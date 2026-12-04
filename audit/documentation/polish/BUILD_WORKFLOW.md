# Developer workflow baseline and design

The existing default lists recipes. dev, ui, ui-release, build-ui, check-ui and test-ui invoke UI or its Tauri/Bun toolchain. build-all compiles the protocol, legacy UI and firmware. check-all and test are hardware-free. CI has protocol, firmware-host and legacy Desktop jobs and no native Windows job. The in-repository CI has no build-all caller.

The existing flash recipe runs cargo +esp-1.93 espflash flash --release --monitor from Firmware_Templates. Cargo selects xtensa-esp32-espidf, ldproxy, build-std and ESP-IDF v5.5.3 through the protected configuration. C:/t is the established Windows target cache and CARGO_TARGET_DIR is its documented override. The flash tool supports explicit --port selection and the same image helper with or without --monitor. Determine bootloader/partition sourcing from the installed version's CLI and upstream implementation before choosing an invocation. Maintain C-10/C-17 and ISS-0014.

Phase 1 will give build-all the requested explicit flash-and-run contract and provide build-all-only for existing compilation callers. Auto-select only a uniquely identified supported USB device. Require an explicit USB COM port for generic bridges or ambiguous discovery. Stop on preflight, build, flash or launch failure. Tests will stub tools and device inventory. No physical flashing is authorized for verification.

References: [Just manual](https://just.systems/man/en/), [Cargo external tools](https://doc.rust-lang.org/cargo/reference/external-tools.html), [ESPFlash 4.6.0](https://github.com/esp-rs/espflash/tree/v4.6.0), [Compatibility contracts](../../../docs/audits/architecture/compatibility-contracts.md).
