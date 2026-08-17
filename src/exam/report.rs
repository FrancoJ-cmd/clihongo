use std::io;

use crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::exam::format::{Kind, plain};
use crate::exam::results::{self, Tally};
use crate::exam::screen::{TICK, marked};
use crate::exam::session::{Given, Session};
use crate::i18n::{t, tf, tn};
use crate::ui::{screen, theme, widgets};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const BAR_WIDTH: usize = 16;
const SCORE_WIDTH: usize = 8;
const LABEL_GAP: usize = 2;

fn bar(tally: &Tally) -> String {
    let filled = (BAR_WIDTH as f64 * tally.ratio()).round() as usize;

    format!(
        "{}{}",
        "\u{2588}".repeat(filled.min(BAR_WIDTH)),
        "\u{2591}".repeat(BAR_WIDTH.saturating_sub(filled))
    )
}

fn clipped(label: &str, room: usize) -> String {
    if label.width() <= room {
        return format!("{label:<room$}");
    }

    let mut kept = String::new();
    let mut used = 0;

    for glyph in label.chars() {
        let step = UnicodeWidthChar::width(glyph).unwrap_or(0);
        if used + step > room.saturating_sub(1) {
            break;
        }
        kept.push(glyph);
        used += step;
    }

    kept.push('\u{2026}');
    format!("{}{}", kept, " ".repeat(room.saturating_sub(used + 1)))
}

struct Row {
    label: String,
    indent: usize,
    tally: Option<Tally>,
    note: Option<String>,
}

fn rows(session: &Session) -> Vec<Row> {
    let mut found = vec![Row {
        label: t("exam.results.overall"),
        indent: 2,
        tally: Some(results::overall(session)),
        note: None,
    }];

    for (index, paper) in results::papers(session).iter().enumerate() {
        if paper.total > 0 {
            found.push(Row {
                label: paper.label.clone(),
                indent: 2,
                tally: Some(paper.clone()),
                note: None,
            });

            for part in results::parts(session, index) {
                found.push(Row {
                    label: tf("exam.question.part", &[("number", &part.label)]),
                    indent: 6,
                    tally: Some(part),
                    note: None,
                });
            }
        }

        if paper.written > 0 {
            found.push(Row {
                label: paper.label.clone(),
                indent: 2,
                tally: None,
                note: Some(tn("exam.results.written", paper.written as i64, &[])),
            });
        }
    }

    found
}

fn score_line(row: &Row, room: usize) -> Line<'static> {
    let head = Span::styled(
        format!(
            "{:indent$}{}",
            "",
            clipped(&row.label, room.saturating_sub(row.indent)),
            indent = row.indent
        ),
        if row.tally.is_some() {
            theme::panel()
        } else {
            theme::dim()
        },
    );

    let Some(tally) = &row.tally else {
        return Line::from(vec![
            head,
            Span::styled(
                format!(
                    "{}{}",
                    " ".repeat(LABEL_GAP),
                    row.note.clone().unwrap_or_default()
                ),
                theme::dim(),
            ),
        ]);
    };

    let style = if tally.ratio() >= 0.6 {
        theme::correct()
    } else {
        theme::wrong()
    };

    Line::from(vec![
        head,
        Span::styled(format!("{}{}", " ".repeat(LABEL_GAP), bar(tally)), style),
        Span::styled(
            format!("{}{}/{}", " ".repeat(LABEL_GAP), tally.correct, tally.total),
            theme::panel(),
        ),
    ])
}

fn summary(session: &Session, known: &[String], width: u16) -> Vec<Line<'static>> {
    let scored = rows(session);
    let room = scored
        .iter()
        .map(|row| row.indent + row.label.width())
        .max()
        .unwrap_or(0)
        .saturating_sub(2)
        .min(
            (width as usize)
                .saturating_sub(BAR_WIDTH + SCORE_WIDTH + LABEL_GAP * 2 + 2)
                .max(12),
        );

    let mut lines: Vec<Line> = Vec::new();
    let mut previous = 0;

    for row in &scored {
        if row.indent < previous {
            lines.push(Line::default());
        }
        previous = row.indent;
        lines.push(score_line(row, room));
    }

    lines.push(Line::default());
    lines.extend(marked(&t("exam.results.no_scale"), width, theme::dim()));
    lines.push(Line::default());

    if known.is_empty() {
        lines.extend(marked(&t("exam.results.known_none"), width, theme::dim()));
    } else {
        lines.extend(marked(
            &tn("exam.results.known", known.len() as i64, &[]),
            width,
            theme::mark(),
        ));
        lines.extend(marked(&known.join("\u{3001}"), width, theme::panel()));
    }

    lines
}

