use std::collections::HashMap;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::reader::Reader;
use rusqlite::{Connection, Statement, params};

use crate::import::{
    progress::bytes_bar,
    xml::{expand_predefined, parse_doctype_entities},
};

enum FieldContext {
    None,
    Eb,
    Prio,
    Gloss,
    Field,
    Pos,
    Misc,
}

#[derive(Default)]
struct WordKanji {
    kanji: String,
    priority: Option<i32>,
}

#[derive(Default)]
struct WordReading {
    reading: String,
    priority: Option<i32>,
    is_common: Option<bool>,
}

#[derive(Default)]
struct WordSense {
    pos: Vec<String>,
    field: Vec<String>,
    position: i32,
    glosses: Vec<String>,
    misc: Vec<String>,
}

#[derive(Default)]
struct Word {
    jmdict_id: i32,
    word_kanjis: Vec<WordKanji>,
    word_readings: Vec<WordReading>,
    word_senses: Vec<WordSense>,
}

fn map_priority(priority: &str) -> Option<i32> {
    match priority {
        "ichi1" => Some(1),
        "news1" => Some(2),
        "spec1" => Some(3),
        "gai1" => Some(4),
        "ichi2" => Some(5),
        "news2" => Some(6),
        "spec2" => Some(7),
        "gai2" => Some(8),
        _ => priority
            .strip_prefix("nf")
            .and_then(|s| s.parse::<i32>().ok())
            .map(|n| n + 8),
    }
}

