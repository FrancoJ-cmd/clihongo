use rand::RngExt;
use rusqlite::{Connection, OptionalExtension, params};

use std::path::PathBuf;

use crate::{
    audio,
    config::{kanji_meaning_lang, word_gloss_lang},
    dictionary::segment,
    i18n::tf,
    learning::selection::{get_kana, get_kanji, get_sentence, get_word},
    review::{
        distractor::{
            gloss_options, headword_options, japanese_options, kanji_meaning_options,
            translation_options,
        },
        queue::{AnswerSide, QueuedCard, Subject},
    },
};

pub enum Question {
    Typed {
        prompt: String,
        expected: String,
        audio: Option<PathBuf>,
    },
    Choice {
        prompt: String,
        options: Vec<String>,
        correct: usize,
        audio: Option<PathBuf>,
    },
}

const BLANK_CAP: f64 = 0.35;
const BLANK_RAMP_WORDS: f64 = 300.0;
const BLANK_MARKER: &str = "____";

pub fn build(conn: &Connection, card: &QueuedCard) -> rusqlite::Result<Question> {
    match (&card.answer_side, &card.subject) {
        (AnswerSide::Meaning, Subject::Word(id)) => {
            word_meaning_question(conn, *id, card.sense_cursor)
        }
        (AnswerSide::Meaning, Subject::Kanji(id)) => kanji_question(conn, *id),
        (AnswerSide::Romaji, Subject::Word(id)) => word_reading_question(conn, *id),
        (AnswerSide::Romaji, Subject::Kana(id)) => kana_question(conn, *id),
        (AnswerSide::Translation, Subject::Sentence(id)) => sentence_question(conn, *id),
        (AnswerSide::Translation, Subject::Listening(id)) => listening_meaning(conn, *id),
        (AnswerSide::Sentence, Subject::Listening(id)) => listening_sentence(conn, *id),
        (AnswerSide::Reading, Subject::Listening(id)) => listening_reading(conn, *id),
        _ => {
            unreachable!("The tuple formed by the card's answer side and it's subject is invalid.")
        }
    }
}

fn kana_question(conn: &Connection, kana_id: i64) -> rusqlite::Result<Question> {
    let (character, romaji) = get_kana(conn, kana_id)?;

    Ok(Question::Typed {
        audio: None,
        prompt: tf("review.prompt.kana", &[("character", &character)]),
        expected: romaji,
    })
}

fn kanji_question(conn: &Connection, kanji_id: i64) -> rusqlite::Result<Question> {
    let kanji = get_kanji(conn, kanji_id, kanji_meaning_lang())?;
    let (options, correct) = kanji_meaning_options(conn, kanji_id, &kanji.meanings[0])?;
    let character = kanji.character;
    Ok(Question::Choice {
        audio: None,
        prompt: tf("review.prompt.kanji_meaning", &[("character", &character)]),
        options,
        correct,
    })
}

fn sentence_question(conn: &Connection, sentence_id: i64) -> rusqlite::Result<Question> {
    let sentence = get_sentence(conn, sentence_id, word_gloss_lang())?;
    let (options, correct) = translation_options(conn, sentence_id, &sentence.english)?;
    let text = sentence.japanese;

    Ok(Question::Choice {
        audio: None,
        prompt: tf("review.prompt.sentence", &[("sentence", &text)]),
        options,
        correct,
    })
}

fn word_meaning_question(
    conn: &Connection,
    word_id: i64,
    sense_cursor: i64,
) -> rusqlite::Result<Question> {
    let word = get_word(conn, word_id, word_gloss_lang())?;
    match sense_index(sense_cursor, word.glosses.len()) {
        Some(0) => {
            let headword = word.headword;
            let (options, correct) = gloss_options(conn, word_id, &word.glosses[0][0])?;
            Ok(Question::Choice {
                audio: None,
                prompt: tf("review.prompt.word_meaning", &[("headword", &headword)]),
                options,
                correct,
            })
        }
        Some(i) => {
            let text = word.glosses[i].join(", ");
            let (options, correct) = headword_options(conn, word_id, &word.headword)?;
            Ok(Question::Choice {
                audio: None,
                prompt: tf("review.prompt.word_for_meaning", &[("meaning", &text)]),
                options,
                correct,
            })
        }
        None => word_reading_question(conn, word_id),
    }
}

fn word_reading_question(conn: &Connection, word_id: i64) -> rusqlite::Result<Question> {
    let word = get_word(conn, word_id, word_gloss_lang())?;
    let prompt = blank_prompt(conn, word_id)?.unwrap_or(word.headword);

    Ok(Question::Typed {
        audio: None,
        prompt,
        expected: word.reading,
    })
}