fn review_lines(session: &Session, at: usize, width: u16) -> Vec<Line<'static>> {
    let slot = session.slots[at];
    let paper = &session.loaded.exam.paper[slot.paper];
    let part = &paper.part[slot.part];
    let question = session.question_of(at);

    let mut lines = vec![
        Line::from(vec![
            Span::styled(format!("{}  ", paper.title), theme::dim()),
            Span::styled(
                tf(
                    "exam.question.part",
                    &[("number", &part.number.to_string())],
                ),
                theme::dim(),
            ),
        ]),
        Line::default(),
    ];

    if let Some(text) = question.text.as_deref() {
        lines.extend(marked(text, width, theme::panel()));
        lines.push(Line::default());
    }

    if let Some(prompt) = question.prompt.as_deref() {
        lines.extend(marked(prompt, width, theme::panel()));
        lines.push(Line::default());
    }

    if session.kind_of(at) == Kind::Writing {
        match &session.given[at] {
            Given::Wrote(written) if !written.trim().is_empty() => {
                for paragraph in written.split('\n') {
                    lines.extend(marked(paragraph, width, theme::panel()));
                }
            }
            _ => lines.push(Line::from(Span::styled(
                t("exam.review.unanswered"),
                theme::dim(),
            ))),
        }

        return lines;
    }

    let answer = question.answer.unwrap_or(1).saturating_sub(1);

    for (index, option) in question.options.iter().enumerate() {
        let picked = matches!(session.given[at], Given::Chose(chosen) if chosen == index);
        let style = match (index == answer, picked) {
            (true, _) => theme::correct(),
            (false, true) => theme::wrong(),
            _ => theme::dim(),
        };

        let marker = match (index == answer, picked) {
            (true, true) => "\u{2713}",
            (true, false) => "\u{2192}",
            (false, true) => "\u{2717}",
            _ => " ",
        };

        lines.push(Line::from(vec![
            Span::styled(format!("  {marker} {}  ", index + 1), style),
            Span::styled(plain(option), style),
        ]));
    }

    if !session.given[at].answered() {
        lines.push(Line::from(Span::styled(
            format!("  {}", t("exam.review.unanswered")),
            theme::dim(),
        )));
    }

    if let Some(explanation) = question.explanation.as_deref() {
        lines.push(Line::default());
        lines.extend(marked(explanation, width, theme::dim()));
    }

    if let Some(script) = question.script.as_deref() {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            format!("  {}", t("exam.feedback.script")),
            theme::dim(),
        )));
        lines.extend(marked(script, width, theme::dim()));
    }

    lines
}

fn walk(session: &Session) -> io::Result<()> {
    let mut at = 0;
    let total = session.slots.len();

    loop {
        screen::draw(|frame| {
            let area = widgets::panel_area(frame.area());
            let block = widgets::frame(&t("exam.review.title"));
            let inner = block.inner(area);
            frame.render_widget(block, area);

            let [top, body, footer] = Layout::vertical([
                Constraint::Length(2),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .areas(inner);

            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    tf(
                        "exam.question.counter",
                        &[
                            ("index", &(at + 1).to_string()),
                            ("total", &total.to_string()),
                        ],
                    ),
                    theme::dim(),
                ))),
                top,
            );

            let measured = widgets::measure(body);
            frame.render_widget(
                Paragraph::new(review_lines(session, at, measured.width.saturating_sub(2))),
                measured,
            );

            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    t("exam.hint.review"),
                    theme::dim(),
                ))),
                footer,
            );
        })?;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(()),
            Some(KeyCode::Left) | Some(KeyCode::Char('h')) | Some(KeyCode::Char('p')) => {
                at = (at + total - 1) % total;
            }
            Some(KeyCode::Right)
            | Some(KeyCode::Char('l'))
            | Some(KeyCode::Char('n'))
            | Some(KeyCode::Enter) => {
                at = (at + 1) % total;
            }
            _ => {}
        }
    }
}

pub fn draw_summary(frame: &mut ratatui::Frame, known: &[String], session: &Session) {
    let area = widgets::panel_area(frame.area());
    let block = widgets::frame(&t("exam.results.title"));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);

    let measured = widgets::measure(body);

    frame.render_widget(
        Paragraph::new(summary(session, known, measured.width.saturating_sub(2))),
        measured,
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            t("exam.hint.results"),
            theme::dim(),
        ))),
        footer,
    );
}

pub fn show(conn: &rusqlite::Connection, session: &Session) -> io::Result<()> {
    let known = results::learned_in_misses(conn, session);

    loop {
        screen::draw(|frame| draw_summary(frame, &known, session))?;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(()),
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) | Some(KeyCode::Char('r')) => {
                walk(session)?;
            }
            _ => {}
        }
    }
}
