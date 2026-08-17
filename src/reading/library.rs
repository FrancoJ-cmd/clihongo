use std::collections::HashSet;
use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, params};

use crate::reading::document::{Listing, Unit};
use crate::reading::source::{Fetched, Result, Source};
use crate::utils::script::is_kanji;
use crate::utils::time::now_unix;

pub struct StoredUnit {
    pub id: i64,
    pub position: i64,
    pub unit: Unit,
}

pub struct DocumentRow {
    pub id: i64,
    pub source: String,
    pub source_ref: String,
    pub kind: String,
    pub title: String,
    pub url: Option<String>,
    pub lang: String,
    pub license: Option<String>,
    pub reading: Option<String>,
    pub last_position: Option<i64>,
    pub last_opened_at: Option<i64>,
    pub shortcut: bool,
    pub last_chapter: Option<String>,
    pub units: i64,
    pub notes: i64,
}

const DOCUMENT_COLUMNS: &str = "
    d.id, d.source, d.source_ref, d.kind, d.title, d.url, d.lang, d.license,
    d.reading, d.last_position, d.last_opened_at, d.shortcut, d.last_chapter,
    (SELECT COUNT(*) FROM document_units u WHERE u.document_id = d.id),
    (SELECT COUNT(*) FROM document_notes n WHERE n.document_id = d.id)
";

fn document_row(row: &rusqlite::Row) -> rusqlite::Result<DocumentRow> {
    Ok(DocumentRow {
        id: row.get(0)?,
        source: row.get(1)?,
        source_ref: row.get(2)?,
        kind: row.get(3)?,
        title: row.get(4)?,
        url: row.get(5)?,
        lang: row.get(6)?,
        license: row.get(7)?,
        reading: row.get(8)?,
        last_position: row.get(9)?,
        last_opened_at: row.get(10)?,
        shortcut: row.get::<_, i64>(11)? == 1,
        last_chapter: row.get(12)?,
        units: row.get(13)?,
        notes: row.get(14)?,
    })
}

fn columns(unit: &Unit) -> (&'static str, Option<&str>, Option<String>, Option<i64>) {
    match unit {
        Unit::Heading { level, text } => {
            ("heading", Some(text.as_str()), None, Some(*level as i64))
        }
        Unit::Text(text) => ("text", Some(text.as_str()), None, None),
        Unit::Image(path) => ("image", None, Some(path.display().to_string()), None),
    }
}

fn annotated_beyond(conn: &Connection, document_id: i64, position: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*)
         FROM document_notes n
         JOIN document_units u ON u.id = n.unit_id
         WHERE u.document_id = ?1 AND u.position >= ?2",
        params![document_id, position],
        |row| row.get(0),
    )
}

pub fn store(
    conn: &Connection,
    source: &dyn Source,
    reference: &str,
    fetched: &Fetched,
) -> Result<i64> {
    let now = now_unix();
    let batch = conn.unchecked_transaction()?;

    let document_id: i64 = conn.query_row(
        "INSERT INTO documents
            (source, source_ref, kind, title, author, reading, url, lang, license, revision,
             fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT (source, source_ref) DO UPDATE SET
            title = excluded.title,
            author = excluded.author,
            reading = excluded.reading,
            url = excluded.url,
            lang = excluded.lang,
            license = excluded.license,
            revision = excluded.revision,
            fetched_at = excluded.fetched_at
         RETURNING id",
        params![
            source.id(),
            reference,
            source.kind().as_str(),
            fetched.title,
            fetched.author,
            fetched.reading,
            fetched.url,
            fetched.lang,
            fetched.license,
            fetched.revision,
            now,
        ],
        |row| row.get(0),
    )?;

    let kept = fetched.units.len() as i64;

    if annotated_beyond(conn, document_id, kept)? > 0 {
        return Err(format!(
            "{} has notes on paragraphs the new revision no longer contains",
            fetched.title
        )
        .into());
    }

    let mut update = conn.prepare(
        "UPDATE document_units SET kind = ?3, text = ?4, image_path = ?5, level = ?6
         WHERE document_id = ?1 AND position = ?2",
    )?;
    let mut insert = conn.prepare(
        "INSERT INTO document_units (document_id, position, kind, text, image_path, level)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;

    for (position, unit) in fetched.units.iter().enumerate() {
        let (kind, text, image_path, level) = columns(unit);
        let position = position as i64;
        let bindings = params![document_id, position, kind, text, image_path, level];

        if update.execute(bindings)? == 0 {
            insert.execute(bindings)?;
        }
    }

    conn.execute(
        "DELETE FROM document_units WHERE document_id = ?1 AND position >= ?2",
        params![document_id, kept],
    )?;

    conn.execute(
        "UPDATE documents SET last_position = MIN(last_position, ?2) WHERE id = ?1",
        params![document_id, kept.saturating_sub(1)],
    )?;

    update.finalize()?;
    insert.finalize()?;
    batch.commit()?;

    Ok(document_id)
}

pub fn find(conn: &Connection, source_id: &str, reference: &str) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT id FROM documents WHERE source = ?1 AND source_ref = ?2",
        params![source_id, reference],
        |row| row.get(0),
    )
    .optional()
}

