# Quota

**Where did all those tokens go?**

Quota is a local-first Windows dashboard that turns your OpenCode and WorkBuddy history into a clear picture of what you used, when you used it and what it likely cost.

No account. No cloud sync. No telemetry. Your data stays on your machine.

## What you’ll see

- 🔥 **Your biggest day.** Find your highest-usage day, split by app, and see how much of its cost is covered by your rates.
- 🧬 **Token anatomy.** New input, cache reads, output and reasoning, plus your cache hit rate.
- 💸 **Cost in USD and PKR.** Estimated from rates you set. Missing rates show as **Unknown** or **Partial**, never a fake $0.
- 🧠 **Model explorer.** Search, sort and expand models to see every variant and rate.
- 📊 **The big picture.** Total tokens, requests, active days and a per-app breakdown.

## Get Quota

Download the NSIS installer from [GitHub Releases](https://github.com/basitadnan/Quota/releases).

### Or build it yourself

You’ll need Node.js, Rust and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```bash
npm ci
npm run app:build
```

The installer lands in `src-tauri/target/release/bundle/nsis/`.

For development:

```bash
npm run app:dev
```

## Your files, your rules

| File | Location | Purpose |
| --- | --- | --- |
| `usage.db` | `%LOCALAPPDATA%\token-usage\` | Saved usage events |
| `prices.toml` | `%APPDATA%\token-usage\` | Your rates, in USD per 1,000,000 tokens |
| `settings.json` | `%APPDATA%\token-usage\` | FX rate, auto-refresh interval, default range |

Open `prices.toml` or reveal the database from the in-app **Settings** drawer. The system tray gives you **Show Dashboard**, **Refresh Data** and **Quit**.

## For terminal people

```bash
cargo run -- release      # refresh and print the report
cargo test --locked       # engine tests and snapshot parity fixture
npm run test:ui           # dashboard UI smoke test
```

## Docs

- [Pricing rules](https://github.com/basitadnan/Quota/blob/main/docs/pricing-rules.md)
- [Privacy](https://github.com/basitadnan/Quota/blob/main/docs/privacy.md)
- [Architecture](https://github.com/basitadnan/Quota/blob/main/docs/architecture.md)
- [Changelog](https://github.com/basitadnan/Quota/blob/main/CHANGELOG.md)
