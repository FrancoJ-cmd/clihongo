use std::io;
use std::time::Duration;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use rusqlite::Connection;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::dictionary::{self, segment};
use crate::i18n::{t, tf, tn};
use crate::reading::document::{Listing, Measure, Unit};
use crate::reading::library::{self, DocumentRow, StoredUnit};
use crate::reading::notes::{self, NoteKind, NoteRow};
use crate::reading::source::{self, Fetched, Source};
use crate::reading::{import, local};
use crate::settings;
use crate::ui::{screen, theme, widgets};
use crate::utils::romaji::{fold, to_kana};

const TICK: Duration = Duration::from_millis(120);
const SUGGEST: usize = 20;
const RESULTS: usize = 20;
const RECENT: i64 = 20;
const GUTTER: usize = 4;
const MIN_READING: u16 = 56;
const POST_IT_WIDTH: u16 = 24;
const POST_IT_GAP: u16 = 4;
const CHROME: u16 = 4;
const POST_IT_LINES: usize = 2;
const PREVIEW_WIDTH: usize = 42;
const MAX_HINT_LINES: usize = 3;
const LEAD: usize = 15;

enum Page {
    Library,
    Sources,
    Listing(usize),
    Reader(i64),
}

struct Cursor {
    selected: usize,
}

impl Cursor {
    fn new() -> Self {
        Self { selected: 0 }
    }

    fn step(&mut self, delta: isize, length: usize) {
        if length == 0 {
            self.selected = 0;
            return;
        }

        let last = length as isize - 1;
        self.selected = (self.selected as isize + delta).clamp(0, last) as usize;
    }
}

fn measure(listing: &Listing) -> String {
    match listing.measure {
        Some(Measure::Views(views)) => tf("reading.measure.views", &[("count", &thousands(views))]),
        Some(Measure::Words(words)) => tf("reading.measure.words", &[("count", &thousands(words))]),
        Some(Measure::Chars(chars)) => tf("reading.measure.chars", &[("count", &thousands(chars))]),
        Some(Measure::Chapters(chapters)) => tn(
            "reading.measure.chapters",
            chapters,
            &[("count", &thousands(chapters))],
        ),
        None => String::new(),
    }
}

fn matches(document: &DocumentRow, query: &str) -> bool {
    if document
        .title
        .to_lowercase()
        .contains(&query.to_lowercase())
    {
        return true;
    }

    let typed = fold(&to_kana(query));
    if typed.is_empty() {
        return false;
    }

    fold(&document.title).contains(&typed)
        || document
            .reading
            .as_deref()
            .is_some_and(|reading| fold(reading).contains(&typed))
}

fn clip(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_string();
    }

    let mut out = String::new();
    let mut filled = 0;

    for character in text.chars() {
        let step = UnicodeWidthChar::width(character).unwrap_or(0);
        if filled + step > width.saturating_sub(1) {
            break;
        }
        out.push(character);
        filled += step;
    }

    out.push('…');

    out
}

fn thousands(value: i64) -> String {
    let digits = value.abs().to_string();
    let mut out = String::new();

    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }

    if value < 0 { format!("-{out}") } else { out }
}

fn panel(frame: &mut Frame, title: &str, hint: &str) -> ratatui::layout::Rect {
    let area = widgets::panel_area(frame.area());
    let block = widgets::frame(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [content, footer] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(hint.to_string(), theme::dim()))),
        footer,
    );

    content
}

fn row(label: &str, note: &str, selected: bool, width: u16) -> Line<'static> {
    let marker = if selected { "▸" } else { " " };
    let style = if selected {
        theme::selected()
    } else {
        theme::panel()
    };

    let room = (width as usize).saturating_sub(GUTTER + note.width() + 2);

    Line::from(vec![
        Span::styled(format!("  {marker}  "), theme::cursor()),
        Span::styled(clip(label, room), style),
        Span::styled(format!("  {note}"), theme::dim()),
    ])
}

fn visible(cursor: &Cursor, height: usize, length: usize) -> (usize, usize) {
    if length <= height {
        return (0, length);
    }

    let first = cursor
        .selected
        .saturating_sub(height / 2)
        .min(length - height);

    (first, first + height)
}

const KINDS: [Option<&str>; 4] = [None, Some("article"), Some("book"), Some("manga")];

fn tabs(active: usize) -> Line<'static> {
    let mut spans = vec![Span::styled("  ", theme::dim())];

    for (index, kind) in KINDS.iter().enumerate() {
        let label = match kind {
            Some(kind) => t(&format!("reading.kind.{kind}")),
            None => t("reading.kind.all"),
        };
        let style = if index == active {
            theme::selected()
        } else {
            theme::dim()
        };

        spans.push(Span::styled(format!(" {label} "), style));
        if index + 1 < KINDS.len() {
            spans.push(Span::styled("·", theme::border()));
        }
    }

    Line::from(spans)
}

fn draw_library(
    frame: &mut Frame,
    documents: &[DocumentRow],
    cursor: &Cursor,
    filter: usize,
    search: Option<&str>,
) {
    let content = panel(frame, &t("reading.title"), &t("reading.library_hint"));
    let [header, list] = Layout::vertical([Constraint::Length(2), Constraint::Min(0)])
        .areas(widgets::measure(content));

    let mut heading = vec![tabs(filter)];

    if let Some(search) = search {
        heading.push(Line::from(vec![
            Span::styled("   /", theme::cursor()),
            Span::styled(search.to_string(), theme::selected()),
            Span::styled(
                format!(
                    "   {}",
                    tn(
                        "reading.matches",
                        documents.len() as i64,
                        &[("count", &documents.len().to_string()),]
                    )
                ),
                theme::dim(),
            ),
        ]));
    }

    frame.render_widget(Paragraph::new(heading), header);

    if documents.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(t("reading.empty"), theme::dim())))
                .wrap(Wrap { trim: false }),
            list,
        );
        return;
    }

    let height = list.height as usize;
    let (first, last) = visible(cursor, height, documents.len());

    let lines: Vec<Line> = documents[first..last]
        .iter()
        .enumerate()
        .map(|(offset, document)| {
            let index = first + offset;
            let note = tf(
                "reading.document_note",
                &[
                    ("source", &source::named(&document.source)),
                    ("units", &document.units.to_string()),
                    ("notes", &document.notes.to_string()),
                ],
            );

            row(&document.title, &note, index == cursor.selected, list.width)
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), list);
}