pub fn document(conn: &Connection, document_id: i64) -> rusqlite::Result<DocumentRow> {
    conn.query_row(
        &format!("SELECT {DOCUMENT_COLUMNS} FROM documents d WHERE d.id = ?1"),
        params![document_id],
        document_row,
    )
}

pub fn recent(conn: &Connection, limit: i64) -> rusqlite::Result<Vec<DocumentRow>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {DOCUMENT_COLUMNS}
         FROM documents d
         ORDER BY d.last_opened_at IS NULL, d.last_opened_at DESC, d.fetched_at DESC
         LIMIT ?1"
    ))?;

    let rows = stmt.query_map(params![limit], document_row)?;

    rows.collect()
}

pub fn units(conn: &Connection, document_id: i64) -> rusqlite::Result<Vec<StoredUnit>> {
    let mut stmt = conn.prepare(
        "SELECT id, position, kind, text, image_path, level
         FROM document_units
         WHERE document_id = ?1
         ORDER BY position",
    )?;

    let rows = stmt.query_map(params![document_id], |row| {
        let kind: String = row.get(2)?;
        let text: Option<String> = row.get(3)?;
        let image_path: Option<String> = row.get(4)?;
        let level: Option<i64> = row.get(5)?;

        let unit = match kind.as_str() {
            "heading" => Unit::Heading {
                level: level.unwrap_or(2) as u8,
                text: text.unwrap_or_default(),
            },
            "image" => Unit::Image(PathBuf::from(image_path.unwrap_or_default())),
            _ => Unit::Text(text.unwrap_or_default()),
        };

        Ok(StoredUnit {
            id: row.get(0)?,
            position: row.get(1)?,
            unit,
        })
    })?;

    rows.collect()
}

pub fn coverage(conn: &Connection, document_id: i64) -> rusqlite::Result<f64> {
    let mut present_kanji: HashSet<char> = HashSet::new();

    for stored in units(conn, document_id)? {
        match stored.unit {
            Unit::Heading { text, .. } | Unit::Text(text) => {
                present_kanji.extend(text.chars().filter(is_kanji))
            }
            Unit::Image(_) => {}
        }
    }

    let total = present_kanji.len();

    if total == 0 {
        return Ok(1.0);
    }

    let mut stmt = conn.prepare("SELECT character FROM kanjis WHERE id IN (SELECT DISTINCT kanji_id FROM cards WHERE kanji_id IS NOT NULL)")?;

    let learned: HashSet<char> = stmt
        .query_map(params![], |row| row.get::<_, String>(0))?
        .filter_map(|character| character.ok()?.chars().next())
        .collect();

    let known = present_kanji
        .iter()
        .filter(|kanji| learned.contains(kanji))
        .count();

    Ok(known as f64 / total as f64)
}
pub fn open(conn: &Connection, document_id: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE documents SET last_opened_at = ?2 WHERE id = ?1",
        params![document_id, now_unix()],
    )?;

    Ok(())
}

pub fn shortcut(
    conn: &Connection,
    source: &dyn Source,
    listing: &Listing,
    lang: &str,
) -> rusqlite::Result<i64> {
    conn.query_row(
        "INSERT INTO documents
            (source, source_ref, kind, title, lang, fetched_at, shortcut)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)
         ON CONFLICT (source, source_ref) DO UPDATE SET
            title = excluded.title
         RETURNING id",
        params![
            source.id(),
            listing.reference,
            source.kind().as_str(),
            listing.title,
            lang,
            now_unix(),
        ],
        |row| row.get(0),
    )
}

pub fn set_chapter(
    conn: &Connection,
    document_id: i64,
    chapter: &str,
    position: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE documents SET last_chapter = ?2, last_position = ?3, last_opened_at = ?4
         WHERE id = ?1",
        params![document_id, chapter, position, now_unix()],
    )?;

    Ok(())
}

pub fn set_position(conn: &Connection, document_id: i64, position: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE documents SET last_position = ?2 WHERE id = ?1",
        params![document_id, position],
    )?;

    Ok(())
}

pub fn remove(conn: &Connection, document_id: i64) -> rusqlite::Result<()> {
    let origin: Option<(String, String)> = conn
        .query_row(
            "SELECT source, source_ref FROM documents WHERE id = ?1",
            params![document_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;

    let batch = conn.unchecked_transaction()?;

    conn.execute(
        "DELETE FROM document_notes WHERE document_id = ?1",
        params![document_id],
    )?;
    conn.execute(
        "DELETE FROM document_units WHERE document_id = ?1",
        params![document_id],
    )?;
    conn.execute("DELETE FROM documents WHERE id = ?1", params![document_id])?;

    batch.commit()?;

    if let Some((source, reference)) = origin {
        let _ = crate::reading::images::forget(&source, &reference);
    }

    Ok(())
}
