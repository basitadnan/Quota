# Quota

Local-first Windows desktop dashboard for AI token usage and estimated costs. Reads OpenCode and WorkBuddy history from disk, aggregates tokens by day, app and model, and estimates cost using built-in model list prices that you can override per model key in `prices.toml`.

No account, no cloud sync, no telemetry. Everything stays on your machine.

## Install

Download the NSIS installer from [GitHub Releases](https://github.com/basitadnan/Quota/releases), or build locally:

```bash
npm ci
npm run app:build
```

The installer writes `src-tauri/target/release/bundle/nsis/`. For development:

```bash
npm run app:dev
```

## What it shows

- Total tokens, requests, active days, cache hit rate, and token anatomy (new input / cache read / output / reasoning)
- Estimated cost in USD and PKR from per-model input/cache/output rates, with explicit `Free` / `Unknown` states — never a fake `$0`
- Highest usage day, with its app split
- Per-app breakdown (WorkBuddy, OpenCode)
- Model explorer with search, cost sort, and expandable variant/rate rows showing USD and PKR estimates
- Animated range switching, totals, chart draw, and view transitions with reduced-motion support
- Frameless always-on-top desktop widget with native Acrylic glass, rounded clipping, clearer glass overlay, and its own USD/PKR cost display

## Local files

| File | Location | Purpose |
|---|---|---|
| `usage.db` | `%LOCALAPPDATA%\quota\` | Upserted usage events |
| `prices.toml` | `%APPDATA%\quota\` | Built-in model rates + editable USD per 1,000,000 token overrides |
| `settings.json` | `%APPDATA%\quota\` | FX rate, auto-refresh interval, default range, widget visibility |

Use the in-app Settings drawer to open `prices.toml` or reveal the database. The system tray offers Show Dashboard, Refresh Data and Quit.

## CLI

The root crate provides the ingestion engine and report CLI:

```bash
cargo run -- release      # refresh and print the report
cargo test --locked       # engine tests + snapshot parity fixture
npm run test:ui           # dashboard + widget UI smoke tests
```

## Docs

- [Pricing rules](docs/pricing-rules.md)
- [Privacy](docs/privacy.md)
- [Architecture](docs/architecture.md)
- [Changelog](CHANGELOG.md)