fn follow_block(opened: usize, closed: usize, height: u16) -> u16 {
    let height = height as usize;
    let below = closed.saturating_sub(height);

    below.min(opened) as u16
}

fn draw_sources(frame: &mut Frame, sources: &[Box<dyn Source>], cursor: &Cursor) {
    let content = panel(frame, &t("reading.sources"), &t("reading.sources_hint"));
    let area = widgets::measure(content);

    let mut lines = Vec::new();

    for (key, style) in [
        ("reading.notice.legal", theme::dim()),
        ("reading.notice.missing", theme::dim()),
        ("reading.notice.custom", theme::border_active()),
    ] {
        for wrapped in widgets::wrap(&t(key), area.width.saturating_sub(GUTTER as u16)) {
            lines.push(Line::from(Span::styled(
                format!("{:2}{wrapped}", ""),
                style,
            )));
        }
        lines.push(Line::default());
    }

    lines.push(Line::default());

    let mut opened = 0;
    let mut closed = 0;

    for (index, source) in sources.iter().enumerate() {
        if index == cursor.selected {
            opened = lines.len();
        }

        lines.push(row(
            &source.label(),
            &t(&format!("reading.kind.{}", source.kind().as_str())),
            index == cursor.selected,
            area.width,
        ));
        let body = area.width.saturating_sub(GUTTER as u16 * 2);

        for (copy, style) in [
            (source.description(), theme::panel()),
            (source.caveat(), theme::dim()),
        ] {
            for wrapped in widgets::wrap(&copy, body) {
                lines.push(Line::from(Span::styled(
                    format!("{:GUTTER$}{wrapped}", ""),
                    style,
                )));
            }
        }

        if index == cursor.selected {
            closed = lines.len();
        }

        lines.push(Line::default());
    }

    let scroll = follow_block(opened, closed, area.height);

    frame.render_widget(Paragraph::new(lines).scroll((scroll, 0)), area);
}

fn draw_listing(
    frame: &mut Frame,
    title: &str,
    listings: &[Listing],
    cursor: &Cursor,
    query: Option<&str>,
    status: Option<&str>,
) {
    let content = panel(frame, title, &t("reading.listing_hint"));
    let area = widgets::measure(content);

    let [search, list] = Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(area);

    if let Some(query) = query {
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("  {} ", t("reading.search")), theme::dim()),
                Span::styled(query.to_string(), theme::selected()),
                Span::styled("▏", theme::cursor()),
            ])),
            search,
        );
    }

    if let Some(status) = status {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("  {status}"),
                theme::dim(),
            )))
            .wrap(Wrap { trim: false }),
            list,
        );
        return;
    }

    let height = list.height as usize;
    let (first, last) = visible(cursor, height, listings.len());

    let lines: Vec<Line> = listings[first..last]
        .iter()
        .enumerate()
        .map(|(offset, listing)| {
            let index = first + offset;
            row(
                &listing.title,
                &measure(listing),
                index == cursor.selected,
                list.width,
            )
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), list);
}

#[derive(Clone, Copy, PartialEq)]
enum RowKind {
    Blank,
    Heading,
    Text,
    Image,
}

struct Row {
    unit: usize,
    kind: RowKind,
    start: usize,
    text: String,
}

#[derive(Clone, Copy)]
struct Caret {
    unit: usize,
    character: usize,
}

struct Selection {
    unit: usize,
    anchor: usize,
    head: usize,
    active: bool,
}

impl Selection {
    fn range(&self) -> (usize, usize) {
        (self.anchor.min(self.head), self.anchor.max(self.head) + 1)
    }

    fn style(&self) -> ratatui::style::Style {
        if self.active {
            theme::selection()
        } else {
            theme::caret()
        }
    }
}

fn painted(caret: &Caret, anchor: Option<usize>) -> Selection {
    Selection {
        unit: caret.unit,
        anchor: anchor.unwrap_or(caret.character),
        head: caret.character,
        active: anchor.is_some(),
    }
}

fn unit_text(units: &[StoredUnit], index: usize) -> Option<&str> {
    match &units.get(index)?.unit {
        Unit::Heading { text, .. } | Unit::Text(text) => Some(text),
        Unit::Image(_) => None,
    }
}

fn blank(unit: usize) -> Row {
    Row {
        unit,
        kind: RowKind::Blank,
        start: 0,
        text: String::new(),
    }
}

fn reader_rows(units: &[StoredUnit], width: u16) -> Vec<Row> {
    let mut rows = Vec::new();
    let body = width.saturating_sub(2);

    for (index, stored) in units.iter().enumerate() {
        match &stored.unit {
            Unit::Heading { text, .. } => {
                rows.push(blank(index));
                for (start, line) in widgets::wrap_indexed(text, body) {
                    rows.push(Row {
                        unit: index,
                        kind: RowKind::Heading,
                        start,
                        text: line,
                    });
                }
                rows.push(blank(index));
            }
            Unit::Text(text) => {
                for (start, line) in widgets::wrap_indexed(text, body) {
                    rows.push(Row {
                        unit: index,
                        kind: RowKind::Text,
                        start,
                        text: line,
                    });
                }
                rows.push(blank(index));
            }
            Unit::Image(path) => {
                rows.push(Row {
                    unit: index,
                    kind: RowKind::Image,
                    start: 0,
                    text: format!("[{}]", path.display()),
                });
                rows.push(blank(index));
            }
        }
    }

    rows
}

fn paint(
    styles: &mut [ratatui::style::Style],
    row: &Row,
    from: usize,
    to: usize,
    style: ratatui::style::Style,
) {
    let last = row.start + styles.len();
    let start = from.clamp(row.start, last) - row.start;
    let end = to.clamp(row.start, last) - row.start;

    for slot in &mut styles[start..end] {
        *slot = style;
    }
}

