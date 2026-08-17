use std::time::{Duration, Instant};

use crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use rusqlite::Connection;

use crate::exam;
use crate::i18n::{t, tf, tn};
use crate::learning::learn::{self, LearnStatus};
use crate::learning::selection::learned_today;
use crate::reading;
use crate::review::session::{self, ReviewStatus};
use crate::settings::{self, daily_suggestion};
use crate::stats;
use crate::ui::{logo, screen, theme, widgets};
use crate::utils::time::{now_unix, start_of_today};

const TICK: Duration = Duration::from_millis(120);
const PULSE_TICKS: usize = 4;
const LABEL_WIDTH: usize = 14;
const ENTRY_COUNT: usize = 7;
const DETAIL_COLUMN: usize = 5 + 3 + LABEL_WIDTH;

struct MenuState {
    learn: LearnStatus,
    listening: LearnStatus,
    learned: i64,
    review: ReviewStatus,
    exams: usize,
    now: i64,
    selected: usize,
}

fn gather(conn: &Connection, selected: usize) -> Result<MenuState, Box<dyn std::error::Error>> {
    Ok(MenuState {
        learn: learn::learn_status(conn)?,
        listening: learn::listening_status(conn)?,
        learned: learned_today(conn, start_of_today())?,
        review: session::review_status(conn)?,
        exams: exam::library::list().len(),
        now: now_unix(),
        selected,
    })
}

fn exams_detail(available: usize) -> String {
    if available == 0 {
        t("menu.exams_none")
    } else {
        tn("menu.exams_available", available as i64, &[])
    }
}

fn listen_detail(status: LearnStatus) -> String {
    match status {
        LearnStatus::Available => t("menu.listen.available"),
        _ => t("menu.listen.gated"),
    }
}

fn learn_detail(status: LearnStatus, learned: i64) -> (String, bool) {
    match status {
        LearnStatus::Available => {
            let target = daily_suggestion();
            let counter = tf(
                "menu.learn.counter",
                &[
                    ("learned", &learned.to_string()),
                    ("target", &target.to_string()),
                ],
            );

            if learned >= target {
                (
                    format!("{counter}  \u{2014}  {}", t("menu.learn.hit_target")),
                    true,
                )
            } else {
                (counter, true)
            }
        }
        LearnStatus::ReviewGated => (t("menu.learn.review_gated"), false),
        LearnStatus::Exhausted => (t("menu.learn.exhausted"), false),
    }
}

fn time_until(seconds: i64) -> String {
    let minutes = seconds.div_euclid(60).max(1);
    if minutes < 60 {
        tf("time.minutes", &[("count", &minutes.to_string())])
    } else if minutes < 60 * 24 {
        tf(
            "time.hours",
            &[("count", &minutes.div_euclid(60).to_string())],
        )
    } else {
        tf(
            "time.days",
            &[("count", &minutes.div_euclid(60 * 24).to_string())],
        )
    }
}

fn review_detail(status: ReviewStatus, now: i64) -> (String, bool) {
    match status {
        ReviewStatus::Due(due) => (tn("menu.review.due", due, &[]), true),
        ReviewStatus::NextDue(at) => (
            tf("menu.review.next_due", &[("time", &time_until(at - now))]),
            false,
        ),
        ReviewStatus::Nothing => (t("menu.review.nothing"), false),
    }
}

fn entry(
    key: &str,
    label: &str,
    detail: &str,
    enabled: bool,
    focused: bool,
    pulse: bool,
    width: u16,
) -> Vec<Line<'static>> {
    let marker = if focused && pulse { "\u{25b8}" } else { " " };
    let label_style = match (enabled, focused) {
        (false, _) => theme::dim(),
        (true, true) => theme::selected(),
        (true, false) => theme::panel(),
    };
    let key_style = if enabled {
        theme::selected()
    } else {
        theme::dim()
    };

    let mut detail = widgets::wrap(detail, width.saturating_sub(DETAIL_COLUMN as u16)).into_iter();

    let mut lines = vec![Line::from(vec![
        Span::styled(format!("  {marker}  "), theme::cursor()),
        Span::styled(format!("{key}  "), key_style),
        Span::styled(format!("{label:<LABEL_WIDTH$}"), label_style),
        Span::styled(detail.next().unwrap_or_default(), theme::dim()),
    ])];

    for continuation in detail {
        lines.push(Line::from(Span::styled(
            format!("{:DETAIL_COLUMN$}{continuation}", ""),
            theme::dim(),
        )));
    }

    lines
}

