use rusqlite::{Connection, OptionalExtension, params};

use crate::dictionary::lookup::words_by_surface;
use crate::dictionary::segment;

use crate::{
    config::kanji_meaning_lang,
    learning::{
        cards::kana_is_learned,
        teach::{KanjiStudyInfo, SentenceStudyInfo, SentenceWord, WordStudyInfo},
    },
    srs,
};

const MAX_TESTED_SENSES: usize = 4;
const BREAKDOWN_CANDIDATES: usize = 8;
const GRAMMAR_SENSES: usize = 3;
const GLOSS_SEPARATOR: &str = " \u{b7} ";

pub struct KanaRow {
    pub id: i64,
    pub character: String,
    pub romaji: String,
}

pub fn headword_expr(word_id: &str) -> String {
    format!(
        "COALESCE(
            (SELECT wk.kanji FROM word_kanji wk
             WHERE wk.word_id = {word_id} AND wk.priority IS NOT NULL
               AND NOT EXISTS (
                   SELECT 1 FROM sense_codes sc
                   JOIN entity_codes e ON e.id = sc.code_id
                   WHERE e.kind = 'misc' AND e.code = 'uk'
                     AND sc.sense_id = (
                         SELECT s.id FROM word_senses s
                         WHERE s.word_id = {word_id}
                         ORDER BY s.position LIMIT 1
                     )
               )
             ORDER BY wk.priority LIMIT 1),
            (SELECT wr.reading FROM word_readings wr
             WHERE wr.word_id = {word_id}
             ORDER BY wr.is_common DESC, wr.priority NULLS LAST LIMIT 1)
        )"
    )
}

pub fn total_kanjis(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("SELECT COUNT(*) FROM kanjis", params![], |row| row.get(0))
}

pub fn total_words(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("SELECT COUNT(*) FROM words", params![], |row| row.get(0))
}

pub fn count_kanjis_without_grade(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM kanjis WHERE grade IS NULL",
        params![],
        |row| row.get(0),
    )
}

pub fn count_words_without_rank(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM words WHERE freq_rank IS NULL",
        params![],
        |row| row.get(0),
    )
}

pub fn learned_today(conn: &Connection, since: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT
            (SELECT COUNT(DISTINCT word_id)     FROM cards WHERE word_id IS NOT NULL     AND created_at >= ?1)
          + (SELECT COUNT(DISTINCT kanji_id)    FROM cards WHERE kanji_id IS NOT NULL    AND created_at >= ?1)
          + (SELECT COUNT(DISTINCT sentence_id) FROM cards WHERE sentence_id IS NOT NULL AND created_at >= ?1)",
        params![since],
        |row| row.get(0),
    )
}

pub fn count_kanji_in_grade(conn: &Connection, grade: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT (*) FROM kanjis WHERE grade = ?1",
        params![grade],
        |row| row.get(0),
    )
}

pub fn count_mastered_kanji_in_grade(conn: &Connection, grade: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "
    SELECT COUNT(*) FROM kanjis k
    WHERE k.grade = ?1
    AND (
        SELECT MIN(interval) FROM cards
        WHERE kanji_id = k.id
    ) >= ?2
        ",
        params![grade, srs::MASTERED_INTERVAL],
        |row| row.get(0),
    )
}

pub fn kanji_within_frontier(conn: &Connection, k: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "
    SELECT id FROM (
        SELECT id, grade, stroke_count FROM kanjis
        ORDER BY grade NULLS LAST, stroke_count, id
        LIMIT ?1
    ) frontier
    WHERE NOT EXISTS (SELECT 1 FROM cards c WHERE c.kanji_id = frontier.id)
      AND EXISTS (
          SELECT 1 FROM kanji_meanings m
          WHERE m.kanji_id = frontier.id AND m.lang = ?2
      )
    ORDER BY grade NULLS LAST, stroke_count, id
    LIMIT 1
        ",
        params![k, kanji_meaning_lang()],
        |row| row.get(0),
    )
    .optional()
}