fn row_line(
    row: &Row,
    marked: bool,
    ranges: &[(usize, usize, bool)],
    selection: Option<&Selection>,
) -> Line<'static> {
    let gutter = if marked { "\u{2502} " } else { "  " };
    let base = match row.kind {
        RowKind::Heading => theme::title(),
        RowKind::Image => theme::dim(),
        _ => theme::panel(),
    };

    let characters: Vec<char> = row.text.chars().collect();
    let mut styles = vec![base; characters.len()];

    if row.kind != RowKind::Blank {
        for (from, to, has_note) in ranges {
            paint(
                &mut styles,
                row,
                *from,
                *to,
                if *has_note {
                    theme::annotated()
                } else {
                    theme::highlighted()
                },
            );
        }

        if let Some(selection) = selection.filter(|selection| selection.unit == row.unit) {
            let (from, to) = selection.range();
            paint(&mut styles, row, from, to, selection.style());
        }
    }

    let mut spans = vec![Span::styled(gutter.to_string(), theme::border_active())];
    let mut run = String::new();
    let mut active = base;

    for (character, style) in characters.iter().zip(styles) {
        if style != active && !run.is_empty() {
            spans.push(Span::styled(std::mem::take(&mut run), active));
        }
        active = style;
        run.push(*character);
    }

    if !run.is_empty() {
        spans.push(Span::styled(run, active));
    }

    Line::from(spans)
}

fn ranges_in(notes: &[NoteRow], unit_id: i64) -> Vec<(usize, usize, bool)> {
    notes
        .iter()
        .filter(|note| note.unit_id == unit_id)
        .filter_map(|note| {
            Some((
                note.char_start? as usize,
                note.char_end? as usize,
                note.note.is_some(),
            ))
        })
        .collect()
}

fn post_it(note: &NoteRow, width: u16) -> Vec<Line<'static>> {
    let label = note
        .label
        .clone()
        .unwrap_or_else(|| t("reading.note.untagged"));
    let body = match note.kind() {
        NoteKind::Note => note.note.clone().unwrap_or_default(),
        NoteKind::Highlight => note.selected_text.clone().unwrap_or_default(),
        NoteKind::Bookmark => t("reading.note.bookmark"),
    };

    let mut lines = vec![Line::from(Span::styled(
        clip(&label, width as usize),
        theme::annotated(),
    ))];

    for wrapped in widgets::wrap(&body, width).into_iter().take(POST_IT_LINES) {
        lines.push(Line::from(Span::styled(wrapped, theme::dim())));
    }

    lines.push(Line::default());

    lines
}

pub fn preview(
    frame: &mut Frame,
    conn: &Connection,
    document_id: i64,
    scroll: usize,
    caret: (usize, usize),
    anchor: Option<usize>,
) {
    let units = library::units(conn, document_id).unwrap_or_default();
    let notes = notes::for_document(conn, document_id).unwrap_or_default();
    let caret = Caret {
        unit: caret.0,
        character: caret.1,
    };
    let selection = painted(&caret, anchor);

    draw_reader(
        frame,
        &t("reading.title"),
        &units,
        &notes,
        Some(&selection),
        scroll,
        true,
    );
}

pub fn preview_notes(frame: &mut Frame, rows: &[NoteRow], selected: usize) {
    let mut cursor = Cursor::new();
    cursor.selected = selected;

    draw_notes(frame, &t("reading.title"), rows, &cursor);
}

pub fn preview_note(frame: &mut Frame, note: &NoteRow, scroll: usize) {
    draw_note(frame, note, scroll);
}

pub fn announce(title: &str, lines: Vec<String>) -> io::Result<()> {
    loop {
        screen::draw(|frame| {
            let content = panel(frame, title, &t("common.back_to_menu"));
            let area = widgets::measure(content);

            let mut shown = Vec::new();
            for line in &lines {
                for wrapped in widgets::wrap(line, area.width.saturating_sub(4)) {
                    shown.push(Line::from(Span::styled(
                        format!("  {wrapped}"),
                        theme::panel(),
                    )));
                }
                shown.push(Line::default());
            }

            frame.render_widget(Paragraph::new(shown), area);
        })?;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Enter) | Some(KeyCode::Esc) | Some(KeyCode::Char('q')) => {
                return Ok(());
            }
            _ => {}
        }
    }
}

pub fn announce_busy(title: &str, message: &str) -> io::Result<()> {
    screen::draw(|frame| {
        let content = panel(frame, title, "");
        let area = widgets::measure(content);

        frame.render_widget(
            Paragraph::new(vec![
                Line::default(),
                Line::from(Span::styled(format!("  {message}"), theme::border_active())),
            ]),
            area,
        );
    })
}

pub fn ask_line(title: &str, hint: &str, seed: &str) -> io::Result<Option<String>> {
    let mut value = seed.to_string();

    loop {
        screen::draw(|frame| {
            let content = panel(frame, title, hint);
            let area = widgets::measure(content);

            frame.render_widget(
                Paragraph::new(vec![
                    Line::default(),
                    Line::from(vec![
                        Span::styled("  ", theme::dim()),
                        Span::styled(value.clone(), theme::selected()),
                        Span::styled("▏", theme::cursor()),
                    ]),
                ]),
                area,
            );
        })?;

        match screen::key(TICK)? {
            Some(KeyCode::Enter) => return Ok(Some(value)),
            Some(KeyCode::Esc) => return Ok(None),
            Some(KeyCode::Backspace) => {
                value.pop();
            }
            Some(KeyCode::Char(glyph)) => value.push(glyph),
            _ => {}
        }
    }
}

pub fn approve(title: &str, lines: Vec<String>, hint: &str) -> io::Result<bool> {
    loop {
        screen::draw(|frame| {
            let content = panel(frame, title, hint);
            let area = widgets::measure(content);

            let mut shown = Vec::new();
            for line in &lines {
                for wrapped in widgets::wrap(line, area.width.saturating_sub(4)) {
                    shown.push(Line::from(Span::styled(
                        format!("  {wrapped}"),
                        theme::panel(),
                    )));
                }
            }

            frame.render_widget(Paragraph::new(shown), area);
        })?;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Enter) | Some(KeyCode::Char('y')) => return Ok(true),
            Some(KeyCode::Esc) | Some(KeyCode::Char('n')) | Some(KeyCode::Char('q')) => {
                return Ok(false);
            }
            _ => {}
        }
    }
}

fn notice(frame: &mut Frame, message: &str) {
    let area = widgets::panel_area(frame.area());
    let width = area.width.saturating_sub(4);
    let banner = ratatui::layout::Rect {
        x: area.x + 2,
        y: area.y + area.height.saturating_sub(2),
        width,
        height: 1,
    };

    frame.render_widget(ratatui::widgets::Clear, banner);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("! ", theme::wrong()),
            Span::styled(
                clip(message, width.saturating_sub(2) as usize),
                theme::panel(),
            ),
        ])),
        banner,
    );
}

