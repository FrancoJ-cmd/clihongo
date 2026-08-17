use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    config::{kanji_meaning_lang, word_gloss_lang},
    dictionary::segment::{Token, token_at, tokens},
    learning::{
        selection::{get_kanji, get_word},
        teach::{KanjiStudyInfo, WordStudyInfo},
    },
    utils::script::is_kanji,
};

const GRAMMATICAL: [&str; 3] = ["助詞", "助動詞", "記号"];
const INFLECTING: [&str; 2] = ["動詞", "形容詞"];
const DEPENDENT: &str = "非自立";

pub enum Hit {
    Word { word_id: i64, surface: String },
    Kanji { kanji_id: i64, character: char },
}

fn is_grammatical(token: &Token) -> bool {
    let Some(part_of_speech) = token.part_of_speech.as_deref() else {
        return false;
    };

    if GRAMMATICAL.contains(&part_of_speech) {
        return true;
    }

    INFLECTING.contains(&part_of_speech)
        && token.part_of_speech_detail.as_deref() == Some(DEPENDENT)
}

fn token_hits(conn: &Connection, token: &Token) -> rusqlite::Result<Vec<Hit>> {
    let mut hits = Vec::new();
    let mut seen_kanji: HashSet<char> = HashSet::new();

    let mut word_ids = words_by_surface(conn, &token.base_form)?;

    if word_ids.is_empty() && token.base_form != token.surface {
        word_ids = words_by_surface(conn, &token.surface)?;
    }

    for word_id in word_ids {
        hits.push(Hit::Word {
            word_id,
            surface: token.surface.clone(),
        });
    }

    for character in token.surface.chars().filter(is_kanji) {
        if !seen_kanji.insert(character) {
            continue;
        }

        if let Some(kanji_id) = kanji_by_character(conn, character)? {
            hits.push(Hit::Kanji {
                kanji_id,
                character,
            });
        }
    }

    Ok(hits)
}

pub fn lookup(conn: &Connection, selection: &str) -> rusqlite::Result<Vec<Hit>> {
    let mut hits = Vec::new();
    let mut seen_words: HashSet<i64> = HashSet::new();
    let mut seen_kanji: HashSet<char> = HashSet::new();

    for token in tokens(selection)
        .iter()
        .filter(|token| !is_grammatical(token))
    {
        for hit in token_hits(conn, token)? {
            let fresh = match &hit {
                Hit::Word { word_id, .. } => seen_words.insert(*word_id),
                Hit::Kanji { character, .. } => seen_kanji.insert(*character),
            };

            if fresh {
                hits.push(hit);
            }
        }
    }

    Ok(hits)
}

pub fn lookup_at(conn: &Connection, text: &str, char_index: usize) -> rusqlite::Result<Vec<Hit>> {
    match token_at(text, char_index) {
        Some(token) => token_hits(conn, &token),
        None => Ok(Vec::new()),
    }
}

pub fn words_by_surface(conn: &Connection, surface: &str) -> rusqlite::Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "
    SELECT w.id FROM words w
    WHERE w.id IN (
    SELECT word_id FROM word_readings WHERE reading = ?1
    UNION
    SELECT word_id FROM word_kanji WHERE kanji = ?1
    )
    ORDER BY freq_rank NULLS LAST, id
    ",
    )?;

    let ids = stmt
        .query_map(params![surface], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?;

    Ok(ids)
}

pub fn kanji_by_character(conn: &Connection, character: char) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT id FROM kanjis WHERE character = ?1",
        params![character.to_string()],
        |row| row.get(0),
    )
    .optional()
}

pub fn word(conn: &Connection, word_id: i64) -> rusqlite::Result<WordStudyInfo> {
    get_word(conn, word_id, word_gloss_lang())
}

pub fn kanji(conn: &Connection, kanji_id: i64) -> rusqlite::Result<KanjiStudyInfo> {
    get_kanji(conn, kanji_id, kanji_meaning_lang())
}
