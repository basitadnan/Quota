use std::collections::BTreeSet;

use chrono::Local;
use quota::{ingest, paths::AppPaths, report, Result};

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let paths = AppPaths::discover()?;
    let outcome = ingest::refresh(&paths, true)?;

    for warning in &outcome.report.warnings {
        eprintln!("warning: {warning}");
    }

    let now = Local::now();
    let text = report::render(
        &outcome.events,
        &outcome.prices,
        now.date_naive(),
        &now.offset().to_string(),
    );
    print!("{text}");

    let unpriced: BTreeSet<&str> = outcome
        .events
        .iter()
        .filter(|event| outcome.prices.cost(event).is_none())
        .map(|event| event.model_key.as_str())
        .collect();
    if !unpriced.is_empty() {
        println!(
            "Unpriced models (add rates to {}):",
            paths.prices_path.display()
        );
        for model_key in unpriced {
            println!("  {model_key}");
        }
    }

    println!(
        "\nIngested {} OpenCode + {} WorkBuddy + {} ZCode records this run; {} requests stored.",
        outcome.report.opencode_count,
        outcome.report.workbuddy_count,
        outcome.report.zcode_count,
        outcome.report.stored_count
    );
    println!("Database: {}", paths.database_path.display());
    println!("Config:   {}", paths.prices_path.display());
    Ok(())
}
