# Token Usage

Local-first Windows desktop dashboard for AI token usage and estimated costs. Reads OpenCode and WorkBuddy history from disk, aggregates tokens by day, app and model, and estimates cost only from rates you configure in `prices.toml`.

No account, no cloud sync, no telemetry. Everything stays on your machine.

## Install

Download the NSIS installer from GitHub Releases, or build locally:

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
- Estimated cost in USD and PKR, with explicit `Free` / `Unknown` / `Partial rates` states — never a fake `$0`
- Highest usage day, with its own cost coverage and app split
- Per-app breakdown (WorkBuddy, OpenCode)
- Model explorer with search, sort, and expandable variant/rate rows

## Local files

| File | Location | Purpose |
|---|---|---|
| `usage.db` | `%LOCALAPPDATA%\token-usage\` | Upserted usage events |
| `prices.toml` | `%APPDATA%\token-usage\` | Editable USD per 1,000,000 token rates |
| `settings.json` | `%APPDATA%\token-usage\` | FX rate, auto-refresh interval, default range |

Use the in-app Settings drawer to open `prices.toml` or reveal the database. The system tray offers Show Dashboard, Refresh Data and Quit.

## CLI

The root crate provides the ingestion engine and report CLI:

```bash
cargo run -- release      # refresh and print the report
cargo test --locked       # engine tests + snapshot parity fixture
npm run test:ui           # dashboard UI smoke test
```

## Docs

- [Pricing rules](docs/pricing-rules.md)
- [Privacy](docs/privacy.md)
- [Architecture](docs/architecture.md)
- [Changelog](CHANGELOG.md)
