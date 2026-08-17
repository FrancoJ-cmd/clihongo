use rusqlite::Connection;

use crate::{migrations, utils::paths::db_path};

pub fn init() -> Result<Connection, Box<dyn std::error::Error>> {
    let mut conn = Connection::open(db_path().unwrap())?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA temp_store = MEMORY;",
    )?;
    migrations::run(&mut conn)?;
    Ok(conn)
}
