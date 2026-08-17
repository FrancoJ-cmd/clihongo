use std::collections::HashSet;

use rand::RngExt;
use rusqlite::{Connection, OptionalExtension, Params, Statement, params};

use crate::config::{kanji_meaning_lang, word_gloss_lang};
use crate::learning::selection::headword_expr;

const OPTION_COUNT: usize = 4;
const OVERFETCH: usize = 3;
const UNRANKED: i64 = 999_999;
const UNGRADED: i64 = 9;
const COMMON_RANK: i64 = 1_000;
const FREQ_BAND: i64 = 500;
const RAREST_WORDS: i64 = 3;

const POS_MODIFIERS: &str = "'vt','vi','vs','aux','aux-v','aux-adj'";
const UNUSABLE_SENSE_CODES: &str = "'arch','obs','rare','aux','aux-v'";
const LEARNED_WORDS: &str = "(SELECT DISTINCT word_id FROM cards WHERE word_id IS NOT NULL)";
const LEARNED_KANJIS: &str = "(SELECT DISTINCT kanji_id FROM cards WHERE kanji_id IS NOT NULL)";

fn first_sense_of(word: &str) -> String {
    format!("(SELECT s.id FROM word_senses s WHERE s.word_id = {word} ORDER BY s.position LIMIT 1)")
}

fn headline_gloss_of(sense: &str) -> String {
    format!(
        "(SELECT g.gloss FROM sense_glosses g
          WHERE g.sense_id = {sense} AND g.lang = ?2
          ORDER BY g.id LIMIT 1)"
    )
}

fn headline_meaning_of(kanji: &str) -> String {
    format!(
        "(SELECT m.meaning FROM kanji_meanings m
          WHERE m.kanji_id = {kanji} AND m.lang = ?2
          ORDER BY m.id LIMIT 1)"
    )
}

fn sense_is_unusable(sense: &str) -> String {
    format!(
        "EXISTS (
            SELECT 1 FROM sense_codes sc
            JOIN entity_codes e ON e.id = sc.code_id
            WHERE sc.sense_id = {sense} AND e.code IN ({UNUSABLE_SENSE_CODES})
        )"
    )
}

fn fetch_limit() -> i64 {
    ((OPTION_COUNT - 1) * OVERFETCH) as i64
}

fn fetch_texts<P: Params>(
    statement: &mut Statement,
    parameters: P,
) -> rusqlite::Result<Vec<String>> {
    let texts = statement
        .query_map(parameters, |row| row.get::<_, Option<String>>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(texts.into_iter().flatten().collect())
}

fn take_unique(
    chosen: &mut Vec<String>,
    seen: &mut HashSet<String>,
    candidates: Vec<String>,
    limit: usize,
) {
    for text in candidates {
        if chosen.len() == limit {
            return;
        }
        if !text.is_empty() && seen.insert(text.clone()) {
            chosen.push(text);
        }
    }
}

fn assemble(
    correct: &str,
    neighbours: Vec<String>,
    fallback: impl FnOnce() -> rusqlite::Result<Vec<String>>,
) -> rusqlite::Result<(Vec<String>, usize)> {
    let needed = OPTION_COUNT - 1;
    let mut seen = HashSet::from([correct.to_string()]);
    let mut distractors = Vec::with_capacity(needed);

    take_unique(&mut distractors, &mut seen, neighbours, needed);
    if distractors.len() < needed {
        take_unique(&mut distractors, &mut seen, fallback()?, needed);
    }

    let index = rand::rng().random_range(0..=distractors.len());
    distractors.insert(index, correct.to_string());

    Ok((distractors, index))
}

fn first_sense(conn: &Connection, word_id: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT id FROM word_senses WHERE word_id = ?1 ORDER BY position LIMIT 1",
        params![word_id],
        |row| row.get(0),
    )
    .optional()
}

fn category_codes(conn: &Connection, sense_id: i64) -> rusqlite::Result<Vec<i64>> {
    let mut statement = conn.prepare(&format!(
        "
    SELECT sc.code_id
    FROM sense_codes sc
    JOIN entity_codes e ON e.id = sc.code_id AND e.kind = 'pos'
    WHERE sc.sense_id = ?1 AND e.code NOT IN ({POS_MODIFIERS})
        "
    ))?;

    statement
        .query_map(params![sense_id], |row| row.get(0))?
        .collect()
}

