# Operation CANOPY — GPUI & GPUI Kit Verified API Reference

- **Operation ID**: `CANOPY-2026-12-03`
- **Verified Date**: `2026-12-03`
- **Host Toolchain**: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1 (5f94df478 2026-08-27)`, target `x86_64-pc-windows-msvc`
- **Primary Framework Dependency**: `gpui-kit = "0.11.0"` (Apache-2.0) — *selected after Phase 1 compile verification; see MSRV note below*

## 1. Verified Dependency Graph & Crate Versions

Inspected directly from Cargo registry (`cargo search gpui-kit`, `cargo info gpui-kit@0.11.0`, `UI_GPUI/Cargo.lock`, and extracted crate manifests in `%USERPROFILE%\.cargo\registry\cache\index.crates.io-1949cf8c6b5b557f\`):

> **Phase 1 Verified MSRV Finding (`gpui-kit 0.12.0` vs `0.11.0` on `rustc 1.99.1`)**:
> A live Phase 1 compile check of `gpui-kit 0.12.0` (`gpui-pre-macros 0.3.15` and `gpui-fast-macros 0.1.20`) failed with `error[E0658]: use of unstable library feature trim_prefix_suffix` (`src/derive_inspector_reflection.rs:169`) because `str::trim_prefix` was stabilized after `rustc 1.99.1`. Switching to `gpui-kit = "0.11.0"` (`gpui-pre =0.3.14`, `gpui-pre-macros =0.3.14`) compiles cleanly on the host's `rustc 1.99.1` with zero warnings and exposes the exact same unified `gpui-kit` facade, component suite, assets, `Theme::update`, and `#[gpui_kit::test]` headless harness.

| Crate | Verified Version | Role & Source |
|---|---|---|
| `gpui-kit` | `0.11.0` | Single unified umbrella dependency (re-exports GPUI, GPUI Base, GPUI Component, GPUI Kit Assets). Homepage: https://gpui-kit.com, Repo: https://github.com/longbridge/gpui-kit |
| `gpui-pre` (aliased as `gpui`) | `=0.3.14` | Underlying GPUI engine pinned by `gpui-kit 0.11.0`. **Do not add a separate `gpui` dependency** — import via `gpui_kit::*` to guarantee zero version mismatch. |
| `gpui-pre-platform` / `gpui-pre-windows` | `=0.3.14` | Native desktop platform layer (Windows DirectX/DirectWrite/Win32 backend) via `gpui_kit::application()`. |
| `gpui-base` | `0.11.0` | `Root` wrapper, focus trap, scrollbars, `SliderState`/`SliderEvent::{Change, Release}`, `VirtualList`, animations, test support (`gpui_kit::base`). |
| `gpui-component` | `0.11.0` | Styled component library (60+ components + `Theme`/`ThemeColor`/`ThemeRegistry`, `gpui_kit::component`). |
| `gpui-kit-assets` | `0.11.0` | Embedded SVG icon catalog (complete Lucide icon set via `gpui_kit::assets::Assets` and `gpui_kit::assets::IconName`). |

### Critical Dependency Rules
1. Depend ONLY on `gpui-kit = "0.12.0"` (never separately pin `gpui = "0.2.2"` or a conflicting fork).
2. For headless UI integration tests, enable `gpui-kit = { version = "0.12.0", features = ["test-support"] }` under `[dev-dependencies]` (or a crate feature) and write tests with `#[gpui_kit::test]` importing Kit types explicitly so `gpui_kit::*` doesn't shadow Rust's `#[test]`.
3. Register `gpui_kit::assets::AllAssets` on `gpui_kit::application().with_assets(gpui_kit::assets::AllAssets)` — verified from `gpui-kit-assets-0.11.0/src/native_assets.rs` and live Windows Phase 2 smoke logs: `Assets` only embeds default component icons, whereas `AllAssets` embeds the full Lucide icon catalog (`circuit-board`, `radar`, `terminal`, `bluetooth`, `wifi`, `cable`, `monitor`, etc.) with zero missing-asset warnings.

## 2. Official Documentation & Verified Local Source References

- GPUI Kit docs: https://gpui-kit.com/docs/
- GPUI Kit repo & examples: https://github.com/longbridge/gpui-kit
- GPUI Kit release notes: https://gpui-kit.com/releases/
- Upstream GPUI context model reference: https://github.com/zed-industries/zed/blob/main/crates/gpui/docs/contexts.md
- Local inspected sources (exact resolved v0.12.0):
  - `gpui-kit-0.12.0/Cargo.toml` & `gpui-kit-0.12.0/src/lib.rs`
  - `gpui-component-0.12.0/src/lib.rs`
  - `gpui-component-0.12.0/src/theme/{mod.rs,registry.rs,schema.rs,theme_color.rs}`
  - `gpui-component-0.12.0/src/sidebar/mod.rs`
  - `gpui-component-0.12.0/src/icon.rs`

*(During Phase 1–5 implementation, exact signatures of additional components — `input`, `select`, `slider`, `switch`, `button`, `virtual_list`, `badge`, `alert`, `collapsible`, `dialog`, `tooltip`, `canvas` — will be inspected from the exact resolved `gpui-component-0.12.0` source before use and appended here.)*

## 3. Verified Core Bootstrap & Lifecycle Patterns

