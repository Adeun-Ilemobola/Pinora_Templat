# Operation CANOPY — Simplification & Architecture Improvement Plan

- **Operation ID**: `CANOPY-2026-12-03`
- **Scope**: Structural simplifications achieved by migrating from `UI/` (React + Tauri) to `UI_GPUI/` (native Rust GPUI) — `UI/` itself remains preserved untouched.

## Ranked Complexity Hotspots Eliminated in `UI_GPUI/`

### 1. Dual Wire Schema & JSON-Over-IPC Bridge (`ISS-0042` — Highest Value)
- **Legacy Implementation**: `UI/src-tauri/src/{commands.rs,events.rs,line_classifier.rs}` + `UI/src/lib/{IncomingCommand.ts,protocol/*.ts,Modules/*/schema.ts}` + `UI/src/lib/store/transport.ts`.
  - Inbound line: COM/TCP bytes → Rust `serde_json::from_str::<ProtocolMessage>` (discarded!) → forwarded as raw JSON string over Tauri `espState` IPC → JS `JSON.parse()` → Zod `ProtocolMessageSchema.safeParse()` → Zustand action.
  - Outbound command: JS object → Zod `IncomingCommandSchema.safeParse()` → `JSON.stringify()` → Tauri `invoke("send_data")` → Rust `serde_json::from_str::<IncomingCommand>` → `encode_line()`.
- **Why Problematic**: Every wire change required maintaining matching Rust + TypeScript Zod schemas by hand, paid 2× parse + 2× serialize per message, and required fragile stringly-typed IPC contracts (`C-06`, `C-07`).
- **Native GPUI Shape**:
  - Inbound: `LineFramer` → single `serde_json::from_slice::<ProtocolMessage>` → typed `TransportEvent::Protocol(ProtocolMessage)` → `AppState`.
  - Outbound: typed `IncomingCommand` → `AuthLink::prepare_outgoing(&IncomingCommand)` → `encode_line()` → writer.
- **Benefits**: Zero duplicate wire definitions, zero JSON IPC round-trips, compile-time exhaustiveness across all `ModuleEvent` & `ModuleCommand` variants.
- **Phase & Verification**: CANOPY 3; verified against all 120 lines of `protocol/tests/golden/wire_format.txt`.

### 2. Fragmented Store Hierarchy (`ISS-0042`)
- **Legacy Implementation**: `UI/src/lib/Modulefront.ts` (4 Zustand slices) + 9 separate vanilla `createStore` factories (`UI/src/lib/Modules/*/store.ts`) + React `useStore` adapters + `Registered*View` wrappers.
- **Why Problematic**: Indirection through 9 separate store factories, string-keyed `Object.entries(data.event)[0]` dynamic dispatch, and unsafe `as StoreApi<...>` casts across every module view.
- **Native GPUI Shape**: Single `Entity<AppState>` owning a strongly typed `ModuleRegistry` (`Vec<ModuleEntry>` preserving insertion order, with a concrete `enum ModuleState { Led(LedState), Servo(ServoState), ... }`). Exhaustive Rust `match` routes events directly to their typed variant with zero casts.
- **Benefits**: Obvious single owner, zero runtime type mismatches, trivial unit testing without GPUI or DOM mocks.
- **Phase & Verification**: CANOPY 3–4; unit tests for all 9 families + rediscovery & duplicate lookup preservation.

### 3. Hardcoded LiDAR Child Resolution & Offscreen DOM Canvas Glue (`ISS-0045`)
- **Legacy Implementation**: `UI/src/page/LidarPage.tsx` hardcodes `servoX_id="servo_x"`, `servoY_id="servo_y"`, `range_id="rangefinder"`; `UI/src/lib/Modules/lidar/view.tsx` requires a DOM `MutationObserver` to watch CSS variables plus an offscreen HTML `<canvas>` bitmap cache to work around 32,761 DOM 2D canvas `fillRect` calls.
- **Native GPUI Shape**: Resolve LiDAR children primarily via `entry.parent_id == lidar.id` (falling back to legacy lookup names), and paint directly on a GPU GPUI `canvas` using active `cx.theme()` tokens + sparse populated-cell rendering (1 backdrop rect + grid lines + measured cells + ROI rect + hover/target reticle).
- **Benefits**: Automatically tracks active theme with zero DOM observers, handles renamed firmware child lookup IDs, cuts per-frame draw calls dramatically, and supports zoom/pan cleanly.
- **Phase & Verification**: CANOPY 5; pure geometry tests + 32,761-cell synthetic benchmark.

### 4. Unexposed Backend Capabilities & Scattered Persistence (`ISS-0044`, `ISS-0045`)
- **Legacy Implementation**: Theme stored in browser `localStorage`, sidebar state in HTTP cookie, paired keys in `%APPDATA%\com.owner.ui\device-keys.json`; backend implemented `list_paired_devices`, `forget_device_key`, `bind_address`, `Servo::SetMinPivot/SetMaxPivot`, and `Stepper::MoveToOrigin`, none of which were exposed in UI.
- **Native GPUI Shape**: Unified `settings.json` in `%APPDATA%\PinoraStudio\`, dedicated Settings view (Appearance + 5 Palettes + Paired Devices + Transport defaults), and clean progressive disclosure for Servo limits, Stepper `MoveToOrigin`, and Wi-Fi bind address.
- **Benefits**: Coherent single persistence mechanism, full protocol accessibility, zero browser storage remnants.
- **Phase & Verification**: CANOPY 2 & 4; persistence & workflow tests.