fn draw(frame: &mut ratatui::Frame, state: &MenuState, phase: usize) {
    let area = widgets::panel_area(frame.area());
    let panel = widgets::frame(&t("menu.title"));
    let inner = panel.inner(area);
    frame.render_widget(panel, area);

    let size = logo::size_for(inner.width);

    let [mark, _upper, word, _lower, list] = Layout::vertical([
        Constraint::Length(size.torii_height),
        Constraint::Length(2),
        Constraint::Length(size.wordmark_height),
        Constraint::Length(3),
        Constraint::Min(0),
    ])
    .areas(inner);

    frame.render_widget(
        Paragraph::new(logo::torii(size)),
        widgets::centered(mark, size.torii_width, size.torii_height),
    );
    frame.render_widget(
        logo::wordmark(size),
        widgets::centered(word, size.wordmark_width, size.wordmark_height),
    );

    let pulse = (phase / PULSE_TICKS).is_multiple_of(2);
    let (learn_text, learn_enabled) = learn_detail(state.learn, state.learned);
    let (review_text, review_enabled) = review_detail(state.review, state.now);

    let entries = [
        entry(
            "1",
            &t("menu.learn.label"),
            &learn_text,
            learn_enabled,
            state.selected == 0,
            pulse,
            list.width,
        ),
        entry(
            "2",
            &t("menu.review.label"),
            &review_text,
            review_enabled,
            state.selected == 1,
            pulse,
            list.width,
        ),
        entry(
            "3",
            &t("menu.listen.label"),
            &listen_detail(state.listening),
            matches!(state.listening, LearnStatus::Available),
            state.selected == 2,
            pulse,
            list.width,
        ),
        entry(
            "4",
            &t("menu.read"),
            "",
            true,
            state.selected == 3,
            pulse,
            list.width,
        ),
        entry(
            "5",
            &t("menu.exams"),
            &exams_detail(state.exams),
            true,
            state.selected == 4,
            pulse,
            list.width,
        ),
        entry(
            "6",
            &t("menu.stats"),
            "",
            true,
            state.selected == 5,
            pulse,
            list.width,
        ),
        entry(
            "7",
            &t("menu.settings"),
            "",
            true,
            state.selected == 6,
            pulse,
            list.width,
        ),
    ];

    let wrapped: usize = entries.iter().map(|entry| entry.len()).sum();
    let separators = entries
        .windows(2)
        .filter(|pair| pair[0].len() > 1 || pair[1].len() > 1)
        .count();
    let breathe = separators > 0 && wrapped + separators + 2 <= list.height as usize;

    let mut lines: Vec<Line> = Vec::new();
    let mut previous = 0;

    for entry in entries {
        if breathe && !lines.is_empty() && (previous > 1 || entry.len() > 1) {
            lines.push(Line::default());
        }

        previous = entry.len();
        lines.extend(entry);
    }

    lines.push(Line::default());
    lines.extend(entry(
        "q",
        &t("menu.quit"),
        "",
        false,
        false,
        false,
        list.width,
    ));

    frame.render_widget(Paragraph::new(lines), list);
}

pub fn preview(frame: &mut ratatui::Frame, conn: &Connection) {
    if let Ok(state) = gather(conn, 0) {
        draw(frame, &state, 0);
    }
}

fn activate(conn: &Connection, state: &MenuState) -> Result<(), Box<dyn std::error::Error>> {
    match state.selected {
        0 if matches!(state.learn, LearnStatus::Available) => {
            learn::run(conn)?;
            settings::flush_help(conn)?;
        }
        1 if matches!(state.review, ReviewStatus::Due(_)) => session::run(conn)?,
        2 if matches!(state.listening, LearnStatus::Available) => {
            learn::run_listening(conn)?;
            settings::flush_help(conn)?;
        }
        3 => reading::screen::run(conn)?,
        4 => exam::run(conn)?,
        5 => stats::run(conn)?,
        6 => settings::run(conn)?,
        _ => {}
    }

    Ok(())
}

pub fn run(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let mut phase = 0;
    let mut last = Instant::now();
    let mut state = gather(conn, 0)?;

    loop {
        screen::draw(|frame| draw(frame, &state, phase))?;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(()),
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => {
                state.selected = (state.selected + ENTRY_COUNT - 1) % ENTRY_COUNT;
            }
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => {
                state.selected = (state.selected + 1) % ENTRY_COUNT;
            }
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) => {
                activate(conn, &state)?;
                state = gather(conn, state.selected)?;
            }
            Some(KeyCode::Char(digit @ '1'..='7')) => {
                state.selected = digit as usize - '1' as usize;
                activate(conn, &state)?;
                state = gather(conn, state.selected)?;
            }
            _ => {}
        }

        if last.elapsed() >= TICK {
            phase += 1;
            last = Instant::now();
        }
    }
}
