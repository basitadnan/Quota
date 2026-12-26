# Desktop widget POC validation

Standalone glass widget on branch `feat/widget-poc`. The dashboard and heatmap are intentionally unchanged until this POC is approved.

## Native material

- Native effect: shared `glass.rs` helper using legacy `SetWindowCompositionAttribute` with `ACCENT_ENABLE_ACRYLICBLURBEHIND` (state 4), `AccentFlags = 0`, default `#00345A` tint at about 30% (`0x4D5A3400`, ABGR), and `ACCENT_ENABLE_BLURBEHIND` (state 3) fallback. The main dashboard and widget both use this helper.
- Window: frameless, transparent WebView2, `.shadow(false)`. The widget's native window is clipped to a `20px` logical corner radius via `SetWindowRgn` (matching the CSS radius at any DPI), with DWM `DWMWCP_ROUND` as the fallback. The main dashboard uses DWM rounding. Glass is reapplied whenever the widget is shown, so toggling it on restores live blur.
- Fallback: if the accent call is unavailable or fails at startup, the window stays transparent and the translucent CSS gradient renders without native blur. No animated backdrop is used.

Notes from the target Windows 11 build:

- `window-vibrancy::apply_acrylic` (DWM system backdrop) rendered an opaque dark card with no live blur, so it was rejected.
- `ACCENT_ENABLE_BLURBEHIND`/system-backdrop calls with `AccentFlags = 2` also rendered opaque. Setting `AccentFlags = 0` on the legacy accent call restored live blur.

## Test matrix

| Check | Result | How |
|---|---|---|
| Live blur over desktop/windows | Pass | Controlled high-contrast pattern window behind the widget; blurred color visibly bleeds through the card. |
| Blur while unfocused | Pass | Captured while another window held foreground focus; blur remained live. |
| Clean rounded corners | Pass | `20px` CSS radius aligned with the `SetWindowRgn` window clip; clean corners in captures at 150% scaling. |
| Windows transparency effects off | Pass | `EnableTransparency = 0` produced a readable solid dark card with clean corners; restored to `1` afterward. |
| Drag never opens dashboard | Pass | `tests/widget-smoke.mjs`: pointer-down on the card starts dragging only; pointer-down on controls does nothing. |
| Explicit Open dashboard button | Pass | `tests/widget-smoke.mjs`: only the button click invokes `open_dashboard`. |
| Unfocused/manual drag feel | Manual check | Native window dragging uses `startDragging()`; drag smoothness should be confirmed by hand on the target desktop. |
| Cost integrity | Pass | `tests/widget-smoke.mjs`: `Free`, known, partial, and unknown states; partial/unknown never render `$0`. |

## Automated checks

```bash
npm run build:ui
npm run test:ui
cargo test --locked
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

Validation used disposable fixture data and synthetic patterns; no real usage data or screenshots are committed.
