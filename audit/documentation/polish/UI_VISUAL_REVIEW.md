# Native Windows visual review

## Phase 0 baseline

The CANOPY RC.1 executable opened in Windows with Pinora Sage and Dark appearance. The window capture measured 1282×852 including native chrome, compared with an application default of 1280×820 logical pixels and a specified 800×600 minimum. Dashboard, Logs, disconnected LiDAR and Settings were visited. Dashboard showed the transport/stats columns and modules empty state. Its screenshot is excluded because a host COM label is visible. No hardware connect action was activated.

Save the baseline Logs, LiDAR empty state and Settings images under test/runs/polish-2026-12-03. The baseline Logs screenshot shows a fixed-height empty region. Settings leaves substantial space unused to the right of fixed-width swatches. The compact and wide render, popup positioning, keyboard focus, OS appearance transition and connected simulated pages are separate checks. A drag of the native lower-right corner during the first review kept the captured window at the same size. DPI/scaling settings were left alone.

Phase 2 compares 800×600, 1280×800 and 1440×900 where available, expanded/compact sidebar, long text, scroll, keyboard navigation and palette contrast. Phase 3 exercises the LiDAR grid and eight module families using the deterministic simulated board. Record GPUI headless render checks independently from the native Windows screenshots.

## Phase 2 verified changes

The locally built Windows app ran with in-memory simulation. Checked the Dashboard with 14 simulated modules, Settings in dark and light appearance, the square LiDAR map during a simulated scan, and the resulting virtualized Logs. The sidebar's connected simulation badge fit inside its card. The LiDAR capture came from the working tree and includes the maintainer's existing home button change.

- [Baseline Settings](../../../test/runs/polish-2026-12-03/baseline-settings.jpg) and the revised palette buttons in [dark](../../../test/runs/polish-2026-12-03/phase2-settings-dark.jpg) and [light](../../../test/runs/polish-2026-12-03/phase2-settings-light.jpg).
- [Live simulated LiDAR](../../../test/runs/polish-2026-12-03/phase2-lidar-simulated.jpg) and [protocol Logs](../../../test/runs/polish-2026-12-03/phase2-logs-simulated.jpg).

Headless GPUI separately simulated actual resize callbacks at 800×600, 1280×800, and 1440×900 logical pixels for every route and all 15 appearance/palette combinations. It checked title control bounds and the square map. Minimum-size checks also simulated 125% and 150% scale with expanded and compact navigation. The palette regression keyboard-focuses Canopy Moss and activates it with Space. The live screenshots use the Windows default window geometry and system scaling.

Across the five palettes in both resolved modes, measured sRGB text token pairs for the background, cards, selection, and sidebar had a minimum ratio of 4.75:1. The ring against background or card surfaces reached a minimum of 3.63:1. These measurements cover the sampled semantic token pairs.

## Phase 5 candidate recheck

RC.2 reproduced a clipped connection card at the bottom of the compact icon rail. The final RC.3 Windows check used the same default geometry (about 1283×852 captured pixels) with Pinora Sage and System resolved to Dark. Collapsing cleared the card from the icon rail and kept the connected, authenticated simulation text in the bottom status bar. The LiDAR icon opened the map, which rendered a completed 247-sample simulated scan. Expanding restored the full connection card. The repeat used the actual release executable. The 125% and 150% checks above used headless platform scaling.