fn unit_length(units: &[StoredUnit], unit: usize) -> usize {
    unit_text(units, unit)
        .map(|text| text.chars().count())
        .unwrap_or(0)
}

fn first_caret(units: &[StoredUnit]) -> Caret {
    let unit = units
        .iter()
        .position(|stored| !matches!(stored.unit, Unit::Image(_)))
        .unwrap_or(0);

    Caret { unit, character: 0 }
}

fn caret_row(units: &[StoredUnit], width: u16, caret: &Caret) -> Option<usize> {
    row_of_char(units, width, caret.unit, caret.character)
}

fn step_unit(units: &[StoredUnit], from: usize, forward: bool) -> Option<usize> {
    let mut index = from;

    loop {
        index = if forward {
            index.checked_add(1)?
        } else {
            index.checked_sub(1)?
        };

        let stored = units.get(index)?;

        if !matches!(stored.unit, Unit::Image(_)) {
            return Some(index);
        }
    }
}

fn move_horizontal(units: &[StoredUnit], caret: &Caret, forward: bool, confined: bool) -> Caret {
    let length = unit_length(units, caret.unit);

    if forward && caret.character + 1 < length {
        return Caret {
            unit: caret.unit,
            character: caret.character + 1,
        };
    }

    if !forward && caret.character > 0 {
        return Caret {
            unit: caret.unit,
            character: caret.character - 1,
        };
    }

    if confined {
        return *caret;
    }

    match step_unit(units, caret.unit, forward) {
        Some(unit) => Caret {
            unit,
            character: if forward {
                0
            } else {
                unit_length(units, unit).saturating_sub(1)
            },
        },
        None => *caret,
    }
}

fn move_vertical(
    units: &[StoredUnit],
    width: u16,
    caret: &Caret,
    delta: isize,
    confined: bool,
) -> Caret {
    let rows = reader_rows(units, width);
    let Some(current) = caret_row(units, width, caret) else {
        return *caret;
    };

    let column = caret.character.saturating_sub(rows[current].start);
    let mut index = current as isize;

    loop {
        index += delta.signum();

        if index < 0 || index as usize >= rows.len() {
            return *caret;
        }

        let row = &rows[index as usize];

        if !matches!(row.kind, RowKind::Text | RowKind::Heading) {
            continue;
        }

        if confined && row.unit != caret.unit {
            return *caret;
        }

        let length = row.text.chars().count();

        return Caret {
            unit: row.unit,
            character: row.start + column.min(length.saturating_sub(1)),
        };
    }
}

fn move_rows(
    units: &[StoredUnit],
    width: u16,
    caret: &Caret,
    delta: isize,
    confined: bool,
) -> Caret {
    let mut moved = *caret;

    for _ in 0..delta.abs() {
        let next = move_vertical(units, width, &moved, delta, confined);

        if next.unit == moved.unit && next.character == moved.character {
            break;
        }

        moved = next;
    }

    moved
}

fn row_edge(units: &[StoredUnit], width: u16, caret: &Caret, end: bool) -> Caret {
    let rows = reader_rows(units, width);
    let Some(current) = caret_row(units, width, caret) else {
        return *caret;
    };
    let row = &rows[current];
    let length = row.text.chars().count();

    Caret {
        unit: caret.unit,
        character: if end {
            row.start + length.saturating_sub(1)
        } else {
            row.start
        },
    }
}

fn follow(units: &[StoredUnit], width: u16, height: u16, caret: &Caret, scroll: usize) -> usize {
    let Some(row) = caret_row(units, width, caret) else {
        return scroll;
    };
    let height = height.max(1) as usize;

    if row < scroll {
        row
    } else if row >= scroll + height {
        row + 1 - height
    } else {
        scroll
    }
}

fn next_word(text: &str, from: usize) -> usize {
    let last = text.chars().count().saturating_sub(1);

    segment::tokens(text)
        .iter()
        .map(|token| token.char_start)
        .find(|start| *start > from)
        .unwrap_or(last)
        .min(last)
}

fn previous_word(text: &str, from: usize) -> usize {
    segment::tokens(text)
        .iter()
        .map(|token| token.char_start)
        .rfind(|start| *start < from)
        .unwrap_or(0)
}

fn row_of_char(units: &[StoredUnit], width: u16, unit: usize, character: usize) -> Option<usize> {
    let rows = reader_rows(units, width);

    rows.iter()
        .rposition(|row| row.unit == unit && row.kind != RowKind::Blank && row.start <= character)
}

fn anchor_row(page: &[Row], units: &[StoredUnit], note: &NoteRow) -> Option<usize> {
    let unit = units.iter().position(|stored| stored.id == note.unit_id)?;

    page.iter().position(|row| {
        row.unit == unit
            && matches!(row.kind, RowKind::Text | RowKind::Heading | RowKind::Image)
            && note.char_start.is_none_or(|start| {
                let start = start as usize;
                row.start <= start && start < row.start + row.text.chars().count().max(1)
            })
    })
}

