pub mod ingest;
pub mod model;
pub mod opencode;
pub mod paths;
pub mod prices;
pub mod report;
pub mod snapshot;
pub mod store;
pub mod workbuddy;
pub mod zcode;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
