# Quota

**Where did all those tokens go?**

Quota is a local-first Windows dashboard that turns your OpenCode, WorkBuddy and ZCode history into a clear picture of what you used, when you used it and what it likely cost.

No account. No cloud sync. No telemetry. Your data stays on your machine.

## What you’ll see

- 🔥 **Your biggest day.** Find your highest-usage day, split by app, with its estimated USD and PKR cost.
- 🧬 **Token anatomy.** New input, cache reads, output and reasoning, plus your cache hit rate.
- 💸 **Cost in USD and PKR.** Estimated from built-in per-model rates you can override in `prices.toml`. Unpriced models show as **Unknown** or **Partial**, never a fake $0.
- 🧠 **Model explorer.** Search, sort and expand models to see every variant and rate.
- 📊 **The big picture.** Total tokens, requests, active days and a per-app breakdown.
- 🪟 **Desktop widget.** Frameless always-on-top Acrylic glass widget with its own USD/PKR cost display.

## Get Quota

Download the NSIS installer from [GitHub Releases](https://github.com/basitadnan/Quota/releases).

### Or build it yourself

You’ll need Node.js, Rust and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```bash
npm ci
npm run app:build
```

The installer lands in `target/release/bundle/nsis/`.

For development:

```bash
npm run app:dev
```

## Your files, your rules

| File | Location | Purpose |
| --- | --- | --- |
| `usage.db` | `%LOCALAPPDATA%\quota\` | Saved usage events |
| `prices.toml` | `%APPDATA%\quota\` | Your rates, in USD per 1,000,000 tokens |
| `settings.json` | `%APPDATA%\quota\` | FX rate, auto-refresh interval, default range, widget visibility |

Open `prices.toml` or reveal the database from the in-app **Settings** drawer. The system tray gives you **Show Dashboard**, **Refresh Data** and **Quit**.

## For terminal people

```bash
cargo run -- release      # refresh and print the report
cargo test --locked       # engine tests and snapshot parity fixture
npm run test:ui           # dashboard and widget UI smoke tests
```

## Docs

- [Pricing rules](https://github.com/basitadnan/Quota/blob/main/docs/pricing-rules.md)
- [Privacy](https://github.com/basitadnan/Quota/blob/main/docs/privacy.md)
- [Architecture](https://github.com/basitadnan/Quota/blob/main/docs/architecture.md)
- [Changelog](https://github.com/basitadnan/Quota/blob/main/CHANGELOG.md)
