use rusqlite::{Connection, OptionalExtension, params};

use crate::utils::time::now_unix;

pub fn is_complete(conn: &Connection, key: &str) -> rusqlite::Result<bool> {
    let completed: Option<i64> = conn
        .query_row(
            "SELECT completed_at FROM intros WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(completed.is_some())
}

pub fn mark_complete(conn: &Connection, key: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO intros (key, completed_at) VALUES (?1, ?2)",
        params![key, now_unix()],
    )?;
    Ok(())
}
