use std::path::Path;
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};

use crate::error::{AppError, AppResult};
use crate::models::HistoryEntry;
use crate::paths;

/// SQLite-backed usage tracking for ranking.
pub struct HistoryStore {
    conn: Mutex<Connection>,
}

impl HistoryStore {
    pub fn open_default() -> AppResult<Self> {
        let path = paths::history_db()?;
        Self::open(&path)
    }

    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path)
            .map_err(|e| AppError::History(format!("open db: {e}")))?;

        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS history (
                command_id TEXT PRIMARY KEY NOT NULL,
                execution_count INTEGER NOT NULL DEFAULT 0,
                last_executed TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_history_count ON history(execution_count DESC);
            CREATE INDEX IF NOT EXISTS idx_history_last ON history(last_executed DESC);
            "#,
        )
        .map_err(|e| AppError::History(format!("migrate: {e}")))?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn record_execution(&self, command_id: &str) -> AppResult<HistoryEntry> {
        let now = Utc::now();
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::History("history lock poisoned".into()))?;

        conn.execute(
            r#"
            INSERT INTO history (command_id, execution_count, last_executed)
            VALUES (?1, 1, ?2)
            ON CONFLICT(command_id) DO UPDATE SET
                execution_count = execution_count + 1,
                last_executed = excluded.last_executed
            "#,
            params![command_id, now.to_rfc3339()],
        )
        .map_err(|e| AppError::History(format!("record: {e}")))?;

        self.get_locked(&conn, command_id)?
            .ok_or_else(|| AppError::History("missing row after insert".into()))
    }

    #[allow(dead_code)]
    pub fn get(&self, command_id: &str) -> AppResult<Option<HistoryEntry>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::History("history lock poisoned".into()))?;
        self.get_locked(&conn, command_id)
    }

    fn get_locked(&self, conn: &Connection, command_id: &str) -> AppResult<Option<HistoryEntry>> {
        let mut stmt = conn
            .prepare(
                "SELECT command_id, execution_count, last_executed FROM history WHERE command_id = ?1",
            )
            .map_err(|e| AppError::History(format!("prepare: {e}")))?;

        let mut rows = stmt
            .query(params![command_id])
            .map_err(|e| AppError::History(format!("query: {e}")))?;

        if let Some(row) = rows
            .next()
            .map_err(|e| AppError::History(format!("row: {e}")))?
        {
            Ok(Some(map_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn all(&self) -> AppResult<Vec<HistoryEntry>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::History("history lock poisoned".into()))?;

        let mut stmt = conn
            .prepare(
                "SELECT command_id, execution_count, last_executed FROM history ORDER BY execution_count DESC",
            )
            .map_err(|e| AppError::History(format!("prepare: {e}")))?;

        let rows = stmt
            .query_map([], |row| {
                let command_id: String = row.get(0)?;
                let execution_count: u64 = row.get(1)?;
                let last_executed: String = row.get(2)?;
                Ok((command_id, execution_count, last_executed))
            })
            .map_err(|e| AppError::History(format!("query_map: {e}")))?;

        let mut out = Vec::new();
        for row in rows {
            let (command_id, execution_count, last_executed) =
                row.map_err(|e| AppError::History(format!("row: {e}")))?;
            let last_executed = parse_ts(&last_executed)?;
            out.push(HistoryEntry {
                command_id,
                execution_count,
                last_executed,
            });
        }
        Ok(out)
    }

    pub fn stats_map(&self) -> AppResult<std::collections::HashMap<String, HistoryEntry>> {
        Ok(self
            .all()?
            .into_iter()
            .map(|e| (e.command_id.clone(), e))
            .collect())
    }
}

fn map_row(row: &rusqlite::Row<'_>) -> AppResult<HistoryEntry> {
    let command_id: String = row
        .get(0)
        .map_err(|e| AppError::History(format!("col0: {e}")))?;
    let execution_count: u64 = row
        .get(1)
        .map_err(|e| AppError::History(format!("col1: {e}")))?;
    let last_executed: String = row
        .get(2)
        .map_err(|e| AppError::History(format!("col2: {e}")))?;
    Ok(HistoryEntry {
        command_id,
        execution_count,
        last_executed: parse_ts(&last_executed)?,
    })
}

fn parse_ts(raw: &str) -> AppResult<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| AppError::History(format!("bad timestamp '{raw}': {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn records_and_increments_usage() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("history.db");
        let store = HistoryStore::open(&db).unwrap();

        let first = store.record_execution("static:pwsh").unwrap();
        assert_eq!(first.execution_count, 1);

        let second = store.record_execution("static:pwsh").unwrap();
        assert_eq!(second.execution_count, 2);
        assert!(second.last_executed >= first.last_executed);
    }
}
