use std::collections::BTreeSet;
use std::env;
use std::path::PathBuf;

use chrono::Local;
use token_usage::{opencode, prices, report, store::Store, workbuddy, Result};

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let home = match env::var_os("USERPROFILE") {
        Some(value) => PathBuf::from(value),
        None => return Err("USERPROFILE is not set".into()),
    };
    let appdata = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("AppData").join("Roaming"));
    let localdata = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("AppData").join("Local"));
    let db_path = localdata.join("token-usage").join("usage.db");
    let config_path = appdata.join("token-usage").join("prices.toml");

    let mut source_events = Vec::new();

    let opencode_path = home
        .join(".local")
        .join("share")
        .join("opencode")
        .join("opencode.db");
    let mut opencode_count = 0usize;
    if opencode_path.is_file() {
        match opencode::scan(&opencode_path) {
            Ok(events) => {
                opencode_count = events.len();
                source_events.extend(events);
            }
            Err(error) => eprintln!(
                "warning: OpenCode scan failed for {}: {error}",
                opencode_path.display()
            ),
        }
    } else {
        eprintln!(
            "warning: OpenCode database not found: {}",
            opencode_path.display()
        );
    }

    let workbuddy_roots = workbuddy::default_roots(&home);
    let mut workbuddy_count = 0usize;
    if workbuddy_roots.is_empty() {
        eprintln!(
            "warning: no WorkBuddy projects directory found under {}",
            home.display()
        );
    } else {
        let scanned = workbuddy::scan_roots(&workbuddy_roots);
        for warning in scanned.warnings {
            eprintln!("warning: WorkBuddy: {warning}");
        }
        workbuddy_count = scanned.events.len();
        source_events.extend(scanned.events);
    }

    let mut store = Store::open(&db_path)?;
    store.upsert(&source_events)?;
    let events = store.events()?;
    let variants = store.variants()?;
    prices::ensure_config(&config_path, &variants)?;
    let price_book = prices::PriceBook::load(&config_path)?;

    let now = Local::now();
    let text = report::render(&events, &price_book, now.date_naive(), &now.offset().to_string());
    print!("{text}");

    let unpriced: BTreeSet<&str> = events
        .iter()
        .filter(|event| price_book.cost(event).is_none())
        .map(|event| event.variant_key.as_str())
        .collect();
    if !unpriced.is_empty() {
        println!(
            "Unpriced variants (add rates to {}):",
            config_path.display()
        );
        for variant_key in unpriced {
            println!("  {variant_key}");
        }
    }

    println!(
        "\nIngested {opencode_count} OpenCode + {workbuddy_count} WorkBuddy records this run; {} requests stored.",
        events.len()
    );
    println!("Database: {}", db_path.display());
    println!("Config:   {}", config_path.display());
    Ok(())
}
