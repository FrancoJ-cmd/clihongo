use std::io;
use std::time::Duration;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use std::path::PathBuf;

use crate::audio;
use crate::i18n::{t, tf, tn};
use crate::learning::slides::Advance;
use crate::review::question::Question;
use crate::srs::Rating;
use crate::ui::{screen, theme, widgets};
use unicode_width::UnicodeWidthStr;

const TICK: Duration = Duration::from_millis(120);
const OPTION_GUTTER: u16 = 8;

pub enum Response {
    Typed(String),
    Chose(usize),
    Skip,
    Quit,
}

fn header(remaining: usize) -> Line<'static> {
    Line::from(Span::styled(
        tn("review.remaining", remaining as i64, &[]),
        theme::dim(),
    ))
}

fn split_prompt(prompt: &str) -> (&str, &str) {
    match prompt.split_once('\n') {
        Some((subject, instruction)) => (subject, instruction),
        None => (prompt, ""),
    }
}

fn stage(frame: &mut Frame, area: Rect, prompt: &str) {
    let (subject, instruction) = split_prompt(prompt);
    let spot_height = widgets::spotlight_height(subject);
    let group = widgets::centered(area, area.width, spot_height + 2);

    let [spot, gap, note] = Layout::vertical([
        Constraint::Length(spot_height),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(group);

    let _ = gap;
    widgets::spotlight(frame, spot, subject);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            instruction.to_string(),
            theme::dim(),
        )))
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true }),
        note,
    );
}

pub fn draw_typed(frame: &mut Frame, prompt: &str, answer: &str, remaining: usize) {
    let area = widgets::panel_area(frame.area());
    let panel = widgets::frame(&t("review.title"));
    let inner = panel.inner(area);
    frame.render_widget(panel, area);

    let [top, body, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(inner);

    frame.render_widget(Paragraph::new(header(remaining)), top);

    let (subject, instruction) = split_prompt(prompt);
    let spot_height = widgets::spotlight_height(subject);
    let group = widgets::centered(body, body.width, spot_height + 6);

    let [spot, _gap, note, _space, hint, field] = Layout::vertical([
        Constraint::Length(spot_height),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(group);

    widgets::spotlight(frame, spot, subject);
    frame.render_widget(centred(instruction.to_string(), theme::dim()), note);
    frame.render_widget(centred(t("review.typed_hint"), theme::dim()), hint);
    frame.render_widget(
        Paragraph::new(
            Line::from(vec![
                Span::styled("\u{203a} ", theme::cursor()),
                Span::styled(answer.to_string(), theme::title()),
                Span::styled("\u{2588}", theme::cursor()),
            ])
            .alignment(Alignment::Center),
        ),
        field,
    );

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            t("review.hint.typed"),
            theme::dim(),
        ))),
        footer,
    );
}

fn centred(text: String, style: ratatui::style::Style) -> Paragraph<'static> {
    Paragraph::new(Line::from(Span::styled(text, style)).alignment(Alignment::Center))
}

pub fn draw_choice(
    frame: &mut Frame,
    prompt: &str,
    options: &[String],
    selected: usize,
    remaining: usize,
    phase: usize,
) {
    let area = widgets::panel_area(frame.area());
    let panel = widgets::frame(&t("review.title"));
    let inner = panel.inner(area);
    frame.render_widget(panel, area);

    let [top, body, list, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(options.len() as u16 + 1),
        Constraint::Length(1),
    ])
    .areas(inner);

    frame.render_widget(Paragraph::new(header(remaining)), top);
    stage(frame, body, prompt);

    let pulse = (phase / 4).is_multiple_of(2);
    let lines: Vec<Line> = options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let focused = index == selected;
            let marker = if focused && pulse { "\u{25b8}" } else { " " };

            Line::from(vec![
                Span::styled(format!("  {marker}  "), theme::cursor()),
                Span::styled(format!("{}  ", index + 1), theme::selected()),
                Span::styled(
                    option.clone(),
                    if focused {
                        theme::selected()
                    } else {
                        theme::panel()
                    },
                ),
            ])
        })
        .collect();

    let widest = options
        .iter()
        .map(|option| option.width() as u16)
        .max()
        .unwrap_or(0);

    frame.render_widget(
        Paragraph::new(lines),
        widgets::block(list, widest + OPTION_GUTTER, list.height),
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            tf(
                "review.hint.choice",
                &[("last", &options.len().to_string())],
            ),
            theme::dim(),
        ))),
        footer,
    );
}

fn ask_typed(prompt: &str, remaining: usize, replay: Option<PathBuf>) -> io::Result<Response> {
    let mut answer = String::new();

    loop {
        screen::draw(|frame| draw_typed(frame, prompt, &answer, remaining))?;

        match screen::key(TICK)? {
            Some(KeyCode::Esc) => return Ok(Response::Quit),
            Some(KeyCode::Tab) => return Ok(Response::Skip),
            Some(KeyCode::F(5)) => {
                if let Some(path) = replay.as_deref() {
                    audio::play(path);
                }
            }
            Some(KeyCode::Enter) if !answer.trim().is_empty() => {
                return Ok(Response::Typed(answer.trim().to_string()));
            }
            Some(KeyCode::Backspace) => {
                answer.pop();
            }
            Some(KeyCode::Char(typed)) => answer.push(typed),
            _ => {}
        }
    }
}

