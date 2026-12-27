# Pricing rules

Token Usage estimates costs from built-in **USD per 1,000,000 tokens** model rates, overridable in `%APPDATA%\token-usage\prices.toml`. It never invents a `$0` for an unpriced model.

- Rates apply per model key (`[rates."<model_key>"]`), not per exact variant key. Every variant of a model shares that model's rates, and variant tags containing `free` do not zero out paid models.
- Keys: `input`, `cache_read`, `cache_write`, `output`. Reasoning tokens are billed at the `output` rate.
- `input` and `output` are required for a model to produce an estimate. Overrides merge field-by-field over the built-in rate; if an override omits `cache_read` or `cache_write`, those categories fall back to `input`.
- A built-in zero-rate model (for example Big Pickle or North Mini Code) displays `Free`. Models outside the built-in catalog need a `prices.toml` entry; otherwise their cost is `Unknown`.
- On first run, `prices.toml` is generated with an entry for every built-in model plus blank entries for stored models that have no built-in rate. An existing file is never overwritten; rates you edit take effect on the next load.
- Costs convert to PKR using the manual FX rate in `settings.json` (default `278.5`), and only when a USD estimate exists.

Example override:

```toml
[rates."deepseek-v4.1-flash"]
input = 0.30
cache_read = 0.006
cache_write = 0.0
output = 1.20
```

## Cost states

| State | Meaning | Display |
|---|---|---|
| `free` | All priced tokens belong to zero-rate models | `Free`, never `$0` |
| `known` | Every model in the aggregate has complete rates | Estimated USD and PKR |
| `partial` | The aggregate mixes priced and unpriced models | `$X + unknown` when `X > 0`, else `Unknown` |
| `unknown` | No priced tokens cover paid usage | `Unknown`, never `$0` |

Snapshots and CSV/JSON exports no longer include coverage percentages; costs are shown as model-level USD/PKR estimates with these states.
