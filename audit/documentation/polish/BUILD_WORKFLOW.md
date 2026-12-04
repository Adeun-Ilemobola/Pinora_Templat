# Developer workflow baseline and design

The existing default lists recipes. dev, ui, ui-release, build-ui, check-ui and test-ui invoke UI or its Tauri/Bun toolchain. build-all compiles the protocol, legacy UI and firmware. check-all and test are hardware-free. CI has protocol, firmware-host and legacy Desktop jobs and no native Windows job. The in-repository CI has no build-all caller.

The existing flash recipe runs cargo +esp-1.93 espflash flash --release --monitor from Firmware_Templates. Cargo selects xtensa-esp32-espidf, ldproxy, build-std and ESP-IDF v5.5.3 through the protected configuration. C:/t is the established Windows target cache and CARGO_TARGET_DIR is its documented override. The flash tool supports explicit --port selection and the same image helper with or without --monitor. Determine bootloader/partition sourcing from the installed version's CLI and upstream implementation before choosing an invocation. Maintain C-10/C-17 and ISS-0014.

Phase 1 gives build-all the explicit flash-and-run contract and provides build-all-only for compilation callers. Default commands, checks and test recipes are free of hardware writes. The legacy aliases and recipes are listed separately in the root guide.

The [ESPFlash 4.6.0 Cargo extension source](https://raw.githubusercontent.com/esp-rs/espflash/v4.6.0/cargo-espflash/src/main.rs) calls connect before build. Its build parser finds the ESP-IDF artifacts under the esp-idf-sys build-script output. POLISH uses Cargo JSON artifacts to get the executable and both original ESP-IDF files, then hands them to espflash with an explicit port. This keeps the firmware build ahead of all serial I/O, retains the generated image layout, preserves standalone monitoring and releases the port before the composite opens the desktop. Just passes arguments as environment values, and the script passes them as separate native arguments.

Windows PnP discovery lists present USB serial COM ports. Auto-selection requires one positively identified ESP32. Generic USB bridges require an explicit port. The selected instance is checked again after compilation to catch COM-number reuse. The CLI checks the detected chip before writing.

The test script substitutes ESPFlash, Cargo, Just and the PnP inventory. Real verification includes Cargo builds, validated image artifacts, partition-table parsing, doctor and a timed desktop run. Phase 1 had no physical flash.

References: [Just manual](https://just.systems/man/en/), [Cargo external tools](https://doc.rust-lang.org/cargo/reference/external-tools.html), [ESPFlash 4.6.0](https://github.com/esp-rs/espflash/tree/v4.6.0), [Compatibility contracts](../../../docs/audits/architecture/compatibility-contracts.md).