pub fn count_words_in_tier(conn: &Connection, low: i64, high: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT (*) FROM words WHERE freq_rank BETWEEN ?1 AND ?2",
        params![low, high],
        |row| row.get(0),
    )
}

pub fn count_mastered_words_in_tier(
    conn: &Connection,
    low: i64,
    high: i64,
) -> rusqlite::Result<i64> {
    conn.query_row(
        "
    SELECT COUNT(*) FROM words w
    WHERE w.freq_rank BETWEEN ?1 AND ?2
    AND (
        SELECT MIN(interval) FROM cards
        WHERE word_id = w.id
    ) >= ?3
        ",
        params![low, high, srs::MASTERED_INTERVAL],
        |row| row.get(0),
    )
}

pub fn word_within_frontier(conn: &Connection, k: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "
    SELECT id FROM (
        SELECT id, freq_rank FROM words
        ORDER BY freq_rank NULLS LAST, id
        LIMIT ?1
    ) frontier
    WHERE NOT EXISTS (SELECT 1 FROM cards c WHERE c.word_id = frontier.id)
    ORDER BY freq_rank NULLS LAST, id
    LIMIT 1
        ",
        params![k],
        |row| row.get(0),
    )
    .optional()
}

pub fn next_unlearned_sentence(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "
    SELECT s.id
    FROM sentences s
    WHERE NOT EXISTS (SELECT 1 FROM cards c WHERE c.sentence_id = s.id)
    AND EXISTS (SELECT 1 FROM sentence_words sw WHERE sw.sentence_id = s.id)
    AND NOT EXISTS (
      SELECT 1
      FROM sentence_words sw
      WHERE sw.sentence_id = s.id
        AND NOT EXISTS (
            SELECT 1 FROM cards c WHERE c.word_id = sw.word_id
        )
    )
    ORDER BY (
      SELECT MAX(w.freq_rank)
      FROM sentence_words sw JOIN words w ON w.id = sw.word_id
      WHERE sw.sentence_id = s.id
    )
    LIMIT 1
        ",
        params![],
        |row| row.get(0),
    )
    .optional()
}

