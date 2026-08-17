use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

use rusqlite::{Connection, params};

use crate::import::progress::{bytes_bar, spinner};

type WordIndex = HashMap<String, Vec<i64>>;

enum Paren {
    Id(i64),
    Reading(String),
}

fn build_index(conn: &Connection, query: &str) -> Result<WordIndex, Box<dyn std::error::Error>> {
    let mut index = WordIndex::new();
    let mut stmt = conn.prepare(query)?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let surface: String = row.get(0)?;
        let word_id: i64 = row.get(1)?;
        index.entry(surface).or_default().push(word_id);
    }
    Ok(index)
}

fn build_map(
    conn: &Connection,
    query: &str,
) -> Result<HashMap<i64, i64>, Box<dyn std::error::Error>> {
    let mut map = HashMap::new();
    let mut stmt = conn.prepare(query)?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let key: i64 = row.get(0)?;
        let value: i64 = row.get(1)?;
        map.insert(key, value);
    }
    Ok(map)
}

fn build_id_set(
    conn: &Connection,
    query: &str,
) -> Result<HashSet<i64>, Box<dyn std::error::Error>> {
    let mut set = HashSet::new();
    let mut stmt = conn.prepare(query)?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        set.insert(row.get::<_, i64>(0)?);
    }
    Ok(set)
}

fn pick_kana(ids: &[i64], has_kanji: &HashSet<i64>) -> Option<i64> {
    ids.iter()
        .find(|id| !has_kanji.contains(id))
        .or_else(|| ids.first())
        .copied()
}

fn parse_token(token: &str) -> Option<(String, Option<Paren>)> {
    let headword: String = token
        .chars()
        .take_while(|c| !matches!(c, '(' | '[' | '{' | '|' | '~'))
        .collect();
    if headword.is_empty() {
        return None;
    }
    let paren = token
        .split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .and_then(|(inner, _)| match inner.strip_prefix('#') {
            Some(id) => id.parse::<i64>().ok().map(Paren::Id),
            None => Some(Paren::Reading(inner.to_string())),
        });
    Some((headword, paren))
}

fn match_word(
    headword: &str,
    paren: Option<&Paren>,
    kanji_index: &WordIndex,
    reading_index: &WordIndex,
    jmdict_index: &HashMap<i64, i64>,
    has_kanji: &HashSet<i64>,
) -> Option<i64> {
    match paren {
        Some(Paren::Id(id)) => return jmdict_index.get(id).copied(),
        Some(Paren::Reading(reading)) => {
            if let (Some(by_kanji), Some(by_reading)) =
                (kanji_index.get(headword), reading_index.get(reading))
                && let Some(word_id) = by_reading.iter().find(|id| by_kanji.contains(id))
            {
                return Some(*word_id);
            }
            if let Some(word_id) = reading_index
                .get(headword)
                .and_then(|ids| pick_kana(ids, has_kanji))
            {
                return Some(word_id);
            }
            if let Some(ids) = reading_index.get(reading) {
                return ids.first().copied();
            }
        }
        None => {}
    }
    if let Some(ids) = kanji_index.get(headword) {
        return ids.first().copied();
    }
    reading_index
        .get(headword)
        .and_then(|ids| pick_kana(ids, has_kanji))
}

pub fn import(path: &Path, conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let index_bar = spinner("Indices (index)");
    let kanji_index = build_index(conn, "SELECT kanji, word_id FROM word_kanji")?;
    let reading_index = build_index(
        conn,
        "SELECT reading, word_id FROM word_readings ORDER BY is_common DESC",
    )?;
    let jmdict_index = build_map(conn, "SELECT jmdict_id, id FROM words")?;
    let sentence_map = build_map(conn, "SELECT tatoeba_id, id FROM sentences")?;
    let has_kanji = build_id_set(conn, "SELECT DISTINCT word_id FROM word_kanji")?;
    index_bar.finish();

    let progress_bar = bytes_bar(Some(std::fs::metadata(path)?.len()), "Indices (link)");
    let reader = BufReader::new(progress_bar.wrap(File::open(path)?));

    let tx = conn.unchecked_transaction()?;
    {
        let mut insert = tx.prepare(
            "INSERT OR IGNORE INTO sentence_words (sentence_id, word_id) VALUES (?1, ?2)",
        )?;

        for line in reader.lines() {
            let line = line?;
            let mut fields = line.splitn(3, '\t');
            let (Some(tatoeba_id), _, Some(tokens)) = (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let Ok(tatoeba_id) = tatoeba_id.parse::<i64>() else {
                continue;
            };
            let Some(&sentence_id) = sentence_map.get(&tatoeba_id) else {
                continue;
            };

            for token in tokens.split_whitespace() {
                let Some((headword, paren)) = parse_token(token) else {
                    continue;
                };
                if let Some(word_id) = match_word(
                    &headword,
                    paren.as_ref(),
                    &kanji_index,
                    &reading_index,
                    &jmdict_index,
                    &has_kanji,
                ) {
                    insert.execute(params![sentence_id, word_id])?;
                }
            }
        }
    }
    tx.commit()?;
    progress_bar.finish();

    Ok(())
}
