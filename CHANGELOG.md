# Changelog

## 1.0.0

- Local ingestion of OpenCode and WorkBuddy history into a SQLite store with idempotent upsert.
- Editable `prices.toml` with strict cost states (`free`, `known`, `partial`, `unknown`) — no guessed prices or `$0` placeholders.
- Serializable snapshot with periods (today/month/all), per-model and per-variant breakdown, daily series, peak day, and metadata/warnings.
- Tauri v2 desktop dashboard with live snapshot loading, rescan/refresh, settings drawer, manual FX conversion, export to JSON/CSV, diagnostics, and system tray (Show / Refresh / Quit).
- Model explorer with search, sort, and expandable variant/rate rows.
- Static UI build script excludes personal `data.js` from `dist/`.
- CI and tagged release workflows for Windows NSIS installer.
