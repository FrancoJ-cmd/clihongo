use std::path::Path;

use quick_xml::events::Event;
use quick_xml::reader::Reader;
use rusqlite::{Connection, params};

use crate::import::{progress::bytes_bar, xml::expand_predefined};

#[derive(Default)]
struct Kanji {
    character: String,
    stroke_count: Option<i32>,
    grade: Option<i32>,
    jlpt_level: Option<i32>,
    readings: Vec<(String, String)>,
    meanings: Vec<(String, String)>,
}

pub fn import(path: &Path, conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let mut kanji = Kanji::default();
    let mut current_reading_type: Option<String> = None;
    let mut current_meaning_lang: Option<String> = None;
    let mut text_buf = String::new();
    let progress_bar = bytes_bar(Some(std::fs::metadata(path)?.len()), "KanjiDic2 (parse)");

    let tx = conn.unchecked_transaction()?;

    {
        let mut insert_kanji = tx.prepare(
            "INSERT INTO kanjis (character, stroke_count, grade, jlpt_level) VALUES (?1, ?2, ?3, ?4) RETURNING id",
        )?;
        let mut insert_reading =
            tx.prepare("INSERT INTO kanji_readings (kanji_id, reading, type) VALUES (?1, ?2, ?3)")?;
        let mut insert_meaning =
            tx.prepare("INSERT INTO kanji_meanings (kanji_id, lang, meaning) VALUES (?1, ?2, ?3)")?;

        let mut reader = Reader::from_file(path)?;
        reader.config_mut().trim_text(false);
        let mut buf = Vec::new();

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(e)) => {
                    text_buf.clear();
                    match e.name().as_ref() {
                        b"reading" => {
                            current_reading_type = None;
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"r_type" {
                                    current_reading_type =
                                        Some(std::str::from_utf8(&attr.value)?.to_string());
                                }
                            }
                        }
                        b"meaning" => {
                            current_meaning_lang = Some("en".to_string());
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"m_lang" {
                                    current_meaning_lang =
                                        Some(std::str::from_utf8(&attr.value)?.to_string());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Ok(Event::Text(e)) => text_buf.push_str(std::str::from_utf8(e.as_ref())?),
                Ok(Event::GeneralRef(e)) => {
                    let name = std::str::from_utf8(e.as_ref())?;
                    if let Some(c) = e.resolve_char_ref()? {
                        text_buf.push(c);
                    } else if let Some(c) = expand_predefined(name) {
                        text_buf.push(c);
                    }
                }
                Ok(Event::End(e)) => match e.name().as_ref() {
                    b"literal" => kanji.character = text_buf.trim().to_string(),
                    b"grade" => kanji.grade = text_buf.trim().parse().ok(),
                    b"jlpt" => kanji.jlpt_level = text_buf.trim().parse().ok(),
                    b"stroke_count" => {
                        if kanji.stroke_count.is_none() {
                            kanji.stroke_count = text_buf.trim().parse().ok();
                        }
                    }
                    b"reading" => {
                        let reading = text_buf.trim().to_string();
                        match current_reading_type.as_deref() {
                            Some("ja_on") => kanji.readings.push((reading, "on".to_string())),
                            Some("ja_kun") => kanji.readings.push((reading, "kun".to_string())),
                            _ => {}
                        }
                        current_reading_type = None;
                    }
                    b"meaning" => {
                        if let Some(lang) = current_meaning_lang.take() {
                            kanji.meanings.push((text_buf.trim().to_string(), lang));
                        }
                    }
                    b"character" => {
                        let kanji_id: i64 = insert_kanji.query_row(
                            params![
                                kanji.character,
                                kanji.stroke_count,
                                kanji.grade,
                                kanji.jlpt_level
                            ],
                            |row| row.get(0),
                        )?;

                        for (reading, kind) in &kanji.readings {
                            insert_reading.execute(params![kanji_id, reading, kind])?;
                        }

                        for (meaning, lang) in &kanji.meanings {
                            insert_meaning.execute(params![kanji_id, lang, meaning])?;
                        }

                        kanji = Kanji::default();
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
