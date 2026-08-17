use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

use rusqlite::{Connection, OptionalExtension, params};

use crate::import::progress::{bytes_bar, items_bar};

pub fn parse_sentences(
    path: &Path,
    lang_code: &str,
) -> Result<HashMap<i64, String>, Box<dyn std::error::Error>> {
    let file = File::open(path.join(format!("{lang_code}_sentences.tsv")))?;
    let progress_bar = bytes_bar(
        Some(file.metadata()?.len()),
        &format!("Tatoeba {lang_code} (parse)"),
    );
    let reader = BufReader::new(progress_bar.wrap(file));
    let mut map: HashMap<i64, String> = HashMap::new();

    for line in reader.lines() {
        let line = line?;
        let mut parts = line.splitn(3, '\t');
        if let Ok(id) = parts.next().unwrap_or("").parse::<i64>() {
            let _lang = parts.next().unwrap_or("");
            let text = parts.next().unwrap_or("").to_string();
            map.insert(id, text);
        }
    }

    progress_bar.finish();
    Ok(map)
}

pub fn parse_links(
    dir: &Path,
    jpn_map: &HashMap<i64, String>,
    lang_map: &HashMap<i64, String>,
) -> Result<HashMap<i64, i64>, Box<dyn std::error::Error>> {
    let file = File::open(dir.join("links.csv"))?;
    let progress_bar = bytes_bar(Some(file.metadata()?.len()), "Tatoeba links (parse)");
    let reader = BufReader::new(progress_bar.wrap(file));
    let mut map: HashMap<i64, i64> = HashMap::new();

    for line in reader.lines() {
        let line = line?;
        let mut parts = line.splitn(2, '\t');
        if let Ok(id_a) = parts.next().unwrap_or("").parse::<i64>()
            && let Ok(id_b) = parts.next().unwrap_or("").parse::<i64>()
        {
            if jpn_map.contains_key(&id_a) && lang_map.contains_key(&id_b) {
                map.insert(id_a, id_b);
            } else if jpn_map.contains_key(&id_b) && lang_map.contains_key(&id_a) {
                map.insert(id_b, id_a);
            }
        }
    }

    progress_bar.finish();
    Ok(map)
}

pub fn load_sentences(
    jpn_map: HashMap<i64, String>,
    eng_map: HashMap<i64, String>,
    links: HashMap<i64, i64>,
    conn: &Connection,
) -> Result<(), Box<dyn std::error::Error>> {
    let tx = conn.unchecked_transaction()?;
    let progress_bar = items_bar(links.len() as u64, "sentences");

    {
        let mut insert_sentence =
            tx.prepare("INSERT OR IGNORE INTO sentences (tatoeba_id, japanese, english, has_audio) VALUES (?1, ?2, ?3, false)")?;

        for (jpn_id, eng_id) in links {
            if let Some(jpn) = jpn_map.get(&jpn_id)
                && let Some(eng) = eng_map.get(&eng_id)
            {
                insert_sentence.execute(params![jpn_id, jpn, eng])?;
            }
            progress_bar.advance(1);
        }
        progress_bar.finish();
    }

    tx.commit()?;

    Ok(())
}

pub fn load_lang_sentences(
    lang_map: HashMap<i64, String>,
    links: HashMap<i64, i64>,
    lang_code: &str,
    conn: &Connection,
) -> Result<(), Box<dyn std::error::Error>> {
    let tx = conn.unchecked_transaction()?;

    {
        let mut get_sentence_id = tx.prepare("SELECT id FROM sentences WHERE tatoeba_id = ?1")?;

        let mut insert_sentence = tx.prepare(
            "INSERT OR IGNORE INTO sentence_translations (sentence_id, lang, text) VALUES (?1, ?2, ?3)",
        )?;

        for (jpn_id, lang_id) in links {
            if let Some(lang) = lang_map.get(&lang_id) {
                let sentence_id: Option<i64> = get_sentence_id
                    .query_row(params![jpn_id], |row| row.get(0))
                    .optional()?;

                if let Some(sentence_id) = sentence_id {
                    insert_sentence.execute(params![sentence_id, lang_code, lang])?;
                }
            }
        }
    }

    tx.commit()?;

    Ok(())
}
