#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;

use rusqlite::{Connection, params};

use clihongo::srs::MASTERED_INTERVAL;

pub fn database() -> Connection {
    let mut conn = Connection::open_in_memory().expect("in-memory database");

    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .expect("foreign keys");
    clihongo::migrations::run(&mut conn).expect("migrations");

    conn
}

pub fn fixture(name: &str) -> String {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "tests", "fixtures", name]
        .iter()
        .collect();

    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

pub fn seed_kanji(conn: &Connection, character: &str, grade: Option<i64>) -> i64 {
    let id: i64 = conn
        .query_row(
            "INSERT INTO kanjis (character, stroke_count, grade) VALUES (?1, 5, ?2) RETURNING id",
            params![character, grade],
            |row| row.get(0),
        )
        .expect("seed kanji");

    conn.execute(
        "INSERT INTO kanji_meanings (kanji_id, lang, meaning) VALUES (?1, 'en', ?2)",
        params![id, format!("meaning of {character}")],
    )
    .expect("seed kanji meaning");

    id
}

pub fn seed_word(conn: &Connection, jmdict_id: i64, freq_rank: Option<i64>) -> i64 {
    conn.query_row(
        "INSERT INTO words (jmdict_id, freq_rank) VALUES (?1, ?2) RETURNING id",
        params![jmdict_id, freq_rank],
        |row| row.get(0),
    )
    .expect("seed word")
}

pub fn learn_kanji(conn: &Connection, kanji_id: i64) {
    card(conn, "kanji", "kanji_id", kanji_id, 1.0);
}

pub fn master_kanji(conn: &Connection, kanji_id: i64) {
    card(conn, "kanji", "kanji_id", kanji_id, MASTERED_INTERVAL);
}

pub fn learn_word(conn: &Connection, word_id: i64) {
    card(conn, "word", "word_id", word_id, 1.0);
}

pub fn master_word(conn: &Connection, word_id: i64) {
    card(conn, "word", "word_id", word_id, MASTERED_INTERVAL);
}

fn card(conn: &Connection, card_type: &str, column: &str, id: i64, interval: f64) {
    conn.execute(
        &format!(
            "INSERT INTO cards ({column}, card_type, prompt_side, answer_side, due_at, interval,
                                created_at)
             VALUES (?1, '{card_type}', 'character', 'meaning', 0, ?2, 0)"
        ),
        params![id, interval],
    )
    .expect("seed card");
}

pub fn complete_kana(conn: &Connection) {
    clihongo::learning::intros::mark_complete(conn, "kana").expect("kana intro");
}

pub fn seed_sentence(conn: &Connection, tatoeba_id: i64, japanese: &str, english: &str) -> i64 {
    conn.query_row(
        "INSERT INTO sentences (tatoeba_id, japanese, english, has_audio)
         VALUES (?1, ?2, ?3, 0) RETURNING id",
        params![tatoeba_id, japanese, english],
        |row| row.get(0),
    )
    .expect("seed sentence")
}

pub fn give_audio(conn: &Connection, sentence_id: i64, audio_id: i64) {
    conn.execute(
        "INSERT INTO audio_files (sentence_id, audio_id, username) VALUES (?1, ?2, 'tester')",
        params![sentence_id, audio_id],
    )
    .expect("seed audio row");

    conn.execute(
        "UPDATE sentences SET has_audio = 1 WHERE id = ?1",
        params![sentence_id],
    )
    .expect("mark audio");
}

pub fn seed_word_form(conn: &Connection, word_id: i64, kanji: Option<&str>, reading: &str) {
    if let Some(kanji) = kanji {
        conn.execute(
            "INSERT INTO word_kanji (word_id, kanji, priority) VALUES (?1, ?2, 1)",
            params![word_id, kanji],
        )
        .expect("seed word kanji");
    }

    conn.execute(
        "INSERT INTO word_readings (word_id, reading, priority, is_common)
         VALUES (?1, ?2, 1, 1)",
        params![word_id, reading],
    )
    .expect("seed word reading");
}

pub fn seed_gloss(conn: &Connection, word_id: i64, gloss: &str) {
    let sense_id: i64 = conn
        .query_row(
            "INSERT INTO word_senses (word_id, position) VALUES (?1, 0) RETURNING id",
            params![word_id],
            |row| row.get(0),
        )
        .expect("seed sense");

    conn.execute(
        "INSERT INTO sense_glosses (sense_id, lang, gloss) VALUES (?1, 'eng', ?2)",
        params![sense_id, gloss],
    )
    .expect("seed gloss");
}

pub fn seed_sense(conn: &Connection, word_id: i64, position: i64, gloss: &str, code: Option<&str>) {
    let sense_id: i64 = conn
        .query_row(
            "INSERT INTO word_senses (word_id, position) VALUES (?1, ?2) RETURNING id",
            params![word_id, position],
            |row| row.get(0),
        )
        .expect("seed sense");

    conn.execute(
        "INSERT INTO sense_glosses (sense_id, lang, gloss) VALUES (?1, 'eng', ?2)",
        params![sense_id, gloss],
    )
    .expect("seed gloss");

    if let Some(code) = code {
        let code_id: i64 = conn
            .query_row(
                "INSERT INTO entity_codes (kind, code) VALUES ('pos', ?1)
                 ON CONFLICT (kind, code) DO UPDATE SET code = excluded.code
                 RETURNING id",
                params![code],
                |row| row.get(0),
            )
            .expect("seed code");

        conn.execute(
            "INSERT INTO sense_codes (sense_id, code_id) VALUES (?1, ?2)",
            params![sense_id, code_id],
        )
        .expect("link code");
    }
}