pub fn get_sentence(
    conn: &Connection,
    sentence_id: i64,
    lang: String,
) -> rusqlite::Result<SentenceStudyInfo> {
    let (japanese, english): (String, String) = conn.query_row(
        "SELECT japanese, english FROM sentences WHERE id = ?1",
        params![sentence_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;

    let mut linked_stmt = conn.prepare(
        "
    SELECT w.id FROM sentence_words sw JOIN words w ON w.id = sw.word_id
    WHERE sw.sentence_id = ?1
    ORDER BY w.freq_rank NULLS LAST
        ",
    )?;
    let linked = linked_stmt
        .query_map(params![sentence_id], |row| row.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    let mut words = Vec::new();

    for word_id in linked {
        if let Some(detail) = word_detail(conn, word_id, &lang)? {
            words.push(detail);
        }
    }

    let words = if words.is_empty() {
        segmented_breakdown(conn, &japanese, &lang)?
    } else {
        words
    };

    Ok(SentenceStudyInfo {
        japanese,
        english,
        words,
    })
}

fn word_detail(
    conn: &Connection,
    word_id: i64,
    lang: &str,
) -> rusqlite::Result<Option<SentenceWord>> {
    let Some((surface, reading)) = conn
        .query_row(
            &format!(
                "SELECT {}, COALESCE((SELECT reading FROM word_readings WHERE word_id = w.id
                     ORDER BY is_common DESC, priority NULLS LAST LIMIT 1), '')
                 FROM words w WHERE w.id = ?1",
                headword_expr("w.id")
            ),
            params![word_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };

    let mut senses_stmt = conn.prepare(
        "
    SELECT
        (SELECT g.gloss FROM sense_glosses g
         WHERE g.sense_id = s.id AND g.lang = ?2 ORDER BY g.id LIMIT 1),
        EXISTS (
            SELECT 1 FROM sense_codes sc JOIN entity_codes e ON e.id = sc.code_id
            WHERE sc.sense_id = s.id AND e.kind = 'pos' AND e.code IN ('prt', 'aux', 'aux-v', 'cop')
        )
    FROM word_senses s
    WHERE s.word_id = ?1
    ORDER BY s.position
        ",
    )?;

    let senses = senses_stmt
        .query_map(params![word_id, lang], |row| {
            Ok((row.get::<_, Option<String>>(0)?, row.get::<_, bool>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let closed_class = senses.first().is_some_and(|(_, grammatical)| *grammatical);
    let mut glosses: Vec<String> = Vec::new();

    for gloss in senses.into_iter().filter_map(|(gloss, _)| gloss) {
        if !gloss.is_empty() && !glosses.contains(&gloss) {
            glosses.push(gloss);
        }
    }

    if !closed_class {
        glosses.truncate(1);
    } else {
        glosses.truncate(GRAMMAR_SENSES);
    }

    if glosses.is_empty() {
        return Ok(None);
    }

    Ok(Some(SentenceWord {
        surface,
        reading,
        gloss: glosses.join(GLOSS_SEPARATOR),
    }))
}

fn segmented_breakdown(
    conn: &Connection,
    japanese: &str,
    lang: &str,
) -> rusqlite::Result<Vec<SentenceWord>> {
    let mut breakdown = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for token in segment::tokens(japanese) {
        if token.part_of_speech.as_deref() == Some("記号") {
            continue;
        }

        if !seen.insert(token.base_form.clone()) {
            continue;
        }

        let mut candidates = words_by_surface(conn, &token.base_form)?;

        if candidates.is_empty() && token.base_form != token.surface {
            candidates = words_by_surface(conn, &token.surface)?;
        }

        let mut fallback = None;

        for word_id in candidates.iter().take(BREAKDOWN_CANDIDATES) {
            let Some(detail) = word_detail(conn, *word_id, lang)? else {
                continue;
            };

            if detail.gloss.is_empty() {
                continue;
            }

            if detail.surface == token.base_form || detail.surface == token.surface {
                fallback = Some(detail);
                break;
            }

            fallback.get_or_insert(detail);
        }

        if let Some(detail) = fallback {
            breakdown.push(detail);
        }
    }

    Ok(breakdown)
}

pub fn get_word(conn: &Connection, word_id: i64, lang: String) -> rusqlite::Result<WordStudyInfo> {
    let headword: String = conn.query_row(
        &format!("SELECT {}", headword_expr("?1")),
        params![word_id],
        |row| row.get(0),
    )?;

    let reading: String = conn.query_row(
        "
    SELECT reading FROM word_readings WHERE word_id = ?1
    ORDER BY is_common DESC, priority NULLS LAST LIMIT 1
        ",
        params![word_id],
        |row| row.get(0),
    )?;

    let freq_rank: Option<i64> = conn.query_row(
        "
    SELECT freq_rank FROM words WHERE id = ?1
        ",
        params![word_id],
        |row| row.get(0),
    )?;

    let has_kanji = headword != reading;

    let mut glosses_stmt = conn.prepare(
        "
    SELECT senses.position, glosses.gloss
    FROM word_senses senses JOIN sense_glosses glosses ON glosses.sense_id = senses.id
    WHERE senses.word_id = ?1 AND glosses.lang = ?2
      AND NOT EXISTS (
          SELECT 1 FROM sense_codes sc
          JOIN entity_codes e ON e.id = sc.code_id
          WHERE sc.sense_id = senses.id AND e.code IN ('arch', 'obs', 'rare')
      )
    ORDER BY senses.position, glosses.id
        ",
    )?;
    let rows = glosses_stmt.query_map(params![word_id, lang], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;

    let mut glosses: Vec<Vec<String>> = Vec::new();
    let mut current = i64::MIN;
    for row in rows {
        let (position, gloss) = row?;
        if position != current {
            current = position;
            glosses.push(Vec::new());
        }
        if let Some(sense) = glosses.last_mut() {
            sense.push(gloss);
        }
    }
    glosses.truncate(MAX_TESTED_SENSES);

    Ok(WordStudyInfo {
        headword,
        reading,
        has_kanji,
        glosses,
        freq_rank,
    })
}

pub fn get_kana(conn: &Connection, kana_id: i64) -> rusqlite::Result<(String, String)> {
    conn.query_row(
        "SELECT character, romaji FROM kanas WHERE id = ?1",
        params![kana_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

pub fn kana_in_row(
    conn: &Connection,
    kana_type: &str,
    row: &str,
    is_combo: bool,
) -> rusqlite::Result<Vec<KanaRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, character, romaji FROM kanas
         WHERE type = ?1 AND row = ?2 AND is_combo = ?3
         ORDER BY id",
    )?;
    let rows = stmt
        .query_map(params![kana_type, row, is_combo], |row| {
            Ok(KanaRow {
                id: row.get(0)?,
                character: row.get(1)?,
                romaji: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn unlearned_kana_in_row(
    conn: &Connection,
    kana_type: &str,
    row: &str,
    is_combo: bool,
) -> rusqlite::Result<Vec<KanaRow>> {
    let all = kana_in_row(conn, kana_type, row, is_combo)?;
    let mut unlearned = Vec::new();
    for kana in all {
        if !kana_is_learned(conn, kana.id)? {
            unlearned.push(kana);
        }
    }
    Ok(unlearned)
}

pub fn get_kanji(
    conn: &Connection,
    kanji_id: i64,
    lang: String,
) -> rusqlite::Result<KanjiStudyInfo> {
    let mut on_readings = Vec::new();
    let mut kun_readings = Vec::new();

    let (character, stroke_count, grade, jlpt_level): (
        String,
        Option<i64>,
        Option<i64>,
        Option<i64>,
    ) = conn.query_row(
        "
        SELECT character, stroke_count, grade, jlpt_level FROM kanjis
        WHERE id = ?1
        ",
        params![kanji_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;

    let mut readings_stmt =
        conn.prepare("SELECT reading, type FROM kanji_readings WHERE kanji_id = ?1")?;

    let readings = readings_stmt.query_map(params![kanji_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;

    for reading in readings {
        let (reading, reading_type) = reading?;
        if reading_type == "on" {
            on_readings.push(reading);
        } else {
            kun_readings.push(reading);
        }
    }
    let mut meanings_stmt = conn.prepare(
        "
    SELECT meaning FROM kanji_meanings
    WHERE kanji_id = ?1 AND lang = ?2
    ORDER BY id
        ",
    )?;

    let meanings = meanings_stmt
        .query_map(params![kanji_id, lang], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(KanjiStudyInfo {
        character,
        stroke_count,
        grade,
        jlpt_level,
        on_readings,
        kun_readings,
        meanings,
    })
}

pub fn next_unlearned_listening_sentence(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "
    SELECT s.id FROM sentences s
    WHERE s.has_audio = 1
      AND EXISTS (
          SELECT 1 FROM cards c
          WHERE c.sentence_id = s.id AND c.card_type = 'sentence_translate'
      )
      AND NOT EXISTS (
          SELECT 1 FROM cards c
          WHERE c.sentence_id = s.id AND c.card_type = 'sentence_listen'
      )
    ORDER BY s.id
    LIMIT 1
        ",
        params![],
        |row| row.get(0),
    )
    .optional()
}

pub fn count_listenable(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        "
    SELECT COUNT(*) FROM sentences s
    WHERE s.has_audio = 1
      AND EXISTS (
          SELECT 1 FROM cards c
          WHERE c.sentence_id = s.id AND c.card_type = 'sentence_translate'
      )
        ",
        params![],
        |row| row.get(0),
    )
}
