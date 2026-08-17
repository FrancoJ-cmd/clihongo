use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

use rusqlite::{Connection, params};

use crate::import::progress::{bytes_bar, spinner};

struct KanjiForm {
    word_id: i64,
    priority: Option<i64>,
}

struct ReadingForm {
    word_id: i64,
    is_common: bool,
    priority: Option<i64>,
}

fn build_kanji_index(
    conn: &Connection,
) -> Result<HashMap<String, Vec<KanjiForm>>, Box<dyn std::error::Error>> {
    let mut index: HashMap<String, Vec<KanjiForm>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT kanji, word_id, priority FROM word_kanji")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let kanji: String = row.get(0)?;
        let word_id: i64 = row.get(1)?;
        let priority: Option<i64> = row.get(2)?;
        index
            .entry(kanji)
            .or_default()
            .push(KanjiForm { word_id, priority });
    }
    Ok(index)
}

fn build_reading_index(
    conn: &Connection,
) -> Result<HashMap<String, Vec<ReadingForm>>, Box<dyn std::error::Error>> {
    let mut index: HashMap<String, Vec<ReadingForm>> = HashMap::new();
    let mut stmt =
        conn.prepare("SELECT reading, word_id, is_common, priority FROM word_readings")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let reading: String = row.get(0)?;
        let word_id: i64 = row.get(1)?;
        let is_common: bool = row.get::<_, Option<bool>>(2)?.unwrap_or(false);
        let priority: Option<i64> = row.get(3)?;
        index.entry(reading).or_default().push(ReadingForm {
            word_id,
            is_common,
            priority,
        });
    }
    Ok(index)
}

fn build_kanji_primary(conn: &Connection) -> Result<HashSet<i64>, Box<dyn std::error::Error>> {
    let mut set = HashSet::new();
    let mut stmt =
        conn.prepare("SELECT DISTINCT word_id FROM word_kanji WHERE priority IS NOT NULL")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        set.insert(row.get::<_, i64>(0)?);
    }
    Ok(set)
}

fn pick_word(
    surface: &str,
    kanji_index: &HashMap<String, Vec<KanjiForm>>,
    reading_index: &HashMap<String, Vec<ReadingForm>>,
    kanji_primary: &HashSet<i64>,
) -> Option<i64> {
    if let Some(forms) = kanji_index.get(surface) {
        return forms
            .iter()
            .min_by_key(|form| (form.priority.is_none(), form.priority.unwrap_or(i64::MAX)))
            .map(|form| form.word_id);
    }
    if let Some(forms) = reading_index.get(surface) {
        return forms
            .iter()
            .min_by_key(|form| {
                (
                    kanji_primary.contains(&form.word_id),
                    !form.is_common,
                    form.priority.is_none(),
                    form.priority.unwrap_or(i64::MAX),
                )
            })
            .map(|form| form.word_id);
    }
    None
}

pub fn import(path: &Path, conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let index_bar = spinner("Leeds (index)");
    let kanji_index = build_kanji_index(conn)?;
    let reading_index = build_reading_index(conn)?;
    let kanji_primary = build_kanji_primary(conn)?;
    index_bar.finish();

    let progress_bar = bytes_bar(Some(std::fs::metadata(path)?.len()), "Leeds (rank)");
    let reader = BufReader::new(progress_bar.wrap(File::open(path)?));

    let tx = conn.unchecked_transaction()?;

    {
        let mut update =
            tx.prepare("UPDATE words SET freq_rank = ?1 WHERE id = ?2 AND freq_rank IS NULL")?;

        for line in reader.lines() {
            let line = line?;
            let mut fields = line.split_whitespace();
            let (Some(rank), Some(_freq), Some(surface)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let Ok(rank) = rank.parse::<i64>() else {
                continue;
            };

            if let Some(word_id) = pick_word(surface, &kanji_index, &reading_index, &kanji_primary)
            {
                update.execute(params![rank, word_id])?;
            }
        }
    }

    tx.commit()?;
    progress_bar.finish();

    Ok(())
}
