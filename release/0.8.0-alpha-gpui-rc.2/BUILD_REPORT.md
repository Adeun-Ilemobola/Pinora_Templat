# Build report for Pinora Studio 0.8.0-alpha-gpui-rc.2

Built on December 3, 2026 in Vancouver from `36e951a2ac81c235a83ebd0984bd1cf6f860597e` on `feature/ui-gpui-migration`. The native release profile uses optimization level 3, thin LTO, and one codegen unit. GPUI Kit 0.11.0, gpui-pre 0.3.14, and the shared Pinora Protocol v2 were resolved through the committed lockfile.

| Input or output | Verified value |
|---|---|
| Host and target | Windows 10.0.26300.0, x86_64-pc-windows-msvc |
| Toolchain | rustc 1.99.1 (58cf8f9c3), Cargo 1.99.1 (5f94df478), fxc.exe 10.0.28000.2705 |
| Local recipe tools | Just 1.58.0, PowerShell 7.6.9 |
| Git tar archive SHA-256 | `2e5f21f374433e6049a6254ac66df1ea71b80460c90300e89aeae01df31a5f9` |
| Native Cargo.lock SHA-256 | `760fac55d1c9d5115c01cfaad80b4581aff3a480bb8ce223f92fba60770db79c` |
| Executable | `artifacts/pinora-studio.exe`, 28,840,448 bytes |
| Executable SHA-256 | `282e3e7c23e1dc9c473f4dcaa5de2119c18b4527c91e6db2d52f4fcc7fa2e452` |

Use a fresh extraction directory and the matching Windows Rust and SDK tools. The archive contains the source and path dependencies used by this build. It excludes checkout-local edits and Wi-Fi configuration.

```powershell
git archive --format=tar --output=polish-source.tar 36e951a2ac81c235a83ebd0984bd1cf6f860597e
New-Item -ItemType Directory -Path polish-source
tar -xf polish-source.tar -C polish-source
Set-Location polish-source
cargo +stable build --manifest-path UI_GPUI/Cargo.toml --release --locked
```

The local release command ran again after the release tests. The executable from that build was smoke-tested and copied to this directory by hash. The manifest verifies the staged bytes. Repeating the commands elsewhere can produce a different Windows executable hash.
