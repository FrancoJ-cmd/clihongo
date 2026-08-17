use crate::i18n::{t, tf};
use rusqlite::{Connection, params};

use crate::learning::{
    cards, intros,
    learn::Taught,
    lessons::{self, kana::KanaSlide},
    selection,
    slides::{self, Advance, Slide},
};

pub fn run(conn: &Connection) -> Result<Taught, Box<dyn std::error::Error>> {
    if !intros::is_complete(conn, "welcome")? {
        slides::show(&lessons::welcome::slide())?;
        intros::mark_complete(conn, "welcome")?;
    }

    if !intros::is_complete(conn, "kana")? {
        if run_kana_deck(conn)? {
            intros::mark_complete(conn, "kana")?;
        } else {
            return Ok(Taught::Quit);
        }
    }

    if !intros::is_complete(conn, "kana_reference")? {
        slides::show(&reference_chart_slide(conn)?)?;
        intros::mark_complete(conn, "kana_reference")?;
    }

    if !intros::is_complete(conn, "numbers")?
        && let Advance::Continue = slides::present(&lessons::numbers::deck())?
    {
        intros::mark_complete(conn, "numbers")?;
    }

    Ok(Taught::Empty)
}

struct KanaDeckResult {
    completed: bool,
    confirmed_rows: Vec<(&'static str, Vec<selection::KanaRow>)>,
}

fn row_slide_view(row_slide: &lessons::kana::RowSlide, unlearned: &[selection::KanaRow]) -> Slide {
    let grid = unlearned
        .iter()
        .map(|kana| format!("{} ({})", kana.character, kana.romaji))
        .collect::<Vec<_>>()
        .join("    ");
    Slide::new(
        tf(
            "lesson.kana_row.heading",
            &[("type", row_slide.kana_type), ("title", &row_slide.title)],
        ),
        row_slide.body.clone(),
    )
    .with_subject(grid)
}

fn play_kana_deck(conn: &Connection) -> Result<KanaDeckResult, Box<dyn std::error::Error>> {
    let mut confirmed_rows = Vec::new();

    for entry in lessons::kana::deck() {
        match entry {
            KanaSlide::Note(note) => {
                let slide = Slide::new(note.heading.clone(), note.body.clone());
                if let Advance::Quit = slides::show(&slide)? {
                    return Ok(KanaDeckResult {
                        completed: false,
                        confirmed_rows,
                    });
                }
            }
            KanaSlide::Row(row_slide) => {
                let unlearned = selection::unlearned_kana_in_row(
                    conn,
                    row_slide.kana_type,
                    row_slide.row,
                    row_slide.is_combo,
                )?;
                if unlearned.is_empty() {
                    continue;
                }

                match slides::show(&row_slide_view(&row_slide, &unlearned))? {
                    Advance::Quit => {
                        return Ok(KanaDeckResult {
                            completed: false,
                            confirmed_rows,
                        });
                    }
                    Advance::Continue => confirmed_rows.push((row_slide.kana_type, unlearned)),
                }
            }
        }
    }

    Ok(KanaDeckResult {
        completed: true,
        confirmed_rows,
    })
}

fn persist_kana_progress(conn: &Connection, result: &KanaDeckResult) -> rusqlite::Result<()> {
    for (kana_type, rows) in &result.confirmed_rows {
        for kana in rows {
            cards::insert_kana_card(conn, kana.id, kana_type)?;
        }
    }
    Ok(())
}

fn run_kana_deck(conn: &Connection) -> Result<bool, Box<dyn std::error::Error>> {
    let result = play_kana_deck(conn)?;
    persist_kana_progress(conn, &result)?;
    Ok(result.completed)
}

fn reference_chart_slide(conn: &Connection) -> Result<Slide, Box<dyn std::error::Error>> {
    let mut body = String::new();

    for kana_type in ["hiragana", "katakana"] {
        body.push_str(kana_type);
        body.push('\n');

        let mut stmt =
            conn.prepare("SELECT character, romaji, row FROM kanas WHERE type = ?1 ORDER BY id")?;
        let mut rows = stmt.query(params![kana_type])?;

        let mut current_row = String::new();
        let mut line = String::new();
        while let Some(record) = rows.next()? {
            let character: String = record.get(0)?;
            let romaji: String = record.get(1)?;
            let row_name: String = record.get(2)?;

            if row_name != current_row {
                if !line.is_empty() {
                    body.push_str("  ");
                    body.push_str(line.trim_end());
                    body.push('\n');
                }
                current_row = row_name;
                line = String::new();
            }
            line.push_str(&format!("{}({})  ", character, romaji));
        }
        if !line.is_empty() {
            body.push_str("  ");
            body.push_str(line.trim_end());
            body.push('\n');
        }
        body.push('\n');
    }

    Ok(Slide::new(t("lesson.kana_reference.title"), body))
}
