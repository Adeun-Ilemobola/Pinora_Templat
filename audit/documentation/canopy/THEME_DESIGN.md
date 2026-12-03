# Operation CANOPY — Visual Design & Multi-Theme Architecture

- **Operation ID**: `CANOPY-2026-12-03`
- **Visual Reference**: Legacy `UI/src/index.css` & `audit/documentation/VISUAL_DIRECTION.md`
- **Framework Target**: GPUI Kit `0.12.0` (`Theme`, `ThemeColor`, `ThemeMode`, `Theme::update`)

## 1. Visual Identity & Brand Preservation

Pinora Studio's existing visual identity is a **calm, organic hardware engineering workspace**:
- Brand mark: **`Pinora.`** (wordmark with primary-accent period) + `Device workspace` subtitle + `"Your hardware. One workspace."` footer motif.
- Visual hierarchy:
  - Restrained warm neutral surfaces with crisp subtle borders and clear card elevation.
  - Generous tabular monospace metrics for telemetry (`JetBrains Mono` / `Consolas` fallback) paired with clean geometric sans-serif UI copy (`Geist` / `Segoe UI` fallback).
  - Status badges always pair **color + icon + text label** (never color alone).
  - Unknown (`—`), draft, command-sent, and hardware-reported states are visually distinct.
  - High-priority warnings (protocol mismatch, duplicate lookup IDs, read-only auth, command errors) stay directly visible and are never hidden inside collapsed disclosures.

## 2. Multi-Theme Architecture

Rather than a boolean light/dark toggle or hardcoded colors in views, `UI_GPUI/src/theme/` defines a **two-axis theme model**:

1. **`AppearanceMode`**:
   - `System` (default — tracks Windows OS Light/Dark mode dynamically via `window.observe_window_appearance`)
   - `Light`
   - `Dark`
2. **`ColorPalette`** (5 curated palettes, each providing complete calibrated Light and Dark `PaletteTokens`):

| Palette ID | Display Name | Character & Source | Light Primary | Dark Primary |
|---|---|---|---|---|
| `pinora-sage` *(default)* | **Pinora Sage** | Exact legacy Pinora brand palette extracted from `UI/src/index.css` (warm parchment `#efefeb` / organic sage `#505f4c`; deep forest charcoal `#101211` / soft lichen `#d0d8c3`) | `#505f4c` | `#d0d8c3` |
| `canopy-moss` | **Canopy Moss** | Deeper botanical emerald accent with warm limestone light surfaces & dark pine night surfaces | `#2b6b4f` | `#7fd1a8` |
| `slate-blueprint` | **Slate Blueprint** | Architectural CAD slate neutrals with precision steel-blue accent | `#2c5d8a` | `#8ab8e6` |
| `amber-lab` | **Amber Lab** | Warm bench-instrument charcoal/ivory with calibrated copper-amber accent | `#9c5614` | `#e8a855` |
| `cobalt-telemetry` | **Cobalt Telemetry** | High-contrast neutral telemetry studio with crisp cobalt accent | `#274bdb` | `#82a0ff` |

## 3. Centralized Semantic Token Contract

Every palette defines one strongly typed `PaletteSpec` containing Light & Dark `SemanticTokens`, mapped centrally into GPUI Kit's `ThemeColor` via `theme::apply_theme(palette, resolved_mode, cx)` using `Theme::update(cx, |theme| { ... })`:

- **Surfaces**: `background`, `surface` (`group_box` / card), `elevated_surface` (`popover`), `muted`, `sidebar`, `title_bar`, `status_bar`
- **Typography**: `foreground`, `muted_foreground`, `sidebar_foreground`, `primary_foreground`, `secondary_foreground`, `accent_foreground`
- **Interactive & Borders**: `border`, `sidebar_border`, `input`, `ring` (focus ring), `primary`, `primary_hover`, `primary_active`, `secondary`, `secondary_hover`, `accent`, `selection`, `list_hover`, `list_active`
- **Independent Status Semantics** *(calibrated per Light/Dark mode, independent of accent palette so safety/error meaning never shifts)*:
  - `success` (Light `#2d6e35`, Dark `#7bc96f`)
  - `warning` (Light `#9a5b13`, Dark `#e3b341`)
  - `danger` (Light `#bd3945`, Dark `#f08b8c`)
  - `info` (Light `#2c5d8a`, Dark `#79b8ff`)
- **Visualization Tokens**:
  - `chart_1..5` (derived from legacy `--chart-1..5` in Pinora Sage, harmonized in other palettes)
  - LiDAR range scale: fixed perceptually ordered 40-band cyan→violet scale (`hsl(185..280, 75%, 62%..50%)`, 100 mm quantization over 0–4000 mm) kept invariant across palettes so distance colors retain consistent physical meaning, while empty grid cells, borders, ROI overlay (`primary`), hover cursor (`foreground`), and target reticle (`foreground`) follow the active theme!

### Exact Pinora Sage Legacy Token Mapping (`UI/src/index.css`)

| Semantic Role | Pinora Sage Light | Pinora Sage Dark |
|---|---|---|
| `background` | `#efefeb` | `#101211` |
| `foreground` | `#252824` | `#e8eae4` |
| `surface` (`group_box`) | `#fafbf8` | `#1b1e1c` |
| `popover` | `#fcfcfa` | `#252925` |
| `primary` | `#505f4c` | `#d0d8c3` |
| `primary_foreground` | `#ffffff` | `#22291e` |
| `secondary` | `#e4e8df` | `#2d352b` |
| `secondary_foreground` | `#414d3c` | `#ccd5c4` |
| `muted` | `#e9ebe5` | `#242825` |
| `muted_foreground` | `#656b62` | `#a0a79d` |
| `accent` | `#e3e6df` | `#2c312c` |
| `border` | `#daddd4` | `#303630` |
| `input` | `#cfd4c8` | `#3d453b` |
| `ring` | `#6e8165` | `#a6b89a` |
| `sidebar` | `#e8eae4` | `#141715` |
| `sidebar_foreground` | `#61685d` | `#a0a79d` |
| `sidebar_accent` | `#dde2d6` | `#272d27` |
| `sidebar_border` | `#daddd4` | `#292f29` |
| `danger` (`destructive`) | `#bd3945` | `#f08b8c` |
| `success` | `#377a37` | `#83c76a` |

## 4. Persistence & Runtime Application

- Stored in `%APPDATA%\PinoraStudio\settings.json`:
  ```json
  {
    "schema_version": 1,
    "appearance": "system",
    "palette": "pinora-sage",
    "sidebar_collapsed": false,
    "last_transport": "bluetooth",
    "last_baud_rate": 115200,
    "last_wifi_port": 7878,
    "last_wifi_bind": "0.0.0.0"
  }
  ```
- Invalid, unknown, or corrupted values deserialize safely to defaults (`AppearanceMode::System`, `ColorPalette::PinoraSage`) without crashing.
- Switching appearance or palette updates `Theme::update(cx, ...)` immediately across all windows/views with zero restart.

## 5. Adding a New Palette (Zero Component Edits)

To add a new palette:
1. Add one enum variant to `ColorPalette` in `UI_GPUI/src/theme/palettes.rs` (with `serde` kebab-case name, display name, and short description).
2. Add its `light()` and `dark()` `PaletteTokens` definitions in `palettes.rs`.
3. Include it in `ColorPalette::ALL`.
Every component, chart, sidebar, status badge, LiDAR chrome, and the Settings palette picker automatically supports it without editing a single view file.
