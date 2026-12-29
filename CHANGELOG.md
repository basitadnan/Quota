# Changelog

## Unreleased

- Renamed the app, crates, data/config directories, exports, tray and window titles to **Quota**.
- Model-level pricing: built-in USD per 1,000,000 token input/cache/output rates overridden field-by-field by `[rates."<model_key>"]` in `prices.toml`; free variant tags are ignored and missing cache rates fall back to input.
- Removed coverage fields and UI; dashboard, peak day, model explorer, and widget show USD and PKR estimates with explicit `Free` / `Unknown` states and never a fake `$0`.
- Dashboard motion: sliding range-switcher thumb, tweened totals, chart line draw, heatmap/app/fact entrances, and reduced-motion support.
- Widget: `.no_redirection_bitmap(true)` suppresses the ghost title/close overlay while keeping native Acrylic and rounded clipping; lighter overlay makes the glass clearer.
- Updated snapshot shape, synthetic fixture, parity test, and dashboard/widget smoke tests.

## 1.0.0

- Local ingestion of OpenCode and WorkBuddy history into a SQLite store with idempotent upsert.
- Editable `prices.toml` with strict cost states (`free`, `known`, `partial`, `unknown`) — no guessed prices or `$0` placeholders.
- Serializable snapshot with periods (today/month/all), per-model and per-variant breakdown, daily series, peak day, and metadata/warnings.
- Tauri v2 desktop dashboard with live snapshot loading, rescan/refresh, settings drawer, manual FX conversion, export to JSON/CSV, diagnostics, and system tray (Show / Refresh / Quit).
- Model explorer with search, sort, and expandable variant/rate rows.
- Static UI build script excludes personal `data.js` from `dist/`.
- CI and tagged release workflows for Windows NSIS installer.