fn draw_reader(
    frame: &mut Frame,
    title: &str,
    units: &[StoredUnit],
    notes: &[NoteRow],
    selection: Option<&Selection>,
    scroll: usize,
    saved: bool,
) -> (u16, u16) {
    let full = widgets::panel_area(frame.area());
    let probe = widgets::frame(title).inner(full);
    let wanted = reader_rows(units, widgets::reading_measure(probe).width).len() as u16
        + CHROME
        + (2 * widgets::PAD_Y);
    let area = widgets::fitted_panel(frame.area(), wanted);
    let block = widgets::frame(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let hint = if selection.is_some_and(|selection| selection.active) {
        t("reading.select_hint")
    } else if saved {
        t("reading.reader_hint")
    } else {
        t("reading.online_hint")
    };
    let opening = widgets::wrap(&hint, inner.width.saturating_sub(LEAD as u16))
        .first()
        .cloned()
        .unwrap_or_default();
    let carried: String = hint.chars().skip(opening.chars().count()).collect();
    let hint_lines = widgets::wrap(carried.trim_start(), inner.width.saturating_sub(4));
    let [content, footer] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length((1 + hint_lines.len()).min(MAX_HINT_LINES) as u16),
    ])
    .areas(inner);
    let room = settings::post_its()
        && !notes.is_empty()
        && content.width >= MIN_READING + POST_IT_GAP + POST_IT_WIDTH;

    let (body, margin) = if room {
        let [text, _gap, margin] = Layout::horizontal([
            Constraint::Min(0),
            Constraint::Length(POST_IT_GAP),
            Constraint::Length(POST_IT_WIDTH),
        ])
        .areas(content);
        (widgets::reading_measure(text), Some(margin))
    } else {
        (widgets::reading_measure(content), None)
    };

    let rows = reader_rows(units, body.width);

    let height = body.height as usize;
    let first = scroll.min(rows.len().saturating_sub(1));
    let last = (first + height).min(rows.len());

    let page: Vec<Line> = rows[first..last]
        .iter()
        .map(|row| {
            let unit_id = units.get(row.unit).map(|stored| stored.id);
            let marked = unit_id.is_some_and(|id| notes.iter().any(|note| note.unit_id == id));
            let ranges = unit_id.map(|id| ranges_in(notes, id)).unwrap_or_default();

            row_line(row, marked, &ranges, selection)
        })
        .collect();

    frame.render_widget(Paragraph::new(page), body);

    if let Some(margin) = margin {
        let mut column: Vec<Line> = vec![Line::default(); height];

        for note in notes {
            let Some(offset) = anchor_row(&rows[first..last], units, note) else {
                continue;
            };
            let sticky = post_it(note, margin.width.saturating_sub(1));
            let mut at = offset;

            while at < column.len() && !column[at].spans.is_empty() {
                at += 1;
            }

            for (line, content) in sticky.into_iter().enumerate() {
                if at + line < column.len() {
                    column[at + line] = content;
                }
            }
        }

        frame.render_widget(Paragraph::new(column), margin);
    }

    let position = rows
        .get(first)
        .and_then(|row| units.get(row.unit))
        .map(|stored| stored.position + 1)
        .unwrap_or_default();
    let progress = tf(
        "reading.position",
        &[
            ("position", &position.to_string()),
            ("total", &units.len().to_string()),
            ("percent", &(first * 100 / rows.len().max(1)).to_string()),
        ],
    );
    let mut lines = vec![Line::from(vec![
        Span::styled(format!("{progress}   "), theme::border_active()),
        Span::styled(opening, theme::dim()),
    ])];

    for rest in hint_lines.iter().take(MAX_HINT_LINES - 1) {
        lines.push(Line::from(Span::styled(format!("  {rest}"), theme::dim())));
    }

    frame.render_widget(Paragraph::new(lines), footer);

    (body.width, body.height)
}

fn note_label(note: &NoteRow) -> String {
    note.label.clone().unwrap_or_else(|| match note.kind() {
        NoteKind::Bookmark => t("reading.note.bookmark"),
        NoteKind::Highlight => t("reading.note.highlight"),
        NoteKind::Note => t("reading.note.untagged"),
    })
}

fn note_preview(note: &NoteRow) -> String {
    let body = match note.kind() {
        NoteKind::Note => note.note.clone().unwrap_or_default(),
        NoteKind::Highlight => note.selected_text.clone().unwrap_or_default(),
        NoteKind::Bookmark => String::new(),
    };
    let flattened: String = body.split_whitespace().collect::<Vec<_>>().join(" ");

    clip(&flattened, PREVIEW_WIDTH)
}

fn draw_note(frame: &mut Frame, note: &NoteRow, scroll: usize) {
    let content = panel(frame, &note_label(note), &t("reading.note_hint"));
    let area = widgets::measure(content);
    let mut lines = Vec::new();

    if let Some(quoted) = note.selected_text.as_deref() {
        for wrapped in widgets::wrap(quoted, area.width.saturating_sub(4)) {
            lines.push(Line::from(vec![
                Span::styled("\u{2502} ", theme::border_active()),
                Span::styled(wrapped, theme::annotated()),
            ]));
        }
        lines.push(Line::default());
    }

    if let Some(body) = note.note.as_deref() {
        for paragraph in body.lines() {
            for wrapped in widgets::wrap(paragraph, area.width) {
                lines.push(Line::from(Span::styled(wrapped, theme::panel())));
            }
        }
    }

    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        tf(
            "reading.note_at",
            &[("position", &(note.position + 1).to_string())],
        ),
        theme::dim(),
    )));

    let visible: Vec<Line> = lines
        .into_iter()
        .skip(scroll)
        .take(area.height as usize)
        .collect();

    frame.render_widget(Paragraph::new(visible), area);
}

fn read_note(note: &NoteRow) -> io::Result<bool> {
    let mut scroll = 0;

    loop {
        screen::draw(|frame| draw_note(frame, note, scroll))?;

        match screen::key(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(false),
            Some(KeyCode::Char('g')) | Some(KeyCode::Enter) => return Ok(true),
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => scroll += 1,
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => scroll = scroll.saturating_sub(1),
            _ => {}
        }
    }
}

fn draw_notes(frame: &mut Frame, title: &str, rows: &[NoteRow], cursor: &Cursor) {
    let content = panel(frame, title, &t("reading.notes_hint"));
    let area = widgets::measure(content);

    if rows.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                t("reading.no_notes"),
                theme::dim(),
            ))),
            area,
        );
        return;
    }

    let height = area.height as usize;
    let (first, last) = visible(cursor, height, rows.len());

    let lines: Vec<Line> = rows[first..last]
        .iter()
        .enumerate()
        .map(|(offset, note)| {
            let index = first + offset;
            let where_at = tf(
                "reading.note_at",
                &[("position", &(note.position + 1).to_string())],
            );
            let selected = index == cursor.selected;
            let marker = if selected { "\u{25b8}" } else { " " };
            let style = if selected {
                theme::selected()
            } else {
                theme::panel()
            };

            Line::from(vec![
                Span::styled(format!("  {marker}  "), theme::cursor()),
                Span::styled(note_label(note), style),
                Span::styled(format!("   {}", note_preview(note)), theme::dim()),
                Span::styled(format!("   {where_at}"), theme::border()),
            ])
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), area);
}

