use std::time::Duration;

use chrono::{Datelike, Local, TimeZone};
use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use rusqlite::{Connection, params};

use crate::i18n::{t, tf, tn};
use crate::srs;
use crate::ui::{screen, theme, widgets};
use crate::utils::time::now_unix;

const TICK: Duration = Duration::from_millis(120);
const RECENT_SESSIONS: i64 = 10;

pub struct Totals {
    pub cards: i64,
    pub mastered: i64,
    pub answers: i64,
    pub correct: i64,
    pub sessions: i64,
    pub streak: i64,
}

pub struct SessionSummary {
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub answers: i64,
    pub correct: i64,
}

pub fn totals(conn: &Connection) -> rusqlite::Result<Totals> {
    let (cards, mastered) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(interval >= ?1), 0) FROM cards",
        params![srs::MASTERED_INTERVAL],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;

    let (answers, correct) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(rating = 1), 0)
         FROM review_log
         WHERE interval_before IS NOT NULL",
        params![],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;

    let sessions = conn.query_row(
        "SELECT COUNT(*) FROM sessions s
         WHERE s.mode = 'flashcard' AND EXISTS (
             SELECT 1 FROM review_log l
             WHERE l.session_id = s.id AND l.interval_before IS NOT NULL
         )",
        params![],
        |row| row.get(0),
    )?;

    Ok(Totals {
        cards,
        mastered,
        answers,
        correct,
        sessions,
        streak: streak(conn)?,
    })
}

fn local_day(timestamp: i64) -> i64 {
    Local
        .timestamp_opt(timestamp, 0)
        .single()
        .map(|moment| moment.date_naive().num_days_from_ce() as i64)
        .unwrap_or(0)
}

fn streak(conn: &Connection) -> rusqlite::Result<i64> {
    let mut statement = conn.prepare(
        "SELECT s.started_at FROM sessions s
         WHERE s.mode = 'flashcard' AND EXISTS (
             SELECT 1 FROM review_log l
             WHERE l.session_id = s.id AND l.interval_before IS NOT NULL
         )
         ORDER BY s.started_at DESC",
    )?;

    let mut days = statement
        .query_map(params![], |row| row.get::<_, i64>(0))?
        .map(|started| started.map(local_day))
        .collect::<Result<Vec<_>, _>>()?;
    days.dedup();

    let today = local_day(now_unix());
    let Some(&latest) = days.first() else {
        return Ok(0);
    };

    if latest < today - 1 {
        return Ok(0);
    }

    let unbroken = days
        .windows(2)
        .take_while(|pair| pair[0] - pair[1] == 1)
        .count() as i64;

    Ok(unbroken + 1)
}

pub fn recent_sessions(conn: &Connection) -> rusqlite::Result<Vec<SessionSummary>> {
    let mut statement = conn.prepare(
        "SELECT s.started_at,
                s.ended_at,
                COUNT(l.id),
                COALESCE(SUM(l.rating = 1), 0)
         FROM sessions s
         JOIN review_log l ON l.session_id = s.id AND l.interval_before IS NOT NULL
         WHERE s.mode = 'flashcard'
         GROUP BY s.id
         ORDER BY s.started_at DESC
         LIMIT ?1",
    )?;

    statement
        .query_map(params![RECENT_SESSIONS], |row| {
            Ok(SessionSummary {
                started_at: row.get(0)?,
                ended_at: row.get(1)?,
                answers: row.get(2)?,
                correct: row.get(3)?,
            })
        })?
        .collect()
}

fn percent(part: i64, whole: i64) -> String {
    if whole == 0 {
        return "\u{2014}".to_string();
    }
    format!("{:.0}%", part as f64 / whole as f64 * 100.0)
}

fn moment(timestamp: i64) -> String {
    Local
        .timestamp_opt(timestamp, 0)
        .single()
        .map(|moment| moment.format("%b %d  %H:%M").to_string())
        .unwrap_or_default()
}

fn duration(summary: &SessionSummary) -> String {
    let Some(ended_at) = summary.ended_at else {
        return "\u{2014}".to_string();
    };

    let minutes = (ended_at - summary.started_at).div_euclid(60);
    if minutes < 60 {
        tf("time.minutes", &[("count", &minutes.max(1).to_string())])
    } else {
        tf(
            "time.hours",
            &[("count", &minutes.div_euclid(60).to_string())],
        )
    }
}

fn body(totals: &Totals, sessions: &[SessionSummary]) -> Vec<Line<'static>> {
    let mut lines = vec![
        widgets::stat(
            &t("stats.learned"),
            &tn("stats.cards", totals.cards, &[]),
            &tf("stats.mastered", &[("count", &totals.mastered.to_string())]),
        ),
        widgets::stat(
            &t("stats.reviewed"),
            &tn("stats.answers", totals.answers, &[]),
            &tf(
                "stats.correct",
                &[("percent", &percent(totals.correct, totals.answers))],
            ),
        ),
        widgets::stat(
            &t("stats.studied"),
            &tn("stats.sessions", totals.sessions, &[]),
            &tf("stats.streak", &[("count", &totals.streak.to_string())]),
        ),
        Line::default(),
        Line::from(Span::styled(
            format!("  {}", t("stats.recent")),
            theme::title(),
        )),
        Line::default(),
    ];

    if sessions.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  {}", t("stats.no_sessions")),
            theme::dim(),
        )));
        return lines;
    }

    for summary in sessions {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {:<18}", moment(summary.started_at)),
                theme::panel(),
            ),
            Span::styled(
                format!("{:<14}", tn("stats.answers", summary.answers, &[])),
                theme::dim(),
            ),
            Span::styled(
                format!("{:<8}", percent(summary.correct, summary.answers)),
                theme::panel(),
            ),
            Span::styled(duration(summary), theme::dim()),
        ]));
    }

    lines
}

fn draw(frame: &mut Frame, lines: &[Line<'static>]) {
    let area = widgets::panel_area(frame.area());
    let panel = widgets::frame(&t("stats.title"));
    let inner = panel.inner(area);
    frame.render_widget(panel, area);

    let [content, footer] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);

    frame.render_widget(Paragraph::new(lines.to_vec()), content);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            t("common.back_to_menu"),
            theme::dim(),
        ))),
        footer,
    );
}

pub fn run(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let lines = body(&totals(conn)?, &recent_sessions(conn)?);

    loop {
        screen::draw(|frame| draw(frame, &lines))?;

        match screen::key(TICK)? {
            Some(KeyCode::Enter) | Some(KeyCode::Esc) | Some(KeyCode::Char('q')) => {
                return Ok(());
            }
            _ => {}
        }
    }
}