fn freq_rank(conn: &Connection, word_id: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT freq_rank FROM words WHERE id = ?1",
        params![word_id],
        |row| row.get(0),
    )
}

fn kanji_grade(conn: &Connection, kanji_id: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT grade FROM kanjis WHERE id = ?1",
        params![kanji_id],
        |row| row.get(0),
    )
}

fn code_array(codes: &[i64]) -> String {
    format!(
        "[{}]",
        codes
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",")
    )
}

fn learned_word_neighbours(
    conn: &Connection,
    word_id: i64,
    option_expr: &str,
    lang: &str,
    codes: &[i64],
    rank: Option<i64>,
) -> rusqlite::Result<Vec<String>> {
    let mut statement = conn.prepare(&format!(
        "
    SELECT {option_expr}
    FROM (
        SELECT w.id AS word_id, w.freq_rank AS freq_rank, {sense} AS sense_id
        FROM {LEARNED_WORDS} learned
        JOIN words w ON w.id = learned.word_id
        WHERE w.id <> ?1
    ) candidate
    WHERE NOT {unusable}
    ORDER BY EXISTS (
                 SELECT 1 FROM sense_codes sc
                 WHERE sc.sense_id = candidate.sense_id
                   AND sc.code_id IN (SELECT value FROM json_each(?3))
             ) DESC,
             ABS(COALESCE(candidate.freq_rank, {UNRANKED}) - ?4),
             RANDOM()
    LIMIT ?5
        ",
        sense = first_sense_of("w.id"),
        unusable = sense_is_unusable("candidate.sense_id"),
    ))?;

    fetch_texts(
        &mut statement,
        params![
            word_id,
            lang,
            code_array(codes),
            rank.unwrap_or(UNRANKED),
            fetch_limit()
        ],
    )
}

fn dictionary_word_neighbours(
    conn: &Connection,
    word_id: i64,
    option_expr: &str,
    lang: &str,
    rank: Option<i64>,
) -> rusqlite::Result<Vec<String>> {
    let center = rank.unwrap_or(COMMON_RANK);
    let low = (center - FREQ_BAND).max(1);
    let high = center + FREQ_BAND;

    let mut statement = conn.prepare(&format!(
        "
    SELECT {option_expr}
    FROM (
        SELECT w.id AS word_id, w.freq_rank AS freq_rank, {sense} AS sense_id
        FROM words w
        WHERE w.id <> ?1 AND w.freq_rank BETWEEN ?3 AND ?4
    ) candidate
    WHERE NOT {unusable}
    ORDER BY RANDOM()
    LIMIT ?5
        ",
        sense = first_sense_of("w.id"),
        unusable = sense_is_unusable("candidate.sense_id"),
    ))?;

    fetch_texts(
        &mut statement,
        params![word_id, lang, low, high, fetch_limit()],
    )
}

fn word_options(
    conn: &Connection,
    word_id: i64,
    option_expr: &str,
    correct: &str,
) -> rusqlite::Result<(Vec<String>, usize)> {
    let lang = &word_gloss_lang();
    let rank = freq_rank(conn, word_id)?;
    let codes = match first_sense(conn, word_id)? {
        Some(sense_id) => category_codes(conn, sense_id)?,
        None => Vec::new(),
    };

    let neighbours = learned_word_neighbours(conn, word_id, option_expr, lang, &codes, rank)?;

    assemble(correct, neighbours, || {
        dictionary_word_neighbours(conn, word_id, option_expr, lang, rank)
    })
}

fn learned_kanji_neighbours(
    conn: &Connection,
    kanji_id: i64,
    lang: &str,
    grade: Option<i64>,
) -> rusqlite::Result<Vec<String>> {
    let mut statement = conn.prepare(&format!(
        "
    SELECT {meaning}
    FROM {LEARNED_KANJIS} learned
    JOIN kanjis k ON k.id = learned.kanji_id
    WHERE k.id <> ?1
    ORDER BY EXISTS (
                 SELECT 1 FROM kanji_readings r
                 WHERE r.kanji_id = k.id AND r.type = 'on'
                   AND r.reading IN (
                       SELECT reading FROM kanji_readings
                       WHERE kanji_id = ?1 AND type = 'on'
                   )
             ) DESC,
             ABS(COALESCE(k.grade, {UNGRADED}) - ?3),
             RANDOM()
    LIMIT ?4
        ",
        meaning = headline_meaning_of("k.id"),
    ))?;

    fetch_texts(
        &mut statement,
        params![kanji_id, lang, grade.unwrap_or(UNGRADED), fetch_limit()],
    )
}

