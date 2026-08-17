use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

use rusqlite::{Connection, params};

use crate::import::progress::{bytes_bar, spinner};

fn sentence_index(conn: &Connection) -> rusqlite::Result<std::collections::HashMap<i64, i64>> {
    let mut stmt = conn.prepare("SELECT tatoeba_id, id FROM sentences")?;
    let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;

    rows.collect()
}

pub fn import(path: &Path, conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let index_bar = spinner("Audio (index)");
    let sentences = sentence_index(conn)?;
    index_bar.finish();

    let progress_bar = bytes_bar(Some(std::fs::metadata(path)?.len()), "Audio (link)");
    let batch = conn.unchecked_transaction()?;

    {
        let mut insert = batch.prepare(
            "INSERT OR IGNORE INTO audio_files
                (sentence_id, audio_id, username, license, attribution)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        let mut mark = batch.prepare("UPDATE sentences SET has_audio = 1 WHERE id = ?1")?;

        for line in BufReader::new(File::open(path)?).lines() {
            let line = line?;
            progress_bar.advance(line.len() as u64 + 1);

            let mut fields = line.split('\t');
            let (Some(sentence), Some(audio)) = (fields.next(), fields.next()) else {
                continue;
            };
            let (Ok(tatoeba_id), Ok(audio_id)) = (sentence.parse::<i64>(), audio.parse::<i64>())
            else {
                continue;
            };
            let Some(sentence_id) = sentences.get(&tatoeba_id) else {
                continue;
            };

            let username = fields.next().filter(|value| !value.is_empty());
            let license = fields.next().filter(|value| !value.is_empty());
            let attribution = fields.next().filter(|value| !value.is_empty());

            if insert.execute(params![
                sentence_id,
                audio_id,
                username,
                license,
                attribution
            ])? > 0
            {
                mark.execute(params![sentence_id])?;
            }
        }
    }

    batch.commit()?;
    progress_bar.finish();

    Ok(())
}
