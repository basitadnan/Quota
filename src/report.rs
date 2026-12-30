use std::collections::BTreeMap;

use chrono::{Datelike, Local, NaiveDate, TimeZone};

use crate::model::UsageEvent;
use crate::prices::PriceBook;

#[derive(Debug, Clone, Default)]
pub struct Totals {
    pub requests: u64,
    pub new_input: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub output: i64,
    pub reasoning: i64,
    known_cost: f64,
    has_unknown_cost: bool,
}

impl Totals {
    pub fn add(&mut self, event: &UsageEvent, cost: Option<f64>) {
        self.requests += 1;
        self.new_input += event.new_input;
        self.cache_read += event.cache_read;
        self.cache_write += event.cache_write;
        self.output += event.output;
        self.reasoning += event.reasoning;
        match cost {
            Some(cost) => self.known_cost += cost,
            None => self.has_unknown_cost = true,
        }
    }

    pub fn total_tokens(&self) -> i64 {
        self.new_input + self.cache_read + self.cache_write + self.output + self.reasoning
    }

    pub fn cost_str(&self) -> String {
        if self.has_unknown_cost {
            if self.known_cost > 0.0 {
                format!("${:.4} + unknown", self.known_cost)
            } else {
                "unknown".to_string()
            }
        } else {
            format!("${:.4}", self.known_cost)
        }
    }
}

#[derive(Default)]
struct Agg {
    opencode: Totals,
    workbuddy: Totals,
    zcode: Totals,
    total: Totals,
}

impl Agg {
    fn add(&mut self, event: &UsageEvent, cost: Option<f64>) {
        self.total.add(event, cost);
        match event.tool.as_str() {
            "opencode" => self.opencode.add(event, cost),
            "workbuddy" => self.workbuddy.add(event, cost),
            "zcode" => self.zcode.add(event, cost),
            _ => {}
        }
    }
}

pub fn render(events: &[UsageEvent], prices: &PriceBook, today: NaiveDate, offset: &str) -> String {
    let mut today_agg = Agg::default();
    let mut month_agg = Agg::default();
    let mut all_agg = Agg::default();
    let mut models: BTreeMap<String, (String, Totals)> = BTreeMap::new();
    let mut days: BTreeMap<NaiveDate, Totals> = BTreeMap::new();

    for event in events {
        let Some(local) = Local.timestamp_millis_opt(event.ts_ms).single() else {
            continue;
        };
        let date = local.date_naive();
        let cost = prices.cost(event);

        all_agg.add(event, cost);
        days.entry(date).or_default().add(event, cost);
        let (_, model_totals) = models
            .entry(event.model_key.clone())
            .or_insert_with(|| (event.model_name.clone(), Totals::default()));
        model_totals.add(event, cost);
        if date == today {
            today_agg.add(event, cost);
        }
        if date.year() == today.year() && date.month() == today.month() {
            month_agg.add(event, cost);
        }
    }

    let mut out = String::new();
    out.push_str(&format!(
        "QUOTA  (local time UTC{offset}, today {today})\n"
    ));
    out.push_str("Estimated cost uses built-in model list prices overridden by prices.toml; unknown means no rate is available for that model.\n");
    out.push_str("Total = new input + cache read + cache write + output (excluding reasoning) + reasoning.\n\n");

    let headers = [
        "Tool",
        "Requests",
        "New input",
        "Cache read",
        "Cache write",
        "Output",
        "Reasoning",
        "Total tokens",
        "Est. cost",
    ];
    let periods = [
        (format!("TODAY ({today})"), &today_agg),
        (
            format!("THIS MONTH ({}-{:02})", today.year(), today.month()),
            &month_agg,
        ),
        ("ALL TIME".to_string(), &all_agg),
    ];
    for (label, agg) in periods {
        out.push_str(&format!("== {label} ==\n"));
        let rows = vec![
            tool_row("OpenCode", &agg.opencode),
            tool_row("WorkBuddy", &agg.workbuddy),
            tool_row("ZCode", &agg.zcode),
            tool_row("Total", &agg.total),
        ];
        out.push_str(&render_table(&headers, &rows));
        out.push('\n');
    }

    out.push_str("== ALL TIME BY MODEL ==\n");
    let mut model_rows: Vec<(String, String, Totals)> = models
        .into_iter()
        .map(|(key, (name, totals))| (key, name, totals))
        .collect();
    model_rows.sort_by(|a, b| {
        b.2.total_tokens()
            .cmp(&a.2.total_tokens())
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.0.cmp(&b.0))
    });
    let model_headers = [
        "Model",
        "Requests",
        "New input",
        "Cache read",
        "Cache write",
        "Output",
        "Reasoning",
        "Total tokens",
        "Est. cost",
    ];
    let model_table_rows: Vec<Vec<String>> = model_rows
        .iter()
        .map(|(_, name, totals)| tool_row(name, totals))
        .collect();
    if model_table_rows.is_empty() {
        out.push_str("(no usage yet)\n\n");
    } else {
        out.push_str(&render_table(&model_headers, &model_table_rows));
        out.push('\n');
    }

    out.push_str("== PEAK USAGE DAY (all time, local date) ==\n");
    if let Some((date, totals)) = days.iter().max_by(|(date_a, totals_a), (date_b, totals_b)| {
        totals_a
            .total_tokens()
            .cmp(&totals_b.total_tokens())
            .then_with(|| date_b.cmp(date_a))
    }) {
        out.push_str(&format!(
            "{date}: {} tokens, estimated cost {}\n",
            fmt_num(totals.total_tokens()),
            totals.cost_str()
        ));
    } else {
        out.push_str("(no usage yet)\n");
    }

    out
}

