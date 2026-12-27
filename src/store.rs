use std::fs;
use std::path::Path;

use rusqlite::{params, Connection};

use crate::model::UsageEvent;
use crate::Result;

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let store = Self {
            conn: Connection::open(path)?,
        };
        store.init()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let store = Self {
            conn: Connection::open_in_memory()?,
        };
        store.init()?;
        Ok(store)
    }

    fn init(&self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS usage_events (
                tool TEXT NOT NULL,
                request_id TEXT NOT NULL,
                ts_ms INTEGER NOT NULL,
                model_key TEXT NOT NULL,
                model_name TEXT NOT NULL,
                variant_key TEXT NOT NULL,
                new_input INTEGER NOT NULL,
                cache_read INTEGER NOT NULL,
                cache_write INTEGER NOT NULL,
                output INTEGER NOT NULL,
                reasoning INTEGER NOT NULL,
                PRIMARY KEY (tool, request_id)
            );",
        )?;
        Ok(())
    }

    pub fn upsert(&mut self, events: &[UsageEvent]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO usage_events (
                    tool, request_id, ts_ms, model_key, model_name, variant_key,
                    new_input, cache_read, cache_write, output, reasoning
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(tool, request_id) DO UPDATE SET
                    ts_ms = excluded.ts_ms,
                    model_key = excluded.model_key,
                    model_name = excluded.model_name,
                    variant_key = excluded.variant_key,
                    new_input = excluded.new_input,
                    cache_read = excluded.cache_read,
                    cache_write = excluded.cache_write,
                    output = excluded.output,
                    reasoning = excluded.reasoning",
            )?;
            for event in events {
                stmt.execute(params![
                    &event.tool,
                    &event.request_id,
                    event.ts_ms,
                    &event.model_key,
                    &event.model_name,
                    &event.variant_key,
                    event.new_input,
                    event.cache_read,
                    event.cache_write,
                    event.output,
                    event.reasoning,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn events(&self) -> Result<Vec<UsageEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT tool, request_id, ts_ms, model_key, model_name, variant_key,
                    new_input, cache_read, cache_write, output, reasoning
             FROM usage_events
             ORDER BY ts_ms, tool, request_id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(UsageEvent {
                tool: row.get(0)?,
                request_id: row.get(1)?,
                ts_ms: row.get(2)?,
                model_key: row.get(3)?,
                model_name: row.get(4)?,
                variant_key: row.get(5)?,
                new_input: row.get(6)?,
                cache_read: row.get(7)?,
                cache_write: row.get(8)?,
                output: row.get(9)?,
                reasoning: row.get(10)?,
            })
        })?;

        let mut events = Vec::new();
        for row in rows {
            events.push(row?);
        }
        Ok(events)
    }

    /// Distinct `(model_name, model_key)` pairs currently stored.
    pub fn models(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT model_name, model_key
             FROM usage_events
             ORDER BY model_name, model_key",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut models = Vec::new();
        for row in rows {
            models.push(row?);
        }
        Ok(models)
    }

    /// Distinct `(model_name, variant_key)` pairs currently stored.
    pub fn variants(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT model_name, variant_key
             FROM usage_events
             ORDER BY model_name, variant_key",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut variants = Vec::new();
        for row in rows {
            variants.push(row?);
        }
        Ok(variants)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event() -> UsageEvent {
        UsageEvent {
            tool: "workbuddy".to_string(),
            request_id: "m-1".to_string(),
            ts_ms: 1_793_538_242_224,
            model_key: "deepseek-v4.1-flash".to_string(),
            model_name: "DeepSeek V4.1 Flash".to_string(),
            variant_key: "workbuddy/deepseek-v4.1-flash".to_string(),
            new_input: 781,
            cache_read: 41984,
            cache_write: 0,
            output: 684,
            reasoning: 459,
        }
    }

    #[test]
    fn store_upsert_is_idempotent_and_keeps_events() {
        let mut store = Store::open_in_memory().unwrap();
        let event = sample_event();

        store.upsert(std::slice::from_ref(&event)).unwrap();
        store.upsert(&[event.clone()]).unwrap();

        let events = store.events().unwrap();
        assert_eq!(events, vec![event]);
        assert_eq!(
            store.variants().unwrap(),
            vec![(
                "DeepSeek V4.1 Flash".to_string(),
                "workbuddy/deepseek-v4.1-flash".to_string()
            )]
        );
    }
}
