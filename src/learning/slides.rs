use std::io;
use std::path::Path;
use std::time::Duration;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::i18n::t;
use crate::ui::{help, screen, theme, widgets};

const TICK: Duration = Duration::from_millis(120);
const VALUE_INDENT: &str = "  ";

pub struct Field {
    pub topic: String,
    pub values: Vec<String>,
}

impl Field {
    pub fn single(topic: &str, value: impl Into<String>) -> Self {
        Self {
            topic: topic.to_string(),
            values: vec![value.into()],
        }
    }

    pub fn list(topic: &str, values: impl IntoIterator<Item = String>) -> Self {
        Self {
            topic: topic.to_string(),
            values: values.into_iter().collect(),
        }
    }
}

pub struct Slide {
    pub heading: String,
    pub subject: Option<String>,
    pub body: String,
    pub fields: Vec<Field>,
    pub help: Vec<String>,
    pub replayable: bool,
}

impl Slide {
    pub fn new(heading: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            replayable: false,
            heading: heading.into(),
            subject: None,
            body: body.into(),
            fields: Vec::new(),
            help: Vec::new(),
        }
    }

    pub fn with_subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    pub fn with_fields(mut self, fields: Vec<Field>) -> Self {
        self.help = fields.iter().map(|field| field.topic.clone()).collect();
        self.fields = fields;
        self
    }
}

pub enum Advance {
    Continue,
    Quit,
}

fn prose(slide: &Slide, width: u16) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = slide
        .body
        .lines()
        .map(|line| Line::from(Span::styled(line.to_string(), theme::panel())))
        .collect();

    let value_width = width.saturating_sub(VALUE_INDENT.len() as u16);

    for field in &slide.fields {
        if !lines.is_empty() {
            lines.push(Line::default());
        }

        lines.push(Line::from(Span::styled(
            help::label(&field.topic),
            theme::border_active(),
        )));

        for value in &field.values {
            for wrapped in widgets::wrap(value, value_width) {
                lines.push(Line::from(Span::styled(
                    format!("{VALUE_INDENT}{wrapped}"),
                    theme::panel(),
                )));
            }
        }
    }

    lines
}

pub fn draw(frame: &mut Frame, slide: &Slide, scroll: u16) {
    let area = widgets::panel_area(frame.area());
    let panel = widgets::frame(&slide.heading);
    let panel_inner = panel.inner(area);
    frame.render_widget(panel, area);

    let (inner, aside) = help::split(panel_inner, &slide.help);
    if let Some(aside) = aside {
        help::draw(frame, aside, &slide.help, scroll);
    }

    let stage_height = slide
        .subject
        .as_deref()
        .map(widgets::stage_height)
        .unwrap_or(0);

    let [stage, body, footer] = Layout::vertical([
        Constraint::Length(stage_height),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(inner);

    if let Some(subject) = slide.subject.as_deref() {
        let height = widgets::spotlight_height(subject);
        widgets::spotlight(
            frame,
            widgets::centered(stage, stage.width, height),
            subject,
        );
    }

    let body = widgets::measure(body);

    frame.render_widget(
        Paragraph::new(prose(slide, body.width))
            .style(theme::panel())
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        body,
    );

    let mut hint = t("slide.hint");

    if slide.replayable {
        hint = format!("{hint}   {}", t("slide.replay_hint"));
    }

    if !slide.help.is_empty() {
        hint = format!("{hint}   {}", t("slide.help_hint"));
    }

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(hint, theme::dim()))),
        footer,
    );
}

pub fn preview(frame: &mut ratatui::Frame, slide: &Slide) {
    draw(frame, slide, 0);
}

pub fn show(slide: &Slide) -> io::Result<Advance> {
    show_with_replay(slide, None)
}

pub fn show_with_replay(slide: &Slide, replay: Option<&Path>) -> io::Result<Advance> {
    let mut scroll = 0;

    if let Some(path) = replay {
        crate::audio::play(path);
    }

    loop {
        screen::draw(|frame| draw(frame, slide, scroll))?;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(Advance::Quit),
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) => return Ok(Advance::Continue),
            Some(KeyCode::Char('h')) => help::toggle(),
            Some(KeyCode::Char('r')) => {
                if let Some(path) = replay {
                    crate::audio::play(path);
                }
            }
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => scroll = scroll.saturating_add(1),
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => scroll = scroll.saturating_sub(1),
            _ => {}
        }
    }
}

pub fn present(slides: &[Slide]) -> io::Result<Advance> {
    for slide in slides {
        if let Advance::Quit = show(slide)? {
            return Ok(Advance::Quit);
        }
    }

    Ok(Advance::Continue)
}