fn prompt(conn: &Connection, title: &str, hint: &str) -> io::Result<Option<String>> {
    let mut value = String::new();
    let mut kana = settings::kana_input();

    loop {
        let preview = if kana { to_kana(&value) } else { String::new() };
        let footer = format!("{hint}   {}", t("reading.kana_toggle"));

        screen::draw(|frame| {
            let content = panel(frame, title, &footer);
            let area = widgets::measure(content);

            frame.render_widget(
                Paragraph::new(vec![
                    Line::default(),
                    Line::from(vec![
                        Span::styled("  ", theme::dim()),
                        Span::styled(value.clone(), theme::selected()),
                        Span::styled("▏", theme::cursor()),
                    ]),
                    Line::from(Span::styled(format!("  {preview}"), theme::border_active())),
                ]),
                area,
            );
        })?;

        match screen::key(TICK)? {
            Some(KeyCode::Enter) => return Ok(Some(value)),
            Some(KeyCode::Esc) => return Ok(None),
            Some(KeyCode::Tab) => {
                kana = !kana;
                settings::set_kana_input(conn, kana).ok();
            }
            Some(KeyCode::Backspace) => {
                value.pop();
            }
            Some(KeyCode::Char(character)) => value.push(character),
            _ => {}
        }
    }
}

enum Origin {
    Stored(i64),
    Online {
        source_index: usize,
        reference: String,
        fetched: Box<Fetched>,
    },
}

fn online_units(fetched: &Fetched) -> Vec<StoredUnit> {
    fetched
        .units
        .iter()
        .enumerate()
        .map(|(position, unit)| StoredUnit {
            id: 0,
            position: position as i64,
            unit: match unit {
                Unit::Heading { level, text } => Unit::Heading {
                    level: *level,
                    text: text.clone(),
                },
                Unit::Text(text) => Unit::Text(text.clone()),
                Unit::Image(path) => Unit::Image(path.clone()),
            },
        })
        .collect()
}

fn confirm(title: &str, question: &str) -> io::Result<bool> {
    loop {
        screen::draw(|frame| {
            let content = panel(frame, title, &t("reading.confirm_hint"));
            let area = widgets::measure(content);
            let lines: Vec<Line> = widgets::wrap(question, area.width.saturating_sub(4))
                .into_iter()
                .map(|wrapped| Line::from(Span::styled(format!("  {wrapped}"), theme::panel())))
                .collect();

            frame.render_widget(Paragraph::new(lines), area);
        })?;

        match screen::key(TICK)? {
            Some(KeyCode::Char('y')) | Some(KeyCode::Enter) => return Ok(true),
            Some(KeyCode::Char('n')) | Some(KeyCode::Esc) | Some(KeyCode::Char('q')) => {
                return Ok(false);
            }
            _ => {}
        }
    }
}

