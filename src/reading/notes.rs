use rusqlite::{Connection, params};

use crate::utils::time::now_unix;

#[derive(Clone, Copy, PartialEq)]
pub enum NoteKind {
    Bookmark,
    Highlight,
    Note,
}

pub struct NoteRow {
    pub id: i64,
    pub unit_id: i64,
    pub position: i64,
    pub char_start: Option<i64>,
    pub char_end: Option<i64>,
    pub selected_text: Option<String>,
    pub label: Option<String>,
    pub note: Option<String>,
    pub created_at: i64,
}

impl NoteRow {
    pub fn kind(&self) -> NoteKind {
        match (self.char_start.is_some(), self.note.is_some()) {
            (_, true) => NoteKind::Note,
            (true, false) => NoteKind::Highlight,
            (false, false) => NoteKind::Bookmark,
        }
    }
}

const NOTE_COLUMNS: &str = "
    n.id, n.unit_id, u.position, n.char_start, n.char_end,
    n.selected_text, n.label, n.note, n.created_at
";

fn note_row(row: &rusqlite::Row) -> rusqlite::Result<NoteRow> {
    Ok(NoteRow {
        id: row.get(0)?,
        unit_id: row.get(1)?,
        position: row.get(2)?,
        char_start: row.get(3)?,
        char_end: row.get(4)?,
        selected_text: row.get(5)?,
        label: row.get(6)?,
        note: row.get(7)?,
        created_at: row.get(8)?,
    })
}

pub fn add(
    conn: &Connection,
    document_id: i64,
    unit_id: i64,
    range: Option<(i64, i64)>,
    selected_text: Option<&str>,
    label: Option<&str>,
    note: Option<&str>,
) -> rusqlite::Result<i64> {
    let now = now_unix();
    let (char_start, char_end) = match range {
        Some((start, end)) => (Some(start), Some(end)),
        None => (None, None),
    };

    conn.query_row(
        "INSERT INTO document_notes
            (document_id, unit_id, char_start, char_end, selected_text, label, note,
             created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
         RETURNING id",
        params![
            document_id,
            unit_id,
            char_start,
            char_end,
            selected_text,
            label,
            note,
            now
        ],
        |row| row.get(0),
    )
}

pub fn update(
    conn: &Connection,
    note_id: i64,
    label: Option<&str>,
    note: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE document_notes SET label = ?2, note = ?3, updated_at = ?4 WHERE id = ?1",
        params![note_id, label, note, now_unix()],
    )?;

    Ok(())
}

pub fn remove(conn: &Connection, note_id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM document_notes WHERE id = ?1", params![note_id])?;

    Ok(())
}

pub fn for_document(conn: &Connection, document_id: i64) -> rusqlite::Result<Vec<NoteRow>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {NOTE_COLUMNS}
         FROM document_notes n
         JOIN document_units u ON u.id = n.unit_id
         WHERE n.document_id = ?1
         ORDER BY u.position, n.char_start IS NULL, n.char_start, n.id"
    ))?;

    let rows = stmt.query_map(params![document_id], note_row)?;

    rows.collect()
}

pub fn by_label(
    conn: &Connection,
    document_id: i64,
    label: &str,
) -> rusqlite::Result<Vec<NoteRow>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {NOTE_COLUMNS}
         FROM document_notes n
         JOIN document_units u ON u.id = n.unit_id
         WHERE n.document_id = ?1 AND n.label IS ?2
         ORDER BY u.position, n.char_start IS NULL, n.char_start, n.id"
    ))?;

    let rows = stmt.query_map(params![document_id, label], note_row)?;

    rows.collect()
}

pub fn labels(conn: &Connection, document_id: i64) -> rusqlite::Result<Vec<(String, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT label, COUNT(*)
         FROM document_notes
         WHERE document_id = ?1 AND label IS NOT NULL
         GROUP BY label
         ORDER BY COUNT(*) DESC, label",
    )?;

    let rows = stmt.query_map(params![document_id], |row| Ok((row.get(0)?, row.get(1)?)))?;

    rows.collect()
}

pub fn for_unit(conn: &Connection, unit_id: i64) -> rusqlite::Result<Vec<NoteRow>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {NOTE_COLUMNS}
         FROM document_notes n
         JOIN document_units u ON u.id = n.unit_id
         WHERE n.unit_id = ?1
         ORDER BY n.char_start IS NULL, n.char_start, n.id"
    ))?;

    let rows = stmt.query_map(params![unit_id], note_row)?;

    rows.collect()
}
