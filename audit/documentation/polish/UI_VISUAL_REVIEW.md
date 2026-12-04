# Native Windows visual review

## Phase 0 baseline

The CANOPY RC.1 executable opened in Windows with Pinora Sage and Dark appearance. The window capture measured 1282×852 including native chrome, compared with an application default of 1280×820 logical pixels and a specified 800×600 minimum. Dashboard, Logs, disconnected LiDAR and Settings were visited. Dashboard showed the transport/stats columns and modules empty state. Its screenshot is excluded because a host COM label is visible. No hardware connect action was activated.

Save the baseline Logs, LiDAR empty state and Settings images under test/runs/polish-2026-12-03. The baseline Logs screenshot shows a fixed-height empty region. Settings leaves substantial space unused to the right of fixed-width swatches. The compact and wide render, popup positioning, keyboard focus, OS appearance transition and connected simulated pages are separate checks. A drag of the native lower-right corner during the first review kept the captured window at the same size. DPI/scaling settings were left alone.

Phase 2 compares 800×600, 1280×800 and 1440×900 where available, expanded/compact sidebar, long text, scroll, keyboard navigation and palette contrast. Phase 3 exercises the LiDAR grid and eight module families using the deterministic simulated board. Record GPUI headless render checks independently from the native Windows screenshots.