fn read(conn: &Connection, sources: &[Box<dyn Source>], origin: Origin) -> io::Result<()> {
    let (mut document_id, title, mut units) = match &origin {
        Origin::Stored(id) => {
            let Ok(document) = library::document(conn, *id) else {
                return Ok(());
            };
            let Ok(units) = library::units(conn, *id) else {
                return Ok(());
            };
            library::open(conn, *id).ok();
            (Some(*id), document.title, units)
        }
        Origin::Online { fetched, .. } => (None, fetched.title.clone(), online_units(fetched)),
    };

    let save = |conn: &Connection| -> Result<i64, String> {
        let Origin::Online {
            source_index,
            reference,
            fetched,
        } = &origin
        else {
            return Err(t("reading.save_failed"));
        };
        let Some(source) = sources.get(*source_index) else {
            return Err(t("reading.save_failed"));
        };

        library::store(conn, source.as_ref(), reference, fetched)
            .map_err(|error| tf("reading.save_error", &[("error", &error.to_string())]))
    };

    let mut scroll = match document_id {
        Some(id) => library::document(conn, id)
            .ok()
            .and_then(|document| document.last_position)
            .map(|position| position.max(0) as usize)
            .unwrap_or(0),
        None => 0,
    };
    let mut marked: Vec<NoteRow> = document_id
        .and_then(|id| notes::for_document(conn, id).ok())
        .unwrap_or_default();
    let mut width = 60;
    let mut height = 20;
    let mut caret = first_caret(&units);
    let mut anchor: Option<usize> = None;
    let mut status: Option<String> = None;

    if let Some(row) = caret_row(&units, width, &caret) {
        scroll = scroll.max(row);
    }

    loop {
        let selection = painted(&caret, anchor);

        screen::draw(|frame| {
            let measured = draw_reader(
                frame,
                &title,
                &units,
                &marked,
                Some(&selection),
                scroll,
                document_id.is_some(),
            );
            width = measured.0;
            height = measured.1;

            if let Some(message) = status.as_deref() {
                notice(frame, message);
            }
        })?;

        let annotate = |conn: &Connection,
                        document_id: &mut Option<i64>,
                        units: &mut Vec<StoredUnit>,
                        marked: &mut Vec<NoteRow>,
                        note: Option<(String, Option<String>)>,
                        target: Option<(usize, usize, usize, String)>,
                        unit: usize|
         -> io::Result<Option<String>> {
            if document_id.is_none() {
                if !confirm(&title, &t("reading.save_for_notes"))? {
                    return Ok(None);
                }

                let stored = match save(conn) {
                    Ok(id) => id,
                    Err(error) => return Ok(Some(error)),
                };

                *document_id = Some(stored);
                *units = library::units(conn, stored).unwrap_or_default();
            }

            let (Some(id), Some(unit_id)) = (*document_id, units.get(unit).map(|stored| stored.id))
            else {
                return Ok(None);
            };

            let (text, label) = match note {
                Some((text, label)) => (Some(text), label),
                None => (None, None),
            };
            let (range, selected) = match &target {
                Some((_, from, to, selected)) => {
                    (Some((*from as i64, *to as i64)), Some(selected.clone()))
                }
                None => (None, None),
            };

            notes::add(
                conn,
                id,
                unit_id,
                range,
                selected.as_deref(),
                label.as_deref(),
                text.as_deref(),
            )
            .ok();
            *marked = notes::for_document(conn, id).unwrap_or_default();

            Ok(None)
        };

        let pressed = screen::key(TICK)?;

        if pressed.is_some() {
            status = None;
        }

        let confined = anchor.is_some();
        let text = unit_text(&units, caret.unit)
            .unwrap_or_default()
            .to_string();
        let length = text.chars().count();
        let (from, to) = selection.range();
        let selected: String = text.chars().skip(from).take(to - from).collect();

        let moved = match pressed {
            Some(KeyCode::Char('l')) => Some(move_horizontal(&units, &caret, true, confined)),
            Some(KeyCode::Char('h')) => Some(move_horizontal(&units, &caret, false, confined)),
            Some(KeyCode::Char('j')) | Some(KeyCode::Down) => {
                Some(move_vertical(&units, width, &caret, 1, confined))
            }
            Some(KeyCode::Char('k')) | Some(KeyCode::Up) => {
                Some(move_vertical(&units, width, &caret, -1, confined))
            }
            Some(KeyCode::Char('w')) => Some(Caret {
                unit: caret.unit,
                character: next_word(&text, caret.character),
            }),
            Some(KeyCode::Char('b')) => Some(Caret {
                unit: caret.unit,
                character: previous_word(&text, caret.character),
            }),
            Some(KeyCode::Char('0')) => Some(row_edge(&units, width, &caret, false)),
            Some(KeyCode::Char('$')) => Some(row_edge(&units, width, &caret, true)),
            Some(KeyCode::PageDown) | Some(KeyCode::Char(' ')) => Some(move_rows(
                &units,
                width,
                &caret,
                height as isize - 1,
                confined,
            )),
            Some(KeyCode::PageUp) => Some(move_rows(
                &units,
                width,
                &caret,
                1 - height as isize,
                confined,
            )),
            Some(KeyCode::Right) if !confined => {
                step_unit(&units, caret.unit, true).map(|unit| Caret { unit, character: 0 })
            }
            Some(KeyCode::Left) if !confined => {
                step_unit(&units, caret.unit, false).map(|unit| Caret { unit, character: 0 })
            }
            Some(KeyCode::Home) if !confined => Some(first_caret(&units)),
            Some(KeyCode::End) if !confined => Some(Caret {
                unit: units.len().saturating_sub(1),
                character: 0,
            }),
            _ => None,
        };

        match pressed {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) if anchor.is_some() => anchor = None,
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => {
                if document_id.is_none()
                    && confirm(&title, &t("reading.save_for_later"))?
                    && let Err(error) = save(conn)
                {
                    status = Some(error);
                    continue;
                }
                break;
            }
            Some(KeyCode::Char('v')) => {
                anchor = match anchor {
                    Some(_) => None,
                    None => Some(caret.character),
                };
            }
            Some(KeyCode::Char('a')) => {
                anchor = Some(0);
                caret.character = length.saturating_sub(1);
            }
            Some(KeyCode::Enter) => dictionary::screen::run(conn, &selected)?,
            Some(KeyCode::Char('p')) => {
                settings::set_post_its(conn, !settings::post_its()).ok();
            }
            Some(KeyCode::Char('m')) if anchor.is_some() => {
                status = annotate(
                    conn,
                    &mut document_id,
                    &mut units,
                    &mut marked,
                    None,
                    Some((caret.unit, from, to, selected.clone())),
                    caret.unit,
                )?;
                anchor = None;
            }
            Some(KeyCode::Char('m')) => {
                if let Some(id) = document_id
                    && let Some(position) = notes_screen(conn, id, &title)?
                    && let Some(unit) = units.iter().position(|stored| stored.position == position)
                {
                    caret = Caret { unit, character: 0 };
                }
            }
            Some(KeyCode::Char('b')) if anchor.is_none() => {
                status = annotate(
                    conn,
                    &mut document_id,
                    &mut units,
                    &mut marked,
                    None,
                    None,
                    caret.unit,
                )?;
            }
            Some(KeyCode::Char('n')) => {
                if let Some(note) =
                    prompt(conn, &t("reading.note_prompt"), &t("reading.input_hint"))?
                    && !note.trim().is_empty()
                {
                    let label = prompt(conn, &t("reading.label_prompt"), &t("reading.input_hint"))?
                        .filter(|label| !label.trim().is_empty());
                    let target = anchor.map(|_| (caret.unit, from, to, selected.clone()));

                    status = annotate(
                        conn,
                        &mut document_id,
                        &mut units,
                        &mut marked,
                        Some((note.trim().to_string(), label)),
                        target,
                        caret.unit,
                    )?;
                    anchor = None;
                }
            }
            _ => {}
        }

        if let Some(next) = moved {
            caret = next;
        }

        scroll = follow(&units, width, height, &caret, scroll);

        if let (Some(id), Some(unit)) = (document_id, units.get(caret.unit)) {
            library::set_position(conn, id, unit.position).ok();
        }
    }

    Ok(())
}

fn notes_screen(conn: &Connection, document_id: i64, title: &str) -> io::Result<Option<i64>> {
    let rows = notes::for_document(conn, document_id).unwrap_or_default();
    let mut cursor = Cursor::new();

    loop {
        screen::draw(|frame| draw_notes(frame, title, &rows, &cursor))?;

        match screen::key(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(None),
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => cursor.step(1, rows.len()),
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => cursor.step(-1, rows.len()),
            Some(KeyCode::Enter) => {
                if let Some(note) = rows.get(cursor.selected)
                    && read_note(note)?
                {
                    return Ok(Some(note.position));
                }
            }
            Some(KeyCode::Char('g')) => {
                return Ok(rows.get(cursor.selected).map(|note| note.position));
            }
            Some(KeyCode::Char('d')) => {
                if let Some(note) = rows.get(cursor.selected) {
                    notes::remove(conn, note.id).ok();
                    return Ok(None);
                }
            }
            _ => {}
        }
    }
}