fn ask_choice(
    prompt: &str,
    options: &[String],
    remaining: usize,
    replay: Option<PathBuf>,
) -> io::Result<Response> {
    let mut selected = 0;
    let mut phase = 0;

    loop {
        screen::draw(|frame| draw_choice(frame, prompt, options, selected, remaining, phase))?;
        phase += 1;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(Response::Quit),
            Some(KeyCode::Char('s')) | Some(KeyCode::Tab) => return Ok(Response::Skip),
            Some(KeyCode::Char('r')) => {
                if let Some(path) = replay.as_deref() {
                    audio::play(path);
                }
            }
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => {
                selected = (selected + options.len() - 1) % options.len();
            }
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => {
                selected = (selected + 1) % options.len();
            }
            Some(KeyCode::Enter) => return Ok(Response::Chose(selected)),
            Some(KeyCode::Char(digit)) if digit.is_ascii_digit() => {
                let index = digit as usize - '0' as usize;
                if (1..=options.len()).contains(&index) {
                    return Ok(Response::Chose(index - 1));
                }
            }
            _ => {}
        }
    }
}

fn track(question: &Question) -> Option<&PathBuf> {
    match question {
        Question::Typed { audio, .. } | Question::Choice { audio, .. } => audio.as_ref(),
    }
}

pub fn ask(question: &Question, remaining: usize) -> io::Result<Response> {
    if let Some(path) = track(question) {
        audio::play(path);
    }

    let replay = track(question).cloned();

    match question {
        Question::Typed { prompt, .. } => ask_typed(prompt, remaining, replay),
        Question::Choice {
            prompt, options, ..
        } => ask_choice(prompt, options, remaining, replay),
    }
}

fn expected_answer(question: &Question) -> &str {
    match question {
        Question::Typed { expected, .. } => expected,
        Question::Choice {
            options, correct, ..
        } => &options[*correct],
    }
}

fn verdict(question: &Question, rating: Rating) -> (Line<'static>, Option<String>) {
    let expected = expected_answer(question).to_string();

    match rating {
        Rating::Correct => (
            Line::from(Span::styled(
                format!("\u{2713} {}", t("review.correct")),
                theme::correct(),
            )),
            None,
        ),
        Rating::Wrong => (
            Line::from(Span::styled(
                format!("\u{2717} {}", t("review.wrong")),
                theme::wrong(),
            )),
            Some(expected),
        ),
        Rating::Skip => (
            Line::from(Span::styled(t("review.skipped"), theme::dim())),
            Some(expected),
        ),
    }
}

fn wait_with_answer(
    title: String,
    headline: Line<'static>,
    answer: Option<String>,
    hint: String,
) -> io::Result<bool> {
    loop {
        screen::draw(|frame| {
            let area = widgets::panel_area(frame.area());
            let panel = widgets::frame(&title);
            let inner = panel.inner(area);
            frame.render_widget(panel, area);

            let [top, stage_area, footer] = Layout::vertical([
                Constraint::Length(2),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .areas(inner);

            frame.render_widget(
                Paragraph::new(headline.clone()).alignment(Alignment::Center),
                top,
            );

            if let Some(answer) = answer.as_deref() {
                let height = widgets::spotlight_height(answer);
                let spot = widgets::centered(stage_area, stage_area.width, height);
                widgets::spotlight(frame, spot, answer);
            }

            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(hint.clone(), theme::dim()))),
                footer,
            );
        })?;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(false),
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) => return Ok(true),
            _ => {}
        }
    }
}

fn wait(title: String, lines: Vec<Line<'static>>, hint: String) -> io::Result<bool> {
    loop {
        screen::draw(|frame| {
            let area = widgets::panel_area(frame.area());
            let panel = widgets::frame(&title);
            let inner = panel.inner(area);
            frame.render_widget(panel, area);

            let [body, footer] =
                Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);

            frame.render_widget(Paragraph::new(lines.clone()), body);
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(hint.clone(), theme::dim()))),
                footer,
            );
        })?;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(false),
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) => return Ok(true),
            _ => {}
        }
    }
}

pub fn feedback(question: &Question, rating: Rating) -> io::Result<Advance> {
    let (headline, answer) = verdict(question, rating);
    let carry_on = wait_with_answer(
        t("review.title"),
        headline,
        answer,
        t("review.hint.feedback"),
    )?;

    Ok(if carry_on {
        Advance::Continue
    } else {
        Advance::Quit
    })
}

pub fn caught_up() -> io::Result<()> {
    wait(
        t("review.title"),
        vec![Line::from(Span::styled(
            format!("  {}", t("review.caught_up")),
            theme::correct(),
        ))],
        t("common.back_to_menu"),
    )?;

    Ok(())
}

pub fn summary(reviewed: usize, correct: usize, skipped: usize) -> io::Result<()> {
    let mut lines = Vec::new();

    if reviewed == 0 {
        lines.push(Line::from(Span::styled(
            format!("  {}", t("review.summary.none")),
            theme::dim(),
        )));
    } else {
        let retention = correct as f64 / reviewed as f64 * 100.0;
        lines.push(widgets::stat(
            &t("review.summary.reviewed"),
            &reviewed.to_string(),
            "",
        ));
        lines.push(widgets::stat(
            &t("review.summary.correct"),
            &correct.to_string(),
            &format!("{retention:.0}%"),
        ));
        if skipped > 0 {
            lines.push(widgets::stat(
                &t("review.summary.skipped"),
                &skipped.to_string(),
                "",
            ));
        }
    }

    wait(t("review.summary.title"), lines, t("common.back_to_menu"))?;

    Ok(())
}