fn code_id(
    stmt: &mut Statement,
    cache: &mut HashMap<(&'static str, String), i64>,
    descriptions: &HashMap<String, String>,
    kind: &'static str,
    code: &str,
) -> rusqlite::Result<i64> {
    if let Some(id) = cache.get(&(kind, code.to_string())) {
        return Ok(*id);
    }
    let id: i64 = stmt.query_row(params![kind, code, descriptions.get(code)], |row| {
        row.get(0)
    })?;
    cache.insert((kind, code.to_string()), id);
    Ok(id)
}

pub fn import(path: &Path, conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let mut fieldcontext = FieldContext::None;
    let mut current_word = Word::default();
    let mut current_reading = WordReading::default();
    let mut current_kanji = WordKanji::default();
    let mut current_sense = WordSense::default();
    let mut sense_counter = 0;
    let mut text_buf = String::new();
    let mut descriptions: HashMap<String, String> = HashMap::new();
    let mut code_cache: HashMap<(&'static str, String), i64> = HashMap::new();
    let progress_bar = bytes_bar(Some(std::fs::metadata(path)?.len()), "JMdict (parse)");

    let tx = conn.unchecked_transaction()?;

    {
        let mut insert_word =
            tx.prepare("INSERT INTO words (jmdict_id) VALUES (?1) RETURNING id")?;
        let mut insert_kanji =
            tx.prepare("INSERT INTO word_kanji (word_id, kanji, priority) VALUES (?1, ?2, ?3)")?;
        let mut insert_reading = tx.prepare(
            "INSERT INTO word_readings (word_id, reading, priority, is_common) VALUES (?1, ?2, ?3, ?4)",
        )?;
        let mut insert_sense =
            tx.prepare("INSERT INTO word_senses (word_id, position) VALUES (?1, ?2) RETURNING id")?;
        let mut insert_gloss =
            tx.prepare("INSERT INTO sense_glosses (sense_id, lang, gloss) VALUES (?1, 'eng', ?2)")?;
        let mut insert_code = tx.prepare(
            "INSERT INTO entity_codes (kind, code, description) VALUES (?1, ?2, ?3)
             ON CONFLICT (kind, code) DO UPDATE SET description = excluded.description
             RETURNING id",
        )?;
        let mut insert_sense_code =
            tx.prepare("INSERT OR IGNORE INTO sense_codes (sense_id, code_id) VALUES (?1, ?2)")?;

        let mut reader = Reader::from_file(path)?;
        reader.config_mut().trim_text(false);
        let mut buf = Vec::new();

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::DocType(e)) => {
                    descriptions = parse_doctype_entities(std::str::from_utf8(e.as_ref())?);
                }
                Ok(Event::Start(e)) => {
                    text_buf.clear();
                    match e.name().as_ref() {
                        b"keb" => fieldcontext = FieldContext::Eb,
                        b"ke_pri" => fieldcontext = FieldContext::Prio,
                        b"reb" => fieldcontext = FieldContext::Eb,
                        b"re_pri" => fieldcontext = FieldContext::Prio,
                        b"sense" => {
                            current_sense.position = sense_counter;
                            sense_counter += 1;
                        }
                        b"pos" => fieldcontext = FieldContext::Pos,
                        b"field" => fieldcontext = FieldContext::Field,
                        b"misc" => fieldcontext = FieldContext::Misc,
                        b"gloss" => fieldcontext = FieldContext::Gloss,
                        _ => {}
                    }
                }
                Ok(Event::Text(e)) => text_buf.push_str(std::str::from_utf8(e.as_ref())?),
                Ok(Event::GeneralRef(e)) => {
                    let name = std::str::from_utf8(e.as_ref())?;
                    match fieldcontext {
                        FieldContext::Pos => current_sense.pos.push(name.to_string()),
                        FieldContext::Field => current_sense.field.push(name.to_string()),
                        FieldContext::Misc => current_sense.misc.push(name.to_string()),
                        _ => {
                            if let Some(c) = e.resolve_char_ref()? {
                                text_buf.push(c);
                            } else if let Some(c) = expand_predefined(name) {
                                text_buf.push(c);
                            }
                        }
                    }
                }
                Ok(Event::End(e)) => match e.name().as_ref() {
                    b"ent_seq" => current_word.jmdict_id = text_buf.trim().parse::<i32>()?,
                    b"keb" => {
                        current_kanji.kanji = text_buf.trim().to_string();
                        fieldcontext = FieldContext::None;
                    }
                    b"reb" => {
                        current_reading.reading = text_buf.trim().to_string();
                        fieldcontext = FieldContext::None;
                    }
                    b"ke_pri" => {
                        let new = map_priority(text_buf.trim());
                        current_kanji.priority = match (current_kanji.priority, new) {
                            (Some(a), Some(b)) => Some(a.min(b)),
                            _ => current_kanji.priority.or(new),
                        };
                        fieldcontext = FieldContext::None;
                    }
                    b"re_pri" => {
                        let new = map_priority(text_buf.trim());
                        current_reading.priority = match (current_reading.priority, new) {
                            (Some(a), Some(b)) => Some(a.min(b)),
                            _ => current_reading.priority.or(new),
                        };
                        fieldcontext = FieldContext::None;
                    }
                    b"gloss" => {
                        current_sense.glosses.push(text_buf.trim().to_string());
                        fieldcontext = FieldContext::None;
                    }
                    b"pos" | b"field" | b"misc" => fieldcontext = FieldContext::None,
                    b"k_ele" => current_word
                        .word_kanjis
                        .push(std::mem::take(&mut current_kanji)),
                    b"r_ele" => {
                        current_reading.is_common = Some(current_reading.priority.is_some());
                        current_word
                            .word_readings
                            .push(std::mem::take(&mut current_reading));
                    }
                    b"sense" => current_word
                        .word_senses
                        .push(std::mem::take(&mut current_sense)),
                    b"entry" => {
                        sense_counter = 0;

                        let word_id: i64 = insert_word
                            .query_row(params![current_word.jmdict_id], |row| row.get(0))?;

                        for kanji in &current_word.word_kanjis {
                            insert_kanji.execute(params![word_id, kanji.kanji, kanji.priority])?;
                        }

                        for reading in &current_word.word_readings {
                            insert_reading.execute(params![
                                word_id,
                                reading.reading,
                                reading.priority,
                                reading.is_common
                            ])?;
                        }

                        for sense in &current_word.word_senses {
                            let sense_id: i64 = insert_sense
                                .query_row(params![word_id, sense.position], |row| row.get(0))?;

                            for gloss in &sense.glosses {
                                insert_gloss.execute(params![sense_id, gloss])?;
                            }

                            for (kind, codes) in [
                                ("pos", &sense.pos),
                                ("field", &sense.field),
                                ("misc", &sense.misc),
                            ] {
                                for code in codes {
                                    let id = code_id(
                                        &mut insert_code,
                                        &mut code_cache,
                                        &descriptions,
                                        kind,
                                        code,
                                    )?;
                                    insert_sense_code.execute(params![sense_id, id])?;
                                }
                            }
                        }

                        current_word = Word::default();
                        progress_bar.set_position(reader.buffer_position());
                    }
                    _ => {}
                },
                Ok(Event::Eof) => break,
                Err(e) => return Err(e.into()),
                _ => {}
            }
            buf.clear();
        }
    }

    progress_bar.finish();
    tx.commit()?;

    Ok(())
}
