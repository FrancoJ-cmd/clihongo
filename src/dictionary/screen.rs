use std::io;
use std::time::Duration;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use rusqlite::Connection;

use crate::dictionary::lookup::{self, Hit};
use crate::i18n::{t, tf};
use crate::learning::teach::{KanjiStudyInfo, WordStudyInfo};
use crate::ui::{screen, theme, widgets};

const TICK: Duration = Duration::from_millis(120);
const LIST_WIDTH: u16 = 26;

enum Entry {
    Word(WordStudyInfo),
    Kanji(KanjiStudyInfo),
}

impl Entry {
    fn headword(&self) -> String {
        match self {
            Entry::Word(word) => word.headword.clone(),
            Entry::Kanji(kanji) => kanji.character.clone(),
        }
    }

    fn note(&self) -> String {
        match self {
            Entry::Word(word) => word.reading.clone(),
            Entry::Kanji(_) => t("dictionary.kanji"),
        }
    }
}

fn hydrate(conn: &Connection, hits: Vec<Hit>) -> Vec<Entry> {
    hits.into_iter()
        .filter_map(|hit| match hit {
            Hit::Word { word_id, .. } => lookup::word(conn, word_id).ok().map(Entry::Word),
            Hit::Kanji { kanji_id, .. } => lookup::kanji(conn, kanji_id).ok().map(Entry::Kanji),
        })
        .collect()
}

fn field(label: &str, value: &str) -> Vec<Line<'static>> {
    vec![
        Line::from(Span::styled(label.to_string(), theme::border_active())),
        Line::from(Span::styled(format!("  {value}"), theme::panel())),
        Line::default(),
    ]
}

fn detail(entry: &Entry, width: u16) -> Vec<Line<'static>> {
    let mut lines = Vec::new();

    match entry {
        Entry::Word(word) => {
            lines.push(Line::from(vec![
                Span::styled(word.headword.clone(), theme::title()),
                Span::styled(format!("   {}", word.reading), theme::border_active()),
            ]));
            lines.push(Line::default());

            if let Some(rank) = word.freq_rank {
                lines.extend(field(
                    &t("dictionary.frequency"),
                    &tf("dictionary.rank", &[("rank", &rank.to_string())]),
                ));
            }

            for (index, sense) in word.glosses.iter().enumerate() {
                let body = sense.join(", ");
                for (line, wrapped) in widgets::wrap(&body, width.saturating_sub(5))
                    .into_iter()
                    .enumerate()
                {
                    let marker = if line == 0 {
                        format!("{}. ", index + 1)
                    } else {
                        "   ".to_string()
                    };

                    lines.push(Line::from(vec![
                        Span::styled(marker, theme::dim()),
                        Span::styled(wrapped, theme::panel()),
                    ]));
                }
            }

            if word.glosses.is_empty() {
                lines.push(Line::from(Span::styled(
                    t("dictionary.no_glosses"),
                    theme::dim(),
                )));
            }
        }
        Entry::Kanji(kanji) => {
            lines.push(Line::from(Span::styled(
                kanji.character.clone(),
                theme::title(),
            )));
            lines.push(Line::default());

            if !kanji.meanings.is_empty() {
                lines.extend(field(&t("dictionary.meanings"), &kanji.meanings.join(", ")));
            }
            if !kanji.on_readings.is_empty() {
                lines.extend(field(&t("dictionary.on"), &kanji.on_readings.join("  ")));
            }
            if !kanji.kun_readings.is_empty() {
                lines.extend(field(&t("dictionary.kun"), &kanji.kun_readings.join("  ")));
            }
            if let Some(grade) = kanji.grade {
                lines.extend(field(
                    &t("dictionary.grade"),
                    &tf("dictionary.grade_value", &[("grade", &grade.to_string())]),
                ));
            }
            if let Some(strokes) = kanji.stroke_count {
                lines.extend(field(&t("dictionary.strokes"), &strokes.to_string()));
            }
        }
    }

    lines
}

fn draw_panel(frame: &mut Frame, selection: &str, entries: &[Entry], cursor: usize, scroll: usize) {
    let area = widgets::panel_area(frame.area());
    let block = widgets::frame(&tf("dictionary.title", &[("selection", selection)]));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [content, footer] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(t("dictionary.hint"), theme::dim()))),
        footer,
    );

    if entries.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                t("dictionary.nothing"),
                theme::dim(),
            ))),
            content,
        );
        return;
    }

    let [list, body] =
        Layout::horizontal([Constraint::Length(LIST_WIDTH), Constraint::Min(0)]).areas(content);

    let height = list.height as usize;
    let first = cursor.saturating_sub(height.saturating_sub(1));

    let rows: Vec<Line> = entries
        .iter()
        .enumerate()
        .skip(first)
        .take(height)
        .map(|(index, entry)| {
            let marker = if index == cursor { "▸ " } else { "  " };
            let style = if index == cursor {
                theme::selected()
            } else {
                theme::panel()
            };

            Line::from(vec![
                Span::styled(marker, theme::cursor()),
                Span::styled(entry.headword(), style),
                Span::styled(format!("  {}", entry.note()), theme::dim()),
            ])
        })
        .collect();

    frame.render_widget(Paragraph::new(rows), list);

    let lines = detail(&entries[cursor], body.width);
    let visible: Vec<Line> = lines
        .into_iter()
        .skip(scroll)
        .take(body.height as usize)
        .collect();

    frame.render_widget(Paragraph::new(visible), body);
}

pub fn preview(frame: &mut Frame, conn: &Connection, selection: &str, cursor: usize) {
    let entries = hydrate(conn, lookup::lookup(conn, selection).unwrap_or_default());

    draw_panel(frame, selection, &entries, cursor, 0);
}

pub fn run(conn: &Connection, selection: &str) -> io::Result<()> {
    let entries = hydrate(conn, lookup::lookup(conn, selection).unwrap_or_default());
    let mut cursor = 0;
    let mut scroll = 0;

    loop {
        screen::draw(|frame| draw_panel(frame, selection, &entries, cursor, scroll))?;

        match screen::key(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) | Some(KeyCode::Enter) => {
                return Ok(());
            }
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => {
                cursor = (cursor + 1).min(entries.len().saturating_sub(1));
                scroll = 0;
            }
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => {
                cursor = cursor.saturating_sub(1);
                scroll = 0;
            }
            Some(KeyCode::PageDown) | Some(KeyCode::Char(' ')) => scroll += 5,
            Some(KeyCode::PageUp) => scroll = scroll.saturating_sub(5),
            _ => {}
        }
    }
}