fn tool_row(label: &str, totals: &Totals) -> Vec<String> {
    vec![
        label.to_string(),
        totals.requests.to_string(),
        fmt_num(totals.new_input),
        fmt_num(totals.cache_read),
        fmt_num(totals.cache_write),
        fmt_num(totals.output),
        fmt_num(totals.reasoning),
        fmt_num(totals.total_tokens()),
        totals.cost_str(),
    ]
}

fn render_table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let column_count = headers.len();
    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for row in rows {
        for (index, cell) in row.iter().enumerate().take(column_count) {
            widths[index] = widths[index].max(cell.chars().count());
        }
    }

    let mut out = String::new();
    for (index, header) in headers.iter().enumerate() {
        if index == 0 {
            out.push_str(&format!("{:<width$}", header, width = widths[index]));
        } else {
            out.push_str(&format!("  {:>width$}", header, width = widths[index]));
        }
    }
    out.push('\n');
    for row in rows {
        for index in 0..column_count {
            let cell = row.get(index).map(String::as_str).unwrap_or("");
            if index == 0 {
                out.push_str(&format!("{:<width$}", cell, width = widths[index]));
            } else {
                out.push_str(&format!("  {:>width$}", cell, width = widths[index]));
            }
        }
        out.push('\n');
    }
    out
}

fn fmt_num(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let length = digits.len();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (length - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    if value < 0 {
        format!("-{out}")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_grouped_numbers() {
        assert_eq!(fmt_num(0), "0");
        assert_eq!(fmt_num(999), "999");
        assert_eq!(fmt_num(1_000), "1,000");
        assert_eq!(fmt_num(1_975_072_020), "1,975,072,020");
        assert_eq!(fmt_num(-1_234_567), "-1,234,567");
    }

    #[test]
    fn aggregates_mixed_known_and_unknown_costs() {
        let event = UsageEvent {
            tool: "workbuddy".to_string(),
            request_id: "r".to_string(),
            ts_ms: 0,
            model_key: "deepseek-v4.1-flash".to_string(),
            model_name: "DeepSeek V4.1 Flash".to_string(),
            variant_key: "v".to_string(),
            new_input: 1,
            cache_read: 0,
            cache_write: 0,
            output: 0,
            reasoning: 0,
        };
        let mut totals = Totals::default();
        totals.add(&event, Some(0.5));
        assert_eq!(totals.cost_str(), "$0.5000");
        totals.add(&event, None);
        assert_eq!(totals.cost_str(), "$0.5000 + unknown");

        let mut unknown_only = Totals::default();
        unknown_only.add(&event, None);
        assert_eq!(unknown_only.cost_str(), "unknown");
    }
}