fn browse(conn: &Connection, sources: &[Box<dyn Source>], index: usize) -> io::Result<()> {
    let Some(source) = sources.get(index) else {
        return Ok(());
    };

    let title = source.label();
    let mut cursor = Cursor::new();
    let mut listings: Vec<Listing> = Vec::new();
    let mut status = Some(t("reading.searching"));
    let mut query: Option<String> = None;

    screen::draw(|frame| draw_listing(frame, &title, &listings, &cursor, None, status.as_deref()))?;

    match source.suggest(SUGGEST) {
        Ok(found) => {
            listings = found;
            status = None;
        }
        Err(error) => {
            status = Some(tf(
                "reading.offline",
                &[("source", &title), ("error", &error.to_string())],
            ))
        }
    }

    loop {
        screen::draw(|frame| {
            draw_listing(
                frame,
                &title,
                &listings,
                &cursor,
                query.as_deref(),
                status.as_deref(),
            )
        })?;

        match screen::key(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(()),
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => cursor.step(1, listings.len()),
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => cursor.step(-1, listings.len()),
            Some(KeyCode::Char('/')) => {
                if let Some(term) = prompt(conn, &t("reading.search"), &t("reading.input_hint"))?
                    && !term.trim().is_empty()
                {
                    query = Some(term.clone());
                    status = Some(t("reading.searching"));
                    cursor = Cursor::new();

                    screen::draw(|frame| {
                        draw_listing(
                            frame,
                            &title,
                            &listings,
                            &cursor,
                            query.as_deref(),
                            status.as_deref(),
                        )
                    })?;

                    match source.search(term.trim(), RESULTS) {
                        Ok(found) => {
                            listings = found;
                            status = if listings.is_empty() {
                                Some(t("reading.no_results"))
                            } else {
                                None
                            };
                        }
                        Err(error) => {
                            status = Some(tf(
                                "reading.offline",
                                &[("source", &title), ("error", &error.to_string())],
                            ))
                        }
                    }
                }
            }
            Some(KeyCode::Enter) => {
                let Some(listing) = listings.get(cursor.selected) else {
                    continue;
                };
                let reference = listing.reference.clone();
                let chosen_title = listing.title.clone();

                if source.serial() {
                    let chosen = Listing {
                        reference: reference.clone(),
                        title: listing.title.clone(),
                        measure: None,
                        snippet: None,
                    };

                    let lang = source.lang();
                    crate::reading::manga::series(conn, source.as_ref(), &chosen, &lang)?;
                    continue;
                }

                status = Some(t("reading.fetching"));
                screen::draw(|frame| {
                    draw_listing(
                        frame,
                        &title,
                        &listings,
                        &cursor,
                        query.as_deref(),
                        status.as_deref(),
                    )
                })?;

                match source.fetch(&reference) {
                    Ok(fetched) => {
                        status = None;

                        if !fetched.units.is_empty()
                            && fetched
                                .units
                                .iter()
                                .all(|unit| matches!(unit, Unit::Image(_)))
                        {
                            crate::reading::manga::view(&chosen_title, &fetched.units)?;
                            continue;
                        }

                        let origin = match library::find(conn, source.id(), &reference) {
                            Ok(Some(document_id)) => Origin::Stored(document_id),
                            _ => Origin::Online {
                                source_index: index,
                                reference: reference.clone(),
                                fetched: Box::new(fetched),
                            },
                        };

                        read(conn, sources, origin)?;
                    }
                    Err(error) => {
                        status = Some(tf(
                            "reading.offline",
                            &[("source", &title), ("error", &error.to_string())],
                        ))
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn run(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let client = crate::import::download::client()?;
    let mut sources = source::sources(client.clone());

    let mut page = Page::Library;
    let mut cursor = Cursor::new();
    let mut filter = 0;
    let mut search: Option<String> = None;

    loop {
        match page {
            Page::Library => {
                let needle = search.clone();
                let documents: Vec<DocumentRow> = library::recent(conn, RECENT)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|document| match KINDS[filter] {
                        Some(kind) => document.kind == kind,
                        None => true,
                    })
                    .filter(|document| match &needle {
                        Some(needle) => matches(document, needle),
                        None => true,
                    })
                    .collect();
                screen::draw(|frame| {
                    draw_library(frame, &documents, &cursor, filter, search.as_deref())
                })?;

                match screen::key(TICK)? {
                    Some(KeyCode::Char('q')) | Some(KeyCode::Esc) if search.is_some() => {
                        search = None;
                        cursor = Cursor::new();
                    }
                    Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(()),
                    Some(KeyCode::Down) | Some(KeyCode::Char('j')) => {
                        cursor.step(1, documents.len())
                    }
                    Some(KeyCode::Up) | Some(KeyCode::Char('k')) => {
                        cursor.step(-1, documents.len())
                    }
                    Some(KeyCode::Char('s')) => {
                        cursor = Cursor::new();
                        page = Page::Sources;
                    }
                    Some(KeyCode::Char('/')) => {
                        search =
                            prompt(conn, &t("reading.filter_prompt"), &t("reading.input_hint"))?
                                .filter(|term| !term.trim().is_empty())
                                .map(|term| term.trim().to_string());
                        cursor = Cursor::new();
                    }
                    Some(KeyCode::Tab) | Some(KeyCode::Right) => {
                        filter = (filter + 1) % KINDS.len();
                        cursor = Cursor::new();
                    }
                    Some(KeyCode::Left) => {
                        filter = (filter + KINDS.len() - 1) % KINDS.len();
                        cursor = Cursor::new();
                    }
                    Some(KeyCode::Char('d')) => {
                        if let Some(document) = documents.get(cursor.selected) {
                            library::remove(conn, document.id).ok();
                        }
                    }
                    Some(KeyCode::Enter) => {
                        if let Some(document) = documents.get(cursor.selected) {
                            page = Page::Reader(document.id);
                        }
                    }
                    _ => {}
                }
            }
            Page::Sources => {
                screen::draw(|frame| draw_sources(frame, &sources, &cursor))?;

                match screen::key(TICK)? {
                    Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => {
                        cursor = Cursor::new();
                        page = Page::Library;
                    }
                    Some(KeyCode::Down) | Some(KeyCode::Char('j')) => cursor.step(1, sources.len()),
                    Some(KeyCode::Up) | Some(KeyCode::Char('k')) => cursor.step(-1, sources.len()),
                    Some(KeyCode::Enter) => page = Page::Listing(cursor.selected),
                    Some(KeyCode::Char('a')) => {
                        if import::add_from_url(&client)?.is_some() {
                            sources = source::sources(client.clone());
                        }
                    }
                    Some(KeyCode::Char('t')) => {
                        if import::add_source(&client)?.is_some() {
                            sources = source::sources(client.clone());
                        }
                    }
                    Some(KeyCode::Char('x')) => {
                        if let Some(source) = sources.get(cursor.selected)
                            && import::forget_source(source.as_ref())?
                        {
                            sources = source::sources(client.clone());
                            cursor = Cursor::new();
                        }
                    }
                    _ => {}
                }
            }
            Page::Listing(index) => {
                if sources.get(index).map(|source| source.id()) == Some(local::ID) {
                    match import::add_document(conn, sources[index].as_ref())? {
                        import::Imported::Opened(document_id) => page = Page::Reader(document_id),
                        _ => page = Page::Sources,
                    }
                } else {
                    browse(conn, &sources, index)?;
                    page = Page::Sources;
                }
            }
            Page::Reader(document_id) => {
                read(conn, &sources, Origin::Stored(document_id))?;
                page = Page::Library;
            }
        }
    }
}