fn sense_index(sense_cursor: i64, sense_count: usize) -> Option<usize> {
    if sense_count == 0 {
        None
    } else {
        Some((sense_cursor.rem_euclid(sense_count as i64)) as usize)
    }
}

fn blank_prompt(conn: &Connection, word_id: i64) -> rusqlite::Result<Option<String>> {
    if !should_blank(learned_word_count(conn)?) {
        return Ok(None);
    };

    let Some((japanese, english)) = eligible_sentence(conn, word_id)? else {
        return Ok(None);
    };

    let Some(blanked) = blank_sentence(&japanese, &surface_forms(conn, word_id)?) else {
        return Ok(None);
    };

    Ok(Some(format!("{blanked}\n\n{english}")))
}

fn should_blank(learned_words: i64) -> bool {
    rand::rng().random::<f64>() < BLANK_CAP * (learned_words as f64 / BLANK_RAMP_WORDS).min(1.0)
}

fn learned_word_count(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        "
    SELECT COUNT(DISTINCT word_id) FROM cards WHERE word_id IS NOT NULL
        ",
        params![],
        |row| row.get(0),
    )
}

fn eligible_sentence(
    conn: &Connection,
    word_id: i64,
) -> rusqlite::Result<Option<(String, String)>> {
    conn.query_row(
        "
    SELECT s.japanese, s.english
  FROM sentences s
  JOIN sentence_words sw ON sw.sentence_id = s.id AND sw.word_id = ?1
  WHERE NOT EXISTS (
      SELECT 1 FROM sentence_words sw2
      WHERE sw2.sentence_id = s.id
        AND NOT EXISTS (SELECT 1 FROM cards c WHERE c.word_id = sw2.word_id)
  )
  ORDER BY RANDOM()
  LIMIT 1
        ",
        params![word_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

fn surface_forms(conn: &Connection, word_id: i64) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "
    SELECT form FROM (
      SELECT kanji AS form FROM word_kanji WHERE word_id = ?1
      UNION
      SELECT reading FROM word_readings WHERE word_id = ?1
  )
  ORDER BY LENGTH(form) DESC        ",
    )?;

    stmt.query_map(params![word_id], |row| row.get(0))?
        .collect()
}

fn blank_sentence(japanese: &str, forms: &[String]) -> Option<String> {
    forms
        .iter()
        .find(|form| japanese.contains(*form))
        .map(|form| japanese.replacen(form, BLANK_MARKER, 1))
}

fn listening_prompt(conn: &Connection, sentence_id: i64, key: &str) -> (String, Option<PathBuf>) {
    (tf(key, &[]), audio::ensure(conn, sentence_id))
}

fn listening_meaning(conn: &Connection, sentence_id: i64) -> rusqlite::Result<Question> {
    let sentence = get_sentence(conn, sentence_id, word_gloss_lang())?;
    let (options, correct) = translation_options(conn, sentence_id, &sentence.english)?;
    let (prompt, audio) = listening_prompt(conn, sentence_id, "review.prompt.listen_meaning");

    Ok(Question::Choice {
        prompt,
        options,
        correct,
        audio,
    })
}

fn listening_sentence(conn: &Connection, sentence_id: i64) -> rusqlite::Result<Question> {
    let sentence = get_sentence(conn, sentence_id, word_gloss_lang())?;
    let (options, correct) = japanese_options(conn, sentence_id, &sentence.japanese)?;
    let (prompt, audio) = listening_prompt(conn, sentence_id, "review.prompt.listen_sentence");

    Ok(Question::Choice {
        prompt,
        options,
        correct,
        audio,
    })
}

fn listening_reading(conn: &Connection, sentence_id: i64) -> rusqlite::Result<Question> {
    let sentence = get_sentence(conn, sentence_id, word_gloss_lang())?;
    let expected = spoken_reading(&sentence.japanese);
    let (prompt, audio) = listening_prompt(conn, sentence_id, "review.prompt.listen_reading");

    Ok(Question::Typed {
        prompt,
        expected,
        audio,
    })
}

pub fn spoken_reading(japanese: &str) -> String {
    segment::tokens(japanese)
        .iter()
        .filter(|token| {
            !token
                .surface
                .chars()
                .all(|character| character.is_whitespace())
        })
        .map(|token| {
            token
                .reading
                .clone()
                .unwrap_or_else(|| token.surface.clone())
        })
        .collect()
}
