# Privacy

Token Usage is local-only.

- It reads local SQLite / JSONL history produced by OpenCode and WorkBuddy on this machine.
- It writes `usage.db`, `prices.toml`, and `settings.json` under `%LOCALAPPDATA%\token-usage\` and `%APPDATA%\token-usage\`.
- Exports (JSON / CSV) go to your Downloads folder only when you click Export.
- There are no network requests for usage data, no account, no telemetry, and no auto-updater.
- The dashboard UI loads Google Fonts when opened in a plain browser; the packaged desktop app is offline-capable if those fonts are unavailable.

The `ui/data.js` frozen snapshot is never bundled into `dist/`, so personal usage numbers are not shipped in the app or committed to git.