fn dictionary_kanji_neighbours(
    conn: &Connection,
    kanji_id: i64,
    lang: &str,
    grade: Option<i64>,
) -> rusqlite::Result<Vec<String>> {
    let mut statement = conn.prepare(&format!(
        "
    SELECT {meaning}
    FROM kanjis k
    WHERE k.id <> ?1 AND k.grade IS NOT NULL
    ORDER BY ABS(k.grade - ?3), RANDOM()
    LIMIT ?4
        ",
        meaning = headline_meaning_of("k.id"),
    ))?;

    fetch_texts(
        &mut statement,
        params![kanji_id, lang, grade.unwrap_or(UNGRADED), fetch_limit()],
    )
}

fn shared_word_sentences(conn: &Connection, sentence_id: i64) -> rusqlite::Result<Vec<String>> {
    let mut statement = conn.prepare(
        "
    SELECT s.english
    FROM sentence_words sw
    JOIN words w ON w.id = sw.word_id
    JOIN sentences s ON s.id = sw.sentence_id
    WHERE s.id <> ?1
      AND sw.word_id IN (
          SELECT sw2.word_id
          FROM sentence_words sw2
          JOIN words w2 ON w2.id = sw2.word_id
          WHERE sw2.sentence_id = ?1
          ORDER BY w2.freq_rank DESC NULLS FIRST
          LIMIT ?2
      )
    GROUP BY s.id
    ORDER BY MAX(COALESCE(w.freq_rank, ?3)) DESC, RANDOM()
    LIMIT ?4
        ",
    )?;

    fetch_texts(
        &mut statement,
        params![sentence_id, RAREST_WORDS, UNRANKED, fetch_limit()],
    )
}

fn random_sentences(conn: &Connection, sentence_id: i64) -> rusqlite::Result<Vec<String>> {
    let mut statement = conn.prepare(
        "
    SELECT english FROM sentences
    WHERE id <> ?1
    ORDER BY RANDOM()
    LIMIT ?2
        ",
    )?;

    fetch_texts(&mut statement, params![sentence_id, fetch_limit()])
}

pub fn gloss_options(
    conn: &Connection,
    word_id: i64,
    correct: &str,
) -> rusqlite::Result<(Vec<String>, usize)> {
    word_options(
        conn,
        word_id,
        &headline_gloss_of("candidate.sense_id"),
        correct,
    )
}

pub fn headword_options(
    conn: &Connection,
    word_id: i64,
    correct: &str,
) -> rusqlite::Result<(Vec<String>, usize)> {
    word_options(conn, word_id, &headword_expr("candidate.word_id"), correct)
}

pub fn kanji_meaning_options(
    conn: &Connection,
    kanji_id: i64,
    correct: &str,
) -> rusqlite::Result<(Vec<String>, usize)> {
    let lang = &kanji_meaning_lang();
    let grade = kanji_grade(conn, kanji_id)?;
    let neighbours = learned_kanji_neighbours(conn, kanji_id, lang, grade)?;

    assemble(correct, neighbours, || {
        dictionary_kanji_neighbours(conn, kanji_id, lang, grade)
    })
}

pub fn translation_options(
    conn: &Connection,
    sentence_id: i64,
    correct: &str,
) -> rusqlite::Result<(Vec<String>, usize)> {
    let neighbours = shared_word_sentences(conn, sentence_id)?;

    assemble(correct, neighbours, || random_sentences(conn, sentence_id))
}

fn random_japanese(conn: &Connection, sentence_id: i64) -> rusqlite::Result<Vec<String>> {
    let mut statement = conn.prepare(
        "
    SELECT japanese FROM sentences
    WHERE id <> ?1
    ORDER BY RANDOM()
    LIMIT ?2
        ",
    )?;

    fetch_texts(&mut statement, params![sentence_id, fetch_limit()])
}

pub fn japanese_options(
    conn: &Connection,
    sentence_id: i64,
    correct: &str,
) -> rusqlite::Result<(Vec<String>, usize)> {
    assemble(correct, Vec::new(), || random_japanese(conn, sentence_id))
}
