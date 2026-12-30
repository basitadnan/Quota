# Architecture

## Root crate (`quota`)

- `model` — `UsageEvent` and token totals
- `opencode` / `workbuddy` / `zcode` — read-only scanners for local history sources
- `store` — SQLite store with upsert by `(tool, request_id)`
- `prices` — built-in model rate catalog overlaid by `prices.toml`, `ensure_config` on first run
- `snapshot` — pure aggregation into the serializable `Snapshot` (periods, models, daily, peak, variants, meta)
- `ingest` — shared `refresh` / `snapshot` pipeline used by both the CLI and the desktop app
- `paths` — platform-aware data/config/download paths
- `report` — CLI report formatting

## Desktop crate (`src-tauri`)

- `lib.rs` — Tauri builder, managed `AppState`, command registration, tray setup
- `commands.rs` — `load_snapshot`, `refresh_data`, settings get/save, file reveal/open, export, diagnostics
- `settings.rs` — validated settings model (`fx_pkr_per_usd`, `auto_refresh_minutes`, `default_range`)
- `export.rs` — snapshot JSON and escaped model CSV to Downloads
- `tray.rs` — system tray with Show / Refresh / Quit

## Frontend (`ui/` → `dist/`)

Plain static HTML/CSS/JS built by `scripts/build-ui.mjs` (excludes personal `data.js`):

- `common.js` — formatting and cost-presentation rules
- `dashboard.js` — main dashboard render
- `explorer.js` — model search, sort and expandable variant/rate rows
- `bridge.js` — Tauri invoke bridge with browser fallback, settings drawer, export menu, auto-refresh and toasts

## Cost integrity

Cost classification happens once in `snapshot::build` and is consumed verbatim by the UI. Free is represented as `cost_state = "free"` with `known_cost = 0.0`, while unpriced models produce `unknown` / `partial` — never a fabricated zero-dollar estimate. Rates are resolved per model key and every variant of that model shares the result.
