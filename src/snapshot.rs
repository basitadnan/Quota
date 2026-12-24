use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use serde::Serialize;

use crate::model::UsageEvent;
use crate::prices::PriceBook;

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Metric {
    pub requests: u64,
    pub new_input: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub output: i64,
    pub reasoning: i64,
    pub tokens: i64,
    pub cost_state: String,
    pub known_cost: f64,
    pub coverage: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ToolTokens {
    pub opencode: i64,
    pub workbuddy: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelRow {
    #[serde(flatten)]
    pub metric: Metric,
    pub model_key: String,
    pub model_name: String,
    pub tool_tokens: ToolTokens,
    pub variants: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DayRow {
    #[serde(flatten)]
    pub metric: Metric,
    pub date: String,
    pub opencode: i64,
    pub workbuddy: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PeakRow {
    #[serde(flatten)]
    pub metric: Metric,
    pub date: String,
    pub opencode: i64,
    pub workbuddy: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VariantRow {
    #[serde(flatten)]
    pub metric: Metric,
    pub variant_key: String,
    pub model_name: String,
    pub tool: String,
    pub free_rule: bool,
    pub rates: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolPeriod {
    pub opencode: Metric,
    pub workbuddy: Metric,
    pub total: Metric,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Periods {
    pub today: ToolPeriod,
    pub month: ToolPeriod,
    pub all: ToolPeriod,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RangeInfo {
    pub opencode: Option<[String; 2]>,
    pub workbuddy: Option<[String; 2]>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UnpricedVariant {
    pub variant_key: String,
    pub tokens: i64,
    pub requests: u64,
    pub model_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ScanInfo {
    pub opencode: usize,
    pub workbuddy: usize,
    pub stored: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Meta {
    pub app: String,
    pub title: String,
    pub snapshot_date: String,
    pub snapshot_label: String,
    pub timezone: String,
    pub tz_abbr: String,
    pub today: String,
    pub range: RangeInfo,
    pub last_event: String,
    pub active_days: usize,
    pub variants_total: usize,
    pub variants_free: usize,
    pub variants_unknown: usize,
    pub variants_partial: usize,
    pub priced_tokens: i64,
    pub unpriced_tokens: i64,
    pub priced_share: f64,
    pub unpriced_variants: Vec<UnpricedVariant>,
    pub warnings: Vec<String>,
    pub scanned: ScanInfo,
    pub database_path: Option<String>,
    pub prices_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    pub periods: Periods,
    pub models: Vec<ModelRow>,
    pub daily: Vec<DayRow>,
    pub peak: Option<PeakRow>,
    pub variants: Vec<VariantRow>,
    pub today: String,
    pub meta: Meta,
}

#[derive(Debug, Clone, Default)]
pub struct BuildInfo {
    pub warnings: Vec<String>,
    pub scanned: ScanInfo,
    pub database_path: Option<String>,
    pub prices_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct Accum {
    requests: u64,
    new_input: i64,
    cache_read: i64,
    cache_write: i64,
    output: i64,
    reasoning: i64,
    known_cost: f64,
    rated_tokens: i64,
    unpriced_tokens: i64,
}

impl Accum {
    fn add(&mut self, event: &UsageEvent, cost: Option<f64>) {
        self.requests += 1;
        self.new_input += event.new_input;
        self.cache_read += event.cache_read;
        self.cache_write += event.cache_write;
        self.output += event.output;
        self.reasoning += event.reasoning;
        let tokens = event.total_tokens();
        match cost {
            Some(value) => {
                self.known_cost += value;
                self.rated_tokens += tokens;
            }
            None => self.unpriced_tokens += tokens,
        }
    }

    fn tokens(&self) -> i64 {
        self.new_input + self.cache_read + self.cache_write + self.output + self.reasoning
    }

    fn coverage(&self) -> f64 {
        let total = self.tokens();
        if total <= 0 {
            return 0.0;
        }
        ((self.rated_tokens as f64 / total as f64) * 1000.0).round() / 10.0
    }

    fn cost_state(&self) -> &'static str {
        let total = self.tokens();
        if total <= 0 || self.unpriced_tokens == total {
            "unknown"
        } else if self.unpriced_tokens > 0 {
            "partial"
        } else if self.known_cost > 0.0 {
            "known"
        } else {
            "free"
        }
    }

    fn metric(&self) -> Metric {
        Metric {
            requests: self.requests,
            new_input: self.new_input,
            cache_read: self.cache_read,
            cache_write: self.cache_write,
            output: self.output,
            reasoning: self.reasoning,
            tokens: self.tokens(),
            cost_state: self.cost_state().to_string(),
            known_cost: self.known_cost,
            coverage: self.coverage(),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct PeriodAgg {
    opencode: Accum,
    workbuddy: Accum,
    total: Accum,
}

impl PeriodAgg {
    fn add(&mut self, event: &UsageEvent, cost: Option<f64>) {
        self.total.add(event, cost);
        match event.tool.as_str() {
            "opencode" => self.opencode.add(event, cost),
            "workbuddy" => self.workbuddy.add(event, cost),
            _ => {}
        }
    }

    fn finish(&self) -> ToolPeriod {
        ToolPeriod {
            opencode: self.opencode.metric(),
            workbuddy: self.workbuddy.metric(),
            total: self.total.metric(),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct ModelAgg {
    model_name: String,
    accum: Accum,
    opencode_tokens: i64,
    workbuddy_tokens: i64,
    variants: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
struct VariantAgg {
    model_name: String,
    tool: String,
    accum: Accum,
}

#[derive(Debug, Clone, Default)]
struct DayAgg {
    period: PeriodAgg,
    opencode: i64,
    workbuddy: i64,
}

pub fn build(
    events: &[UsageEvent],
    prices: &PriceBook,
    today: NaiveDate,
    info: &BuildInfo,
) -> Snapshot {
    let mut today_agg = PeriodAgg::default();
    let mut month_agg = PeriodAgg::default();
    let mut all_agg = PeriodAgg::default();
    let mut models: BTreeMap<String, ModelAgg> = BTreeMap::new();
    let mut variants: BTreeMap<String, VariantAgg> = BTreeMap::new();
    let mut days: BTreeMap<NaiveDate, DayAgg> = BTreeMap::new();
    let mut last_event_ts: Option<i64> = None;

    for event in events {
        if event.total_tokens() <= 0 {
            continue;
        }
        let Some(local) = Local.timestamp_millis_opt(event.ts_ms).single() else {
            continue;
        };
        let date = local.date_naive();
        let cost = prices.cost(event);
        last_event_ts = Some(match last_event_ts {
            Some(previous) => previous.max(event.ts_ms),
            None => event.ts_ms,
        });

        all_agg.add(event, cost);
        if date == today {
            today_agg.add(event, cost);
        }
        if date.year() == today.year() && date.month() == today.month() {
            month_agg.add(event, cost);
        }

        let day = days.entry(date).or_default();
        day.period.add(event, cost);
        match event.tool.as_str() {
            "opencode" => day.opencode += event.total_tokens(),
            "workbuddy" => day.workbuddy += event.total_tokens(),
            _ => {}
        }

        let model = models.entry(event.model_key.clone()).or_default();
        if model.model_name.is_empty() {
            model.model_name = event.model_name.clone();
        }
        model.accum.add(event, cost);
        model.variants.insert(event.variant_key.clone());
        match event.tool.as_str() {
            "opencode" => model.opencode_tokens += event.total_tokens(),
            "workbuddy" => model.workbuddy_tokens += event.total_tokens(),
            _ => {}
        }

        let variant = variants.entry(event.variant_key.clone()).or_default();
        if variant.model_name.is_empty() {
            variant.model_name = event.model_name.clone();
        }
        if variant.tool.is_empty() {
            variant.tool = event.tool.clone();
        }
        variant.accum.add(event, cost);
    }

    let daily: Vec<DayRow> = days
        .iter()
        .filter(|(_, day)| day.period.total.tokens() > 0)
        .map(|(date, day)| DayRow {
            metric: day.period.total.metric(),
            date: date.format("%Y-%m-%d").to_string(),
            opencode: day.opencode,
            workbuddy: day.workbuddy,
        })
        .collect();

    let peak = days
        .iter()
        .filter(|(_, day)| day.period.total.tokens() > 0)
        .fold(None::<(&NaiveDate, &DayAgg)>, |best, (date, day)| match best {
            Some((_, current)) if day.period.total.tokens() < current.period.total.tokens() => best,
            _ => Some((date, day)),
        })
        .map(|(date, day)| PeakRow {
            metric: day.period.total.metric(),
            date: date.format("%Y-%m-%d").to_string(),
            opencode: day.opencode,
            workbuddy: day.workbuddy,
        });

    let mut model_rows: Vec<ModelRow> = models
        .into_iter()
        .filter(|(_, model)| model.accum.tokens() > 0)
        .map(|(model_key, model)| ModelRow {
            metric: model.accum.metric(),
            model_key,
            model_name: model.model_name,
            tool_tokens: ToolTokens {
                opencode: model.opencode_tokens,
                workbuddy: model.workbuddy_tokens,
            },
            variants: model.variants.into_iter().collect(),
        })
        .collect();
    model_rows.sort_by(|a, b| {
        b.metric
            .tokens
            .cmp(&a.metric.tokens)
            .then_with(|| a.model_name.cmp(&b.model_name))
            .then_with(|| a.model_key.cmp(&b.model_key))
    });

    let mut variant_rows: Vec<VariantRow> = variants
        .into_iter()
        .filter(|(_, variant)| variant.accum.tokens() > 0)
        .map(|(variant_key, variant)| {
            let free_rule = variant_key.to_ascii_lowercase().contains("free");
            VariantRow {
                metric: variant.accum.metric(),
                rates: prices.rates_for(&variant_key),
                variant_key,
                model_name: variant.model_name,
                tool: variant.tool,
                free_rule,
            }
        })
        .collect();
    variant_rows.sort_by(|a, b| {
        b.metric
            .tokens
            .cmp(&a.metric.tokens)
            .then_with(|| a.variant_key.cmp(&b.variant_key))
    });

    let unpriced_variants: Vec<UnpricedVariant> = variant_rows
        .iter()
        .filter(|variant| variant.metric.cost_state == "unknown" || variant.metric.cost_state == "partial")
        .filter(|variant| variant.metric.coverage < 100.0)
        .map(|variant| UnpricedVariant {
            variant_key: variant.variant_key.clone(),
            tokens: variant.metric.tokens,
            requests: variant.metric.requests,
            model_name: variant.model_name.clone(),
        })
        .collect();

    let range = date_range(&days);
    let active_days = daily.len();
    let snapshot_date = today.format("%Y-%m-%d").to_string();
    let snapshot_label = short_date(today);
    let offset_secs = Local::now().offset().local_minus_utc();
    let timezone = format_utc_offset(offset_secs);
    let tz_abbr = if offset_secs == 5 * 3600 {
        "PKT".to_string()
    } else {
        timezone.clone()
    };
    let last_event = match last_event_ts.and_then(|ts| Local.timestamp_millis_opt(ts).single()) {
        Some(dt) => format!(
            "{} · {:02}:{:02} {}",
            short_date(dt.date_naive()),
            dt.hour(),
            dt.minute(),
            tz_abbr
        ),
        None => "No events yet".to_string(),
    };

    let all_metric = all_agg.total.metric();
    let meta = Meta {
        app: "token-usage".to_string(),
        title: "AI Token Usage".to_string(),
        snapshot_date: snapshot_date.clone(),
        snapshot_label,
        timezone,
        tz_abbr,
        today: snapshot_date.clone(),
        range,
        last_event,
        active_days,
        variants_total: variant_rows.len(),
        variants_free: variant_rows
            .iter()
            .filter(|variant| variant.metric.cost_state == "free")
            .count(),
        variants_unknown: variant_rows
            .iter()
            .filter(|variant| variant.metric.cost_state == "unknown")
            .count(),
        variants_partial: variant_rows
            .iter()
            .filter(|variant| variant.metric.cost_state == "partial")
            .count(),
        priced_tokens: all_agg.total.rated_tokens,
        unpriced_tokens: all_agg.total.unpriced_tokens,
        priced_share: all_metric.coverage,
        unpriced_variants,
        warnings: info.warnings.clone(),
        scanned: info.scanned.clone(),
        database_path: info.database_path.clone(),
        prices_path: info.prices_path.clone(),
    };

    Snapshot {
        periods: Periods {
            today: today_agg.finish(),
            month: month_agg.finish(),
            all: all_agg.finish(),
        },
        models: model_rows,
        daily,
        peak,
        variants: variant_rows,
        today: snapshot_date,
        meta,
    }
}

fn date_range(days: &BTreeMap<NaiveDate, DayAgg>) -> RangeInfo {
    let range_for = |tool: &str| -> Option<[String; 2]> {
        let mut first: Option<NaiveDate> = None;
        let mut last: Option<NaiveDate> = None;
        for (date, day) in days {
            let tokens = if tool == "opencode" {
                day.opencode
            } else {
                day.workbuddy
            };
            if tokens > 0 {
                if first.is_none() {
                    first = Some(*date);
                }
                last = Some(*date);
            }
        }
        match (first, last) {
            (Some(start), Some(end)) => Some([
                start.format("%Y-%m-%d").to_string(),
                end.format("%Y-%m-%d").to_string(),
            ]),
            _ => None,
        }
    };
    RangeInfo {
        opencode: range_for("opencode"),
        workbuddy: range_for("workbuddy"),
    }
}

fn short_date(date: NaiveDate) -> String {
    format!(
        "{} {} {}",
        date.day(),
        MONTHS_SHORT[date.month0() as usize],
        date.year()
    )
}

fn format_utc_offset(offset_secs: i32) -> String {
    let sign = if offset_secs < 0 { '-' } else { '+' };
    let abs = offset_secs.abs();
    format!("UTC{}{:02}:{:02}", sign, abs / 3600, (abs % 3600) / 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn event(
        tool: &str,
        request_id: &str,
        dt: chrono::DateTime<Local>,
        model_key: &str,
        model_name: &str,
        variant_key: &str,
        new_input: i64,
        cache_read: i64,
        output: i64,
        reasoning: i64,
    ) -> UsageEvent {
        UsageEvent {
            tool: tool.to_string(),
            request_id: request_id.to_string(),
            ts_ms: dt.timestamp_millis(),
            model_key: model_key.to_string(),
            model_name: model_name.to_string(),
            variant_key: variant_key.to_string(),
            new_input,
            cache_read,
            cache_write: 0,
            output,
            reasoning,
        }
    }

    fn local_date(year: i32, month: u32, day: u32) -> chrono::DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, 12, 0, 0)
            .single()
            .expect("valid local date")
    }

    #[test]
    fn builds_periods_apps_days_and_models() {
        let today = local_date(2026, 12, 24);
        let today_date = today.date_naive();
        let prices = PriceBook::default();
        let events = vec![
            event(
                "workbuddy",
                "wb-1",
                today,
                "deepseek-v4.1-flash",
                "DeepSeek V4.1 Flash",
                "workbuddy/deepseek-v4.1-flash",
                1_000,
                2_000,
                300,
                200,
            ),
            event(
                "opencode",
                "oc-1",
                local_date(2026, 12, 2),
                "deepseek-v4.1-flash",
                "DeepSeek V4.1 Flash",
                "opencode/opencode/deepseek-v4.1-flash-free",
                500,
                1_500,
                100,
                0,
            ),
            event(
                "workbuddy",
                "wb-2",
                local_date(2026, 11, 17),
                "hy4-flash",
                "HY4 Flash",
                "workbuddy/hy4flash-free",
                400,
                1_600,
                50,
                50,
            ),
        ];

        let snapshot = build(&events, &prices, today_date, &BuildInfo::default());

        assert_eq!(snapshot.periods.today.total.requests, 1);
        assert_eq!(snapshot.periods.today.total.tokens, 3_500);
        assert_eq!(snapshot.periods.today.workbuddy.tokens, 3_500);
        assert_eq!(snapshot.periods.month.total.requests, 2);
        assert_eq!(snapshot.periods.month.total.tokens, 5_600);
        assert_eq!(snapshot.periods.all.total.requests, 3);
        assert_eq!(snapshot.periods.all.total.tokens, 7_700);
        assert_eq!(snapshot.periods.all.opencode.tokens, 2_100);

        assert_eq!(snapshot.daily.len(), 3);
        assert_eq!(snapshot.daily[0].date, "2026-11-17");
        assert_eq!(snapshot.daily[0].metric.tokens, 2_100);
        assert_eq!(snapshot.daily[2].date, "2026-12-24");
        assert_eq!(snapshot.daily[2].workbuddy, 3_500);

        assert_eq!(snapshot.models.len(), 2);
        assert_eq!(snapshot.models[0].model_name, "DeepSeek V4.1 Flash");
        assert_eq!(snapshot.models[0].metric.tokens, 5_600);
        assert_eq!(snapshot.models[0].tool_tokens.opencode, 2_100);
        assert_eq!(snapshot.models[0].tool_tokens.workbuddy, 3_500);
        assert_eq!(snapshot.models[0].variants.len(), 2);

        let peak = snapshot.peak.expect("peak day");
        assert_eq!(peak.date, "2026-12-24");
        assert_eq!(peak.metric.tokens, 3_500);
        assert_eq!(peak.workbuddy, 3_500);

        // Zero-token events are ignored rather than creating empty peers.
        let mut ignored = vec![event(
            "workbuddy",
            "zero",
            today + Duration::hours(1),
            "zero-model",
            "Zero Model",
            "workbuddy/zero",
            0,
            0,
            0,
            0,
        )];
        ignored.extend(events.clone());
        let filtered = build(&ignored, &prices, today_date, &BuildInfo::default());
        assert_eq!(filtered.periods.all.total.requests, 3);
        assert_eq!(filtered.models.len(), 2);
    }

    #[test]
    fn classifies_free_known_partial_and_unknown_costs() {
        let day = local_date(2026, 12, 24);
        let prices = PriceBook::from_toml(
            r#"[rates."wb/free"]
input = 0.0
cache_read = 0.0
cache_write = 0.0
output = 0.0

[rates."wb/paid"]
input = 1.0
cache_read = 0.0
output = 2.0
"#,
        )
        .unwrap();
        let today = day.date_naive();
        let events = vec![
            event(
                "workbuddy",
                "free",
                day,
                "free-model",
                "Free Model",
                "wb/free",
                1_000,
                0,
                0,
                0,
            ),
            event(
                "workbuddy",
                "paid",
                day,
                "paid-model",
                "Paid Model",
                "wb/paid",
                1_000_000,
                0,
                500_000,
                0,
            ),
            event(
                "workbuddy",
                "unpriced",
                day,
                "paid-model",
                "Paid Model",
                "wb/unpriced",
                1_000_000,
                0,
                0,
                0,
            ),
        ];

        let snapshot = build(&events, &prices, today, &BuildInfo::default());
        assert_eq!(snapshot.periods.all.total.cost_state, "partial");
        assert_eq!(snapshot.periods.all.total.known_cost, 2.0);
        // 1,501,000 rated tokens (free + paid) / 2,501,000 total = 60.0%.
        assert_eq!(snapshot.periods.all.total.coverage, 60.0);

        let free = snapshot
            .variants
            .iter()
            .find(|variant| variant.variant_key == "wb/free")
            .unwrap();
        assert_eq!(free.metric.cost_state, "free");
        assert_eq!(free.metric.coverage, 100.0);
        assert!(free.free_rule);

        let paid = snapshot
            .variants
            .iter()
            .find(|variant| variant.variant_key == "wb/paid")
            .unwrap();
        assert_eq!(paid.metric.cost_state, "known");
        assert_eq!(paid.metric.known_cost, 2.0);
        assert_eq!(paid.rates.get("input"), Some(&1.0));

        let unpriced = snapshot
            .variants
            .iter()
            .find(|variant| variant.variant_key == "wb/unpriced")
            .unwrap();
        assert_eq!(unpriced.metric.cost_state, "unknown");
        assert_eq!(unpriced.metric.coverage, 0.0);
        assert!(!unpriced.free_rule);

        let only_free = build(&events[..1], &prices, today, &BuildInfo::default());
        assert_eq!(only_free.periods.all.total.cost_state, "free");
        let only_unknown = build(&events[2..], &prices, today, &BuildInfo::default());
        assert_eq!(only_unknown.periods.all.total.cost_state, "unknown");
    }

    #[test]
    fn handles_empty_stored_events_without_placeholders() {
        let today = local_date(2026, 12, 24).date_naive();
        let prices = PriceBook::from_toml(
            r#"[rates."wb/free"]
input = 0.0
cache_read = 0.0
cache_write = 0.0
output = 0.0
"#,
        )
        .unwrap();
        let snapshot = build(&[], &prices, today, &BuildInfo::default());

        assert_eq!(snapshot.periods.all.total.tokens, 0);
        assert_eq!(snapshot.periods.all.total.cost_state, "unknown");
        assert_eq!(snapshot.periods.all.total.coverage, 0.0);
        assert!(snapshot.models.is_empty());
        assert!(snapshot.daily.is_empty());
        assert!(snapshot.variants.is_empty());
        assert!(snapshot.peak.is_none());
        assert_eq!(snapshot.meta.active_days, 0);
        assert_eq!(snapshot.meta.variants_total, 0);
        assert_eq!(snapshot.meta.priced_tokens, 0);
        assert_eq!(snapshot.meta.unpriced_tokens, 0);
        assert_eq!(snapshot.meta.last_event, "No events yet");
        assert!(snapshot.meta.range.opencode.is_none());
        assert!(snapshot.meta.range.workbuddy.is_none());
        assert_eq!(snapshot.today, "2026-12-24");
        assert_eq!(snapshot.meta.snapshot_label, "24 Dec 2026");
    }

    #[test]
    fn serializes_flat_rows_and_exposes_metadata_and_merge_details() {
        let day = local_date(2026, 12, 24);
        let prices = PriceBook::from_toml(
            r#"[rates."wb/hy4-free"]
input = 0.0
cache_read = 0.0
cache_write = 0.0
output = 0.0
"#,
        )
        .unwrap();
        let events = vec![
            event(
                "workbuddy",
                "a",
                day,
                "hy4",
                "HY4",
                "wb/hy4-free",
                100,
                0,
                0,
                0,
            ),
            event(
                "opencode",
                "b",
                day - Duration::days(1),
                "hy4",
                "HY4",
                "oc/hy4-paid",
                900,
                0,
                0,
                0,
            ),
        ];
        let info = BuildInfo {
            warnings: vec!["OpenCode source unavailable".to_string()],
            scanned: ScanInfo {
                opencode: 24,
                workbuddy: 3,
                stored: 27,
            },
            database_path: Some("usage.db".to_string()),
            prices_path: Some("prices.toml".to_string()),
        };
        let snapshot = build(&events, &prices, day.date_naive(), &info);

        let model = &snapshot.models[0];
        assert_eq!(model.variants.len(), 2);
        assert_eq!(model.tool_tokens.opencode, 900);
        assert_eq!(model.tool_tokens.workbuddy, 100);
        assert_eq!(model.metric.coverage, 10.0);
        assert_eq!(snapshot.meta.variants_total, 2);
        assert_eq!(snapshot.meta.variants_free, 1);
        assert_eq!(snapshot.meta.variants_unknown, 1);
        assert_eq!(snapshot.meta.variants_partial, 0);
        assert_eq!(snapshot.meta.priced_tokens, 100);
        assert_eq!(snapshot.meta.unpriced_tokens, 900);
        assert_eq!(snapshot.meta.priced_share, 10.0);
        assert_eq!(snapshot.meta.unpriced_variants.len(), 1);
        assert_eq!(snapshot.meta.unpriced_variants[0].variant_key, "oc/hy4-paid");
        assert_eq!(snapshot.meta.warnings, vec!["OpenCode source unavailable"]);
        assert_eq!(snapshot.meta.scanned.stored, 27);
        assert_eq!(snapshot.meta.database_path.as_deref(), Some("usage.db"));
        assert_eq!(snapshot.meta.range.opencode, Some([
            "2026-12-23".to_string(),
            "2026-12-23".to_string()
        ]));
        assert_eq!(snapshot.meta.range.workbuddy, Some([
            "2026-12-24".to_string(),
            "2026-12-24".to_string()
        ]));
        assert!(snapshot.meta.last_event.starts_with("24 Dec 2026 · "));

        let value = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(value["models"][0]["tokens"], 1000);
        assert_eq!(value["daily"][0]["date"], "2026-12-23");
        assert_eq!(value["daily"][0]["tokens"], 900);
        assert!(value["models"][0].get("metric").is_none());
    }
}
