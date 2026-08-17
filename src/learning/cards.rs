use rusqlite::{Connection, params};

use crate::utils::time::now_unix;

pub fn word_is_learned(conn: &Connection, word_id: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE word_id = ?1)",
        params![word_id],
        |row| row.get(0),
    )
}

pub fn insert_word_cards(conn: &Connection, word_id: i64) -> rusqlite::Result<()> {
    let now = now_unix();

    let batch = conn.unchecked_transaction()?;

    let mut stmt = conn.prepare(
        "INSERT INTO cards (card_type, word_id, prompt_side, answer_side, due_at, created_at)
         VALUES ('word', ?1, ?2, ?3, ?4, ?4)",
    )?;

    stmt.execute(params![word_id, "character", "meaning", now])?;
    stmt.execute(params![word_id, "character", "romaji", now])?;

    batch.commit()?;

    Ok(())
}

pub fn sentence_is_learned(conn: &Connection, sentence_id: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE sentence_id = ?1)",
        params![sentence_id],
        |row| row.get(0),
    )
}

pub fn insert_sentence_card(conn: &Connection, sentence_id: i64) -> rusqlite::Result<()> {
    let now = now_unix();
    conn.execute(
        "INSERT INTO cards (card_type, sentence_id, prompt_side, answer_side, due_at, created_at)
         VALUES ('sentence_translate', ?1, 'sentence', 'translation', ?2, ?2)",
        params![sentence_id, now],
    )?;
    Ok(())
}

pub fn kana_is_learned(conn: &Connection, kana_id: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE kana_id = ?1)",
        params![kana_id],
        |row| row.get(0),
    )
}

pub fn insert_kana_card(conn: &Connection, kana_id: i64, kana_type: &str) -> rusqlite::Result<()> {
    let card_type = if kana_type == "hiragana" {
        "hiragana"
    } else {
        "katakana"
    };
    let now = now_unix();
    conn.execute(
        "INSERT INTO cards (card_type, kana_id, prompt_side, answer_side, due_at, created_at)
         VALUES (?1, ?2, 'character', 'romaji', ?3, ?3)",
        params![card_type, kana_id, now],
    )?;
    Ok(())
}

pub fn kanji_is_learned(conn: &Connection, kanji_id: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE kanji_id = ?1)",
        params![kanji_id],
        |row| row.get(0),
    )
}

pub fn insert_kanji_card(conn: &Connection, kanji_id: i64) -> rusqlite::Result<()> {
    let now = now_unix();
    conn.execute(
        "INSERT INTO cards (card_type, kanji_id, prompt_side, answer_side, due_at, created_at)
         VALUES ('kanji', ?1, 'character', 'meaning', ?2, ?2)",
        params![kanji_id, now],
    )?;
    Ok(())
}

pub fn listening_is_learned(conn: &Connection, sentence_id: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE sentence_id = ?1 AND card_type = 'sentence_listen')",
        params![sentence_id],
        |row| row.get(0),
    )
}

pub fn insert_listening_cards(conn: &Connection, sentence_id: i64) -> rusqlite::Result<()> {
    let now = now_unix();
    let batch = conn.unchecked_transaction()?;

    for answer_side in ["translation", "reading", "sentence"] {
        batch.execute(
            "INSERT INTO cards (card_type, sentence_id, prompt_side, answer_side, due_at, created_at)
             VALUES ('sentence_listen', ?1, 'audio', ?2, ?3, ?3)",
            params![sentence_id, answer_side, now],
        )?;
    }

    batch.commit()?;

    Ok(())
}