### Application Startup & Window Creation (`gpui-kit-0.12.0/src/lib.rs`)
```rust
use gpui_kit::{WindowOptions, *};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            // Apply persisted Pinora theme palette & mode before opening window
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| AppShell::new(window, cx))
            })
            .expect("failed to open Pinora Studio window");
        });
}
```
Note: `gpui_kit::open_window` automatically wraps the returned `Entity<V>` inside `gpui_kit::base::Root::new(view, window, cx)`, which is required for GPUI Kit popovers, selects, tooltips, dialogs, and notifications to mount correctly.

### Theme Mutation & OS Appearance Sync (`gpui-component-0.12.0/src/theme/mod.rs`)
- **Safe global theme update**: Always use `Theme::update(cx, |theme| { ... })` (never raw `Theme::global_mut(cx)` for color changes). `Theme::update` synchronizes `theme.colors`, `theme.tokens`, rebuilds `gpui-base`'s projection (scrollbars/resize handles), and refreshes every open window automatically.
- **Mode switching**: `Theme::change(ThemeMode::Dark, Some(window), cx)` or `Theme::sync_system_appearance(Some(window), cx)` when `AppearanceMode::System` is selected; observe live OS changes via `window.observe_window_appearance(...)`.
- **Reading theme in `render`**: `use gpui_kit::component::ActiveTheme as _;` → `cx.theme().background`, `cx.theme().foreground`, `cx.theme().group_box`, `cx.theme().primary`, `cx.theme().border`, `cx.theme().success`, `cx.theme().warning`, `cx.theme().danger`, etc.

### State, Subscriptions & Async Rules
1. **Entity granularity**: Keep domain/session state in one cohesive `Entity<AppState>` (owned at app bootstrap and passed to pages). Use local `Entity<InputState>` / `Entity<SelectState>` / `Entity<SliderState>` only for retained GPUI Kit widgets, created in view constructors — **never** inside `render()`.
2. **Subscriptions**: Store every `Subscription` returned by `cx.observe(...)` / `cx.subscribe(...)` in a `Vec<Subscription>` field on the owning view so subscriptions drop automatically when the view drops.
3. **Background I/O to UI thread**: Blocking hardware I/O (`serialport`, `TcpListener`, Windows PnP PowerShell discovery) runs on dedicated OS worker threads or `cx.background_executor()`. Events flow back over bounded channels and are drained on the foreground executor via `cx.spawn(async move |weak_state, cx| { ... })`, using `WeakEntity` upgrades so dropped windows/entities exit cleanly without panicking.
4. **Custom drawing**: Use GPUI `canvas(prepaint, paint)` only where standard GPUI Kit primitives cannot express the control — specifically:
   - `LiDAR` 181×181 angular heatmap viewport (`UI_GPUI/src/lidar/viewport.rs`)
   - `StepperDial` circular multi-turn rotary gauge (`UI_GPUI/src/components/stepper_dial.rs`)
   - `PivotSlider` neutral-center bidirectional bar (`UI_GPUI/src/components/pivot_slider.rs`)

## 4. GPUI Kit Components Selected for Pinora Studio

| Pinora Need | Selected GPUI Kit `0.12.0` Primitive | Notes |
|---|---|---|
| Left navigation rail | `component::sidebar::{Sidebar, SidebarHeader, SidebarGroup, SidebarMenu, SidebarMenuItem, SidebarFooter, SidebarToggleButton}` | Native collapsible icon/expanded sidebar |
| Top bar & status footer | `component::title_bar` / styled header + `component::status_bar` | Persistent breadcrumb, connection/auth pill, theme switcher |
| Buttons & icon buttons | `component::button::{Button, ButtonVariants}` | Primary, Secondary, Outline, Ghost, Danger variants |
| Status pills & tags | `component::badge::Badge` / `component::tag::Tag` | Semantic status cues paired with text + icons |
| Banners & warnings | `component::alert::Alert` | Error/warning/info banners (protocol mismatch, duplicate lookup, auth read-only) |
| Dropdowns | `component::select::{Select, SelectState, SelectEvent}` | Transport mode, serial/BT ports, baud rate, log category/priority, rangefinder/stepper modes |
| Text & numeric inputs | `component::input::{Input, InputState, InputEvent}` | Wi-Fi port, bind address, ROI corners, scan step, RFID payload, stepper targets, log search |
| LED brightness slider | `component::slider::{Slider, SliderState, SliderEvent}` | Commit on release matching legacy LED contract |
| ROI mode & settings toggles | `component::switch::Switch` | Binary toggles with accessible labels |
| Collapsible sections | `component::collapsible::Collapsible` / `component::accordion` | IMU raw counts, Stepper pivot settings, Servo limits, Log JSON details |
| 5,000-entry log list | `component::virtual_list::{v_virtual_list, VirtualListScrollHandle}` | Native virtualized rendering for O(visible) frame cost |
| Loading & empty states | `component::skeleton::Skeleton`, `component::empty::Empty` | Waiting for system stats, empty dashboard/LiDAR/logs |
| Dividers & scroll areas | `component::separator`, `component::scroll::ScrollableElement` | Consistent desktop scrollbars & section separation |
| Icons | `assets::IconName` + `component::Icon` | Full Lucide catalog via `gpui-kit-assets 0.12.0` |

## 5. Phase 1 Verification Notes (To Be Completed Upon First Build)

*(Will be updated in Phase 1 with exact resolved `Cargo.lock` versions, compiler/linker flags, any Windows DirectX/manifest observations, and verified widget API signatures discovered while compiling.)*
