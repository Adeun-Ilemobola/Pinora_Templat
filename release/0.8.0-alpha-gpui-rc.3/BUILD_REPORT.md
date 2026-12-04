# Build report for Pinora Studio 0.8.0-alpha-gpui-rc.3

Built on December 3, 2026 in Vancouver from `dd3b97e0220c2059eff41b3f61bf0895f84f74c4` on `feature/ui-gpui-migration`. The Windows release profile uses optimization level 3, thin LTO and one codegen unit.

| Input | Verified value |
|---|---|
| Host and target | Windows 10.0.26300.0, x86_64-pc-windows-msvc |
| Toolchain | rustc 1.99.1 (58cf8f9c3), Cargo 1.99.1 (5f94df478), fxc.exe 10.0.28000.2705 |
| Recipe tools | Just 1.58.0, PowerShell 7.6.9 |
| Resolved native dependencies | GPUI Kit 0.11.0, gpui-pre 0.3.14, Pinora Protocol v2 |
| Git tar archive SHA-256 | `12cc699394185afd16c2db8edae96814de3fd1741588c7a6f11fdb383700080e` |
| Native Cargo.lock SHA-256 | `760fac55d1c9d5115c01cfaad80b4581aff3a480bb8ce223f92fba60770db79c` |
| Executable | `artifacts/pinora-studio.exe`, 28,840,448 bytes |
| Executable SHA-256 | `292ab0a939453bf73a0e5dea400d0b91175cf6555dd522242a8d7dc67d33aadb` |

Extract the source archive to a fresh directory on Windows and use the matching Rust and SDK tools. The archive includes the committed path dependencies and example Wi-Fi configuration.

```powershell
git archive --format=tar --output=polish-source.tar dd3b97e0220c2059eff41b3f61bf0895f84f74c4
New-Item -ItemType Directory -Path polish-source
tar -xf polish-source.tar -C polish-source
Set-Location polish-source
cargo +stable build --manifest-path UI_GPUI/Cargo.toml --release --locked
```

The [manifest](MANIFEST.sha256) covers the smoke-tested executable and four metadata files. A rebuild can produce a different Windows executable hash.
