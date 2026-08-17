use rusqlite::{Connection, params};

use crate::{
    review::queue::QueuedCard,
    srs::{self, Rating},
};

pub fn start_session(conn: &Connection, now: i64) -> rusqlite::Result<i64> {
    conn.execute(
        "
        INSERT INTO sessions (mode, started_at) VALUES ('flashcard', ?1)",
        params![now],
    )?;

    Ok(conn.last_insert_rowid())
}

pub fn end_session(conn: &Connection, session_id: i64, now: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sessions SET ended_at = ?1 WHERE id = ?2",
        params![now, session_id],
    )?;

    Ok(())
}

pub fn record_answer(
    conn: &Connection,
    card: &QueuedCard,
    rating: Rating,
    session_id: i64,
    now: i64,
) -> rusqlite::Result<()> {
    let before = card.schedules().then_some(card.state);
    let after = before.map(|state| srs::schedule(state, rating));

    let batch = conn.unchecked_transaction()?;

    if let Some(after) = after {
        conn.execute(
            "
            UPDATE cards SET due_at = ?1, interval = ?2, ease = ?3, reviews = ?4, sense_cursor = sense_cursor + 1
            WHERE id = ?5
            ",
            params![
                srs::due_at(now, after.interval),
                after.interval,
                after.ease,
                after.reviews,
                card.card_id
            ],
        )?;
    }

    conn.execute(
        "
      INSERT INTO review_log
          (card_id, session_id, reviewed_at, rating,
           interval_before, interval_after, ease_before, ease_after)
      VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
          ",
        params![
            card.card_id,
            session_id,
            now,
            rating.code(),
            before.map(|state| state.interval),
            after.map(|state| state.interval),
            before.map(|state| state.ease),
            after.map(|state| state.ease)
        ],
    )?;

    batch.commit()?;

    Ok(())
}
