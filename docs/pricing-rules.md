# Pricing rules

Token Usage never guesses a price. Every dollar figure comes from `[rates.<variant_key>]` entries in `%APPDATA%\token-usage\prices.toml`.

- Rates are **USD per 1,000,000 tokens**, per exact variant key.
- Keys: `input`, `cache_read`, `cache_write`, `output`. Reasoning tokens are billed at the `output` rate.
- A variant whose key contains `free` is pre-filled with `0.0` for every category when `prices.toml` is first generated.
- All other variants are left commented out on purpose. If any token category used by an event has no configured rate, that event's cost is **unknown** (not `$0`).
- Costs convert to PKR using the manual FX rate in `settings.json` (default `278.5`), and only when a USD cost is known.

## Cost states

| State | Meaning | Display |
|---|---|---|
| `free` | 100% of rated tokens on zero-rate variants | `Free`, never `$0` |
| `known` | 100% of tokens have complete rates | Exact USD / PKR |
| `partial` | Only some tokens have rates | `$X + unknown` when `X > 0`, else `Unknown` |
| `unknown` | No configured rates cover paid tokens | `Unknown`, never `$0` |

Coverage is `rated_tokens / total_tokens * 100`, rounded to one decimal. Free variants with explicit `0.0` rates count as rated.
