use std::io;
use std::path::Path;
use std::time::Duration;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::exam::format::{Piece, Problem, pieces};
use crate::exam::library::Listing;
use crate::i18n::{t, tf};
use crate::ui::{screen, theme, widgets};
use crate::utils::romaji::to_kana;

pub const TICK: Duration = Duration::from_millis(120);

const OPTION_GUTTER: u16 = 8;
const QUESTION_GAP: u16 = 2;
const HEADER_HEIGHT: u16 = 2;
const PASSAGE_INDENT: &str = "  ";

fn painted(text: &str, base: Style) -> Vec<(char, Style)> {
    let mut painted = Vec::new();

    for piece in pieces(text) {
        match piece {
            Piece::Plain(run) => painted.extend(run.chars().map(|glyph| (glyph, base))),
            Piece::Underlined(run) => painted.extend(
                run.chars()
                    .map(|glyph| (glyph, base.patch(theme::annotated()))),
            ),
            Piece::Ruby {
                base: word,
                reading,
            } => {
                painted.extend(word.chars().map(|glyph| (glyph, base)));
                painted.push(('（', theme::dim()));
                painted.extend(reading.chars().map(|glyph| (glyph, theme::dim())));
                painted.push(('）', theme::dim()));
            }
        }
    }

    painted
}

fn coalesce(run: &[(char, Style)]) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut text = String::new();
    let mut carried: Option<Style> = None;

    for (glyph, style) in run {
        if carried != Some(*style) {
            if let Some(previous) = carried {
                spans.push(Span::styled(std::mem::take(&mut text), previous));
            }
            carried = Some(*style);
        }
        text.push(*glyph);
    }

    if let Some(previous) = carried {
        spans.push(Span::styled(text, previous));
    }

    Line::from(spans)
}

pub fn marked(text: &str, width: u16, base: Style) -> Vec<Line<'static>> {
    let glyphs = painted(text, base);
    let flat: String = glyphs.iter().map(|(glyph, _)| *glyph).collect();

    widgets::wrap_indexed(&flat, width)
        .into_iter()
        .map(|(start, line)| {
            let span = line.chars().count();
            coalesce(&glyphs[start.min(glyphs.len())..(start + span).min(glyphs.len())])
        })
        .collect()
}

pub fn paragraphs(passage: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut building = String::new();

    for line in passage.trim().lines() {
        let line = line.trim();

        if line.is_empty() {
            if !building.is_empty() {
                found.push(std::mem::take(&mut building));
            }
            continue;
        }

        let joined = building
            .chars()
            .next_back()
            .is_some_and(|last| UnicodeWidthChar::width(last).unwrap_or(1) < 2);

        if joined {
            building.push(' ');
        }

        building.push_str(line);
    }

    if !building.is_empty() {
        found.push(building);
    }

    found
}

fn panel(frame: &mut Frame, title: &str, footer: &str) -> Rect {
    let area = widgets::panel_area(frame.area());
    let block = widgets::frame(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [body, hint] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(footer.to_string(), theme::dim()))),
        hint,
    );

    body
}

fn wait(title: &str, lines: Vec<Line<'static>>, footer: &str) -> io::Result<bool> {
    loop {
        screen::draw(|frame| {
            let body = panel(frame, title, footer);
            frame.render_widget(Paragraph::new(lines.clone()), widgets::measure(body));
        })?;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(false),
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) => return Ok(true),
            _ => {}
        }
    }
}

pub fn problems(listing: &Listing) -> io::Result<()> {
    let mut lines = vec![
        Line::from(Span::styled(
            format!("  {}", t("exam.problems.intro")),
            theme::dim(),
        )),
        Line::default(),
    ];

    for Problem { where_at, message } in &listing.problems {
        lines.push(Line::from(vec![
            Span::styled(format!("  {where_at}  "), theme::mark()),
            Span::styled(message.clone(), theme::panel()),
        ]));
    }

    wait(&t("exam.problems.title"), lines, &t("common.back_to_menu"))?;

    Ok(())
}

pub fn notice(message: &str) -> io::Result<()> {
    wait(
        &t("exam.title"),
        vec![Line::from(Span::styled(
            format!("  {message}"),
            theme::panel(),
        ))],
        &t("common.continue_hint"),
    )?;

    Ok(())
}

pub fn rejected(folder: &Path, problems: &[Problem]) -> io::Result<()> {
    let mut lines = vec![
        Line::from(Span::styled(
            format!("  {}", folder.display()),
            theme::dim(),
        )),
        Line::default(),
        Line::from(Span::styled(
            format!("  {}", t("exam.install.rejected")),
            theme::wrong(),
        )),
        Line::default(),
    ];

    for Problem { where_at, message } in problems {
        lines.push(Line::from(vec![
            Span::styled(format!("  {where_at}  "), theme::mark()),
            Span::styled(message.clone(), theme::panel()),
        ]));
    }

    wait(&t("exam.title"), lines, &t("common.continue_hint"))?;

    Ok(())
}

fn ask(lines: Vec<Line<'static>>, yes: String, no: String, default_yes: bool) -> io::Result<bool> {
    let mut agreed = default_yes;
    let mut phase = 0usize;

    loop {
        screen::draw(|frame| {
            let body = panel(frame, &t("exam.title"), &t("exam.install.hint"));
            let pulse = (phase / 4).is_multiple_of(2);

            let mut shown = lines.clone();
            shown.push(Line::default());

            for (index, label) in [&yes, &no].into_iter().enumerate() {
                let focused = (index == 0) == agreed;
                let marker = if focused && pulse { "\u{25b8}" } else { " " };

                shown.push(Line::from(vec![
                    Span::styled(format!("  {marker}  "), theme::cursor()),
                    Span::styled(
                        label.clone(),
                        if focused {
                            theme::selected()
                        } else {
                            theme::panel()
                        },
                    ),
                ]));
            }

            frame.render_widget(Paragraph::new(shown), widgets::measure(body));
        })?;

        phase += 1;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(false),
            Some(KeyCode::Up)
            | Some(KeyCode::Down)
            | Some(KeyCode::Char('k'))
            | Some(KeyCode::Char('j')) => agreed = !agreed,
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) => return Ok(agreed),
            _ => {}
        }
    }
}

pub fn confirm_import(
    title: &str,
    papers: usize,
    questions: usize,
    from: &Path,
) -> io::Result<bool> {
    let lines = vec![
        Line::from(Span::styled(format!("  {title}"), theme::title())),
        Line::from(Span::styled(
            format!(
                "  {}",
                tf(
                    "exam.install.found",
                    &[
                        ("papers", &papers.to_string()),
                        ("questions", &questions.to_string()),
                    ],
                )
            ),
            theme::dim(),
        )),
        Line::default(),
        Line::from(Span::styled(format!("  {}", from.display()), theme::dim())),
    ];

    ask(
        lines,
        t("exam.install.copy_yes"),
        t("exam.install.copy_no"),
        true,
    )
}

pub fn confirm_removal(from: &Path) -> io::Result<bool> {
    let lines = vec![
        Line::from(Span::styled(
            format!("  {}", t("exam.install.copied")),
            theme::correct(),
        )),
        Line::default(),
        Line::from(Span::styled(
            format!("  {}", t("exam.install.remove_question")),
            theme::panel(),
        )),
        Line::from(Span::styled(
            format!("  {}", from.display()),
            theme::wrong(),
        )),
    ];

    ask(
        lines,
        t("exam.install.remove_yes"),
        t("exam.install.remove_no"),
        false,
    )
}

fn listing_line(listing: &Listing, focused: bool, pulse: bool) -> Line<'static> {
    let marker = if focused && pulse { "\u{25b8}" } else { " " };
    let style = match (listing.broken(), focused) {
        (true, _) => theme::dim(),
        (false, true) => theme::selected(),
        (false, false) => theme::panel(),
    };

    let detail = if listing.broken() {
        t("exam.pick.broken")
    } else {
        tf(
            "exam.pick.detail",
            &[
                ("level", listing.level.as_deref().unwrap_or("\u{2014}")),
                ("questions", &listing.questions.to_string()),
            ],
        )
    };

    Line::from(vec![
        Span::styled(format!("  {marker}  "), theme::cursor()),
        Span::styled(format!("{:<28}", listing.title.clone()), style),
        Span::styled(detail, theme::dim()),
    ])
}

pub enum Choice {
    Open(usize),
    Edit(usize),
    AddMedia(usize),
    Add,
    Back,
}

pub fn pick(listings: &[Listing], start: usize) -> io::Result<Choice> {
    let mut selected = start.min(listings.len().saturating_sub(1));
    let mut phase = 0usize;

    loop {
        screen::draw(|frame| {
            let body = panel(frame, &t("exam.title"), &t("exam.pick.hint"));
            let pulse = (phase / 4).is_multiple_of(2);

            let lines: Vec<Line> = if listings.is_empty() {
                vec![Line::from(Span::styled(
                    format!("  {}", t("exam.pick.empty")),
                    theme::dim(),
                ))]
            } else {
                listings
                    .iter()
                    .enumerate()
                    .map(|(index, listing)| listing_line(listing, index == selected, pulse))
                    .collect()
            };

            frame.render_widget(Paragraph::new(lines), widgets::measure(body));
        })?;

        phase += 1;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(Choice::Back),
            Some(KeyCode::Char('a')) => return Ok(Choice::Add),
            Some(KeyCode::Char('e')) if !listings.is_empty() => {
                return Ok(Choice::Edit(selected));
            }
            Some(KeyCode::Char('m')) if !listings.is_empty() => {
                return Ok(Choice::AddMedia(selected));
            }
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) if !listings.is_empty() => {
                selected = (selected + listings.len() - 1) % listings.len();
            }
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) if !listings.is_empty() => {
                selected = (selected + 1) % listings.len();
            }
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) if !listings.is_empty() => {
                return Ok(Choice::Open(selected));
            }
            _ => {}
        }
    }
}

pub struct Briefing<'a> {
    pub title: &'a str,
    pub level: Option<&'a str>,
    pub description: Option<&'a str>,
    pub papers: Vec<(String, usize, Option<u32>)>,
}

pub fn brief(briefing: &Briefing) -> io::Result<Option<bool>> {
    let mut selected = 0usize;
    let mut phase = 0usize;

    loop {
        screen::draw(|frame| {
            let body = panel(frame, briefing.title, &t("exam.brief.hint"));
            let area = widgets::measure(body);
            let mut lines = Vec::new();

            if let Some(level) = briefing.level {
                lines.push(Line::from(Span::styled(
                    format!("  {level}"),
                    theme::title(),
                )));
            }

            if let Some(description) = briefing.description {
                lines.extend(marked(
                    description,
                    area.width.saturating_sub(2),
                    theme::dim(),
                ));
            }

            lines.push(Line::default());

            for (title, questions, minutes) in &briefing.papers {
                let clock = match minutes {
                    Some(minutes) => tf("exam.brief.minutes", &[("count", &minutes.to_string())]),
                    None => String::new(),
                };

                lines.push(Line::from(vec![
                    Span::styled(format!("  {title:<26}"), theme::panel()),
                    Span::styled(
                        format!(
                            "{:<14}",
                            tf("exam.brief.questions", &[("count", &questions.to_string())])
                        ),
                        theme::dim(),
                    ),
                    Span::styled(clock, theme::dim()),
                ]));
            }

            lines.push(Line::default());
            lines.push(Line::from(Span::styled(
                format!("  {}", t("exam.brief.mode")),
                theme::dim(),
            )));

            let pulse = (phase / 4).is_multiple_of(2);

            for (index, (label, detail)) in [
                (t("exam.brief.study"), t("exam.brief.study_detail")),
                (t("exam.brief.exam"), t("exam.brief.exam_detail")),
            ]
            .into_iter()
            .enumerate()
            {
                let focused = index == selected;
                let marker = if focused && pulse { "\u{25b8}" } else { " " };

                lines.push(Line::from(vec![
                    Span::styled(format!("  {marker}  "), theme::cursor()),
                    Span::styled(
                        format!("{label:<12}"),
                        if focused {
                            theme::selected()
                        } else {
                            theme::panel()
                        },
                    ),
                    Span::styled(detail, theme::dim()),
                ]));
            }

            frame.render_widget(Paragraph::new(lines), area);
        })?;

        phase += 1;

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(None),
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => selected = 1 - selected,
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => selected = 1 - selected,
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) => return Ok(Some(selected == 1)),
            _ => {}
        }
    }
}

pub struct Asked<'a> {
    pub paper: &'a str,
    pub part: u32,
    pub instructions: Option<&'a str>,
    pub passage: Option<&'a str>,
    pub text: Option<&'a str>,
    pub options: &'a [String],
    pub spoken: Option<usize>,
    pub position: (usize, usize),
    pub flagged: bool,
    pub clock: Option<String>,
    pub chosen: Option<usize>,
}

fn crumbs(asked: &Asked) -> Line<'static> {
    let (index, total) = asked.position;
    let mut spans = vec![
        Span::styled(format!("{}  ", asked.paper), theme::dim()),
        Span::styled(
            tf("exam.question.part", &[("number", &asked.part.to_string())]),
            theme::dim(),
        ),
        Span::styled(
            format!(
                "   {}",
                tf(
                    "exam.question.counter",
                    &[
                        ("index", &(index + 1).to_string()),
                        ("total", &total.to_string())
                    ]
                )
            ),
            theme::dim(),
        ),
    ];

    if asked.flagged {
        spans.push(Span::styled(
            format!("   {}", t("exam.question.flagged")),
            theme::mark(),
        ));
    }

    if let Some(clock) = &asked.clock {
        spans.push(Span::styled(format!("   {clock}"), theme::border_active()));
    }

    Line::from(spans)
}

fn option_lines(asked: &Asked, width: u16, pulse: bool) -> (Vec<Line<'static>>, u16) {
    let count = asked.spoken.unwrap_or(asked.options.len());
    let mut lines = Vec::new();
    let mut widest = 0u16;

    for index in 0..count {
        let focused = asked.chosen == Some(index);
        let marker = if focused && pulse { "\u{25b8}" } else { " " };
        let style = if focused {
            theme::selected()
        } else {
            theme::panel()
        };

        let label = match asked.options.get(index) {
            Some(option) => option.clone(),
            None => t("exam.question.spoken"),
        };

        widest = widest.max(label.width() as u16);

        let mut spans = vec![
            Span::styled(format!("  {marker}  "), theme::cursor()),
            Span::styled(format!("{}  ", index + 1), theme::selected()),
        ];
        spans.extend(
            marked(&label, width, style)
                .into_iter()
                .next()
                .map(|line| line.spans)
                .unwrap_or_default(),
        );

        lines.push(Line::from(spans));
    }

    (lines, widest)
}

pub fn draw_question(frame: &mut Frame, asked: &Asked, footer: &str, phase: usize) {
    let body = panel(frame, &t("exam.title"), footer);
    let area = widgets::measure(body);
    let count = asked.spoken.unwrap_or(asked.options.len()) as u16;

    let mut lines = Vec::new();

    if let Some(instructions) = asked.instructions {
        lines.extend(marked(
            instructions,
            area.width.saturating_sub(2),
            theme::dim(),
        ));
        lines.push(Line::default());
    }

    if let Some(passage) = asked.passage {
        for paragraph in paragraphs(passage) {
            for line in marked(&paragraph, area.width.saturating_sub(4), theme::panel()) {
                let mut spans = vec![Span::styled(PASSAGE_INDENT, theme::dim())];
                spans.extend(line.spans);
                lines.push(Line::from(spans));
            }
        }
        lines.push(Line::default());
    }

    if let Some(text) = asked.text {
        lines.extend(marked(text, area.width.saturating_sub(2), theme::panel()));
    }

    let [top, rest] =
        Layout::vertical([Constraint::Length(HEADER_HEIGHT), Constraint::Min(0)]).areas(area);

    frame.render_widget(Paragraph::new(crumbs(asked)), top);

    let [content, _gap, list, _rest] = Layout::vertical([
        Constraint::Length(lines.len() as u16),
        Constraint::Length(QUESTION_GAP),
        Constraint::Length(count),
        Constraint::Min(0),
    ])
    .areas(rest);
    frame.render_widget(Paragraph::new(lines), content);

    let pulse = (phase / 4).is_multiple_of(2);
    let (options, widest) = option_lines(asked, list.width.saturating_sub(OPTION_GUTTER), pulse);

    frame.render_widget(
        Paragraph::new(options),
        widgets::block(list, widest + OPTION_GUTTER, list.height),
    );
}

pub struct Verdict<'a> {
    pub correct: bool,
    pub answer: Option<&'a str>,
    pub explanation: Option<&'a str>,
    pub script: Option<&'a str>,
}

pub fn feedback(verdict: &Verdict) -> io::Result<bool> {
    let mut lines = vec![
        Line::from(Span::styled(
            format!(
                "  {}",
                if verdict.correct {
                    format!("\u{2713} {}", t("exam.feedback.correct"))
                } else {
                    format!("\u{2717} {}", t("exam.feedback.wrong"))
                }
            ),
            if verdict.correct {
                theme::correct()
            } else {
                theme::wrong()
            },
        )),
        Line::default(),
    ];

    if let Some(answer) = verdict.answer.filter(|_| !verdict.correct) {
        lines.push(Line::from(vec![
            Span::styled(format!("  {}  ", t("exam.feedback.answer")), theme::dim()),
            Span::styled(answer.to_string(), theme::title()),
        ]));
        lines.push(Line::default());
    }

    if let Some(explanation) = verdict.explanation {
        lines.extend(marked(explanation, 68, theme::panel()));
        lines.push(Line::default());
    }

    if let Some(script) = verdict.script {
        lines.push(Line::from(Span::styled(
            format!("  {}", t("exam.feedback.script")),
            theme::dim(),
        )));
        lines.extend(marked(script, 68, theme::dim()));
    }

    wait(&t("exam.title"), lines, &t("exam.hint.feedback"))
}

struct Composer {
    text: String,
    pending: String,
    kana: bool,
}

fn settled(pending: &str, converted: &str) -> bool {
    if converted.chars().any(|glyph| glyph.is_ascii_alphabetic()) {
        return false;
    }

    !pending.ends_with('n') || pending.ends_with("nn")
}

impl Composer {
    fn commit(&mut self) {
        if !self.pending.is_empty() {
            let converted = to_kana(&self.pending);
            self.text.push_str(&converted);
            self.pending.clear();
        }
    }

    fn push(&mut self, glyph: char) {
        if !self.kana || !glyph.is_ascii_alphabetic() {
            self.commit();
            self.text.push(glyph);
            return;
        }

        self.pending.push(glyph);
        let converted = to_kana(&self.pending);

        if settled(&self.pending, &converted) {
            self.text.push_str(&converted);
            self.pending.clear();
        }
    }

    fn backspace(&mut self) {
        if self.pending.pop().is_none() {
            self.text.pop();
        }
    }

    fn shown(&self) -> String {
        format!("{}{}", self.text, self.pending)
    }

    fn finished(&mut self) -> String {
        self.commit();
        self.text.clone()
    }
}

pub struct Writing<'a> {
    pub paper: &'a str,
    pub part: u32,
    pub instructions: Option<&'a str>,
    pub prompt: &'a str,
    pub checklist: &'a [String],
    pub min_chars: Option<usize>,
    pub max_chars: Option<usize>,
    pub position: (usize, usize),
    pub clock: Option<String>,
}

fn counter(writing: &Writing, length: usize) -> Line<'static> {
    let target = match (writing.min_chars, writing.max_chars) {
        (Some(low), Some(high)) => format!("{low}\u{2013}{high}"),
        (Some(low), None) => format!("{low}+"),
        (None, Some(high)) => format!("\u{2264}{high}"),
        (None, None) => String::new(),
    };

    let short = writing.min_chars.is_some_and(|low| length < low);
    let over = writing.max_chars.is_some_and(|high| length > high);

    Line::from(vec![
        Span::styled(
            format!(
                "  {}  ",
                tf("exam.writing.count", &[("count", &length.to_string())])
            ),
            if short || over {
                theme::wrong()
            } else {
                theme::correct()
            },
        ),
        Span::styled(target, theme::dim()),
    ])
}

pub fn compose(writing: &Writing, initial: &str, kana: bool) -> io::Result<(String, bool)> {
    let mut composer = Composer {
        text: initial.to_string(),
        pending: String::new(),
        kana,
    };

    loop {
        let shown = composer.shown();
        let length = shown.chars().count();

        screen::draw(|frame| {
            let footer = if composer.kana {
                t("exam.hint.writing_kana")
            } else {
                t("exam.hint.writing")
            };

            let body = panel(frame, &t("exam.title"), &footer);
            let area = widgets::measure(body);

            let [top, prompt, field, tail] = Layout::vertical([
                Constraint::Length(2),
                Constraint::Length(4),
                Constraint::Min(0),
                Constraint::Length(writing.checklist.len() as u16 + 2),
            ])
            .areas(area);

            let (index, total) = writing.position;
            let mut crumb = vec![
                Span::styled(format!("{}  ", writing.paper), theme::dim()),
                Span::styled(
                    tf(
                        "exam.question.part",
                        &[("number", &writing.part.to_string())],
                    ),
                    theme::dim(),
                ),
                Span::styled(
                    format!(
                        "   {}",
                        tf(
                            "exam.question.counter",
                            &[
                                ("index", &(index + 1).to_string()),
                                ("total", &total.to_string())
                            ]
                        )
                    ),
                    theme::dim(),
                ),
            ];

            if let Some(clock) = &writing.clock {
                crumb.push(Span::styled(format!("   {clock}"), theme::border_active()));
            }

            frame.render_widget(Paragraph::new(Line::from(crumb)), top);

            let mut head = Vec::new();
            if let Some(instructions) = writing.instructions {
                head.extend(marked(
                    instructions,
                    prompt.width.saturating_sub(2),
                    theme::dim(),
                ));
            }
            head.extend(marked(
                writing.prompt,
                prompt.width.saturating_sub(2),
                theme::panel(),
            ));
            frame.render_widget(Paragraph::new(head), prompt);

            let mut written: Vec<Line> = Vec::new();
            for paragraph in shown.split('\n') {
                let wrapped = widgets::wrap(paragraph, field.width.saturating_sub(4));
                if wrapped.is_empty() {
                    written.push(Line::default());
                }
                for line in wrapped {
                    written.push(Line::from(Span::styled(
                        format!("  {line}"),
                        theme::panel(),
                    )));
                }
            }

            if let Some(last) = written.last_mut() {
                last.spans.push(Span::styled("\u{2588}", theme::cursor()));
            } else {
                written.push(Line::from(Span::styled("  \u{2588}", theme::cursor())));
            }

            frame.render_widget(Paragraph::new(written), field);

            let mut foot = vec![counter(writing, length)];
            for item in writing.checklist {
                foot.push(Line::from(Span::styled(
                    format!("  \u{00b7} {item}"),
                    theme::dim(),
                )));
            }
            frame.render_widget(Paragraph::new(foot), tail);
        })?;

        match screen::key(TICK)? {
            Some(KeyCode::Esc) => return Ok((composer.finished(), false)),
            Some(KeyCode::Tab) => {
                composer.commit();
                composer.kana = !composer.kana;
            }
            Some(KeyCode::Enter) => composer.push('\n'),
            Some(KeyCode::Backspace) => composer.backspace(),
            Some(KeyCode::Char(glyph)) => composer.push(glyph),
            _ => {}
        }
    }
}

pub fn paper_done(title: &str, unanswered: usize, last: bool) -> io::Result<bool> {
    let mut lines = vec![
        Line::from(Span::styled(format!("  {title}"), theme::title())),
        Line::default(),
    ];

    if unanswered > 0 {
        lines.push(Line::from(Span::styled(
            format!(
                "  {}",
                tf(
                    "exam.paper.unanswered",
                    &[("count", &unanswered.to_string())]
                )
            ),
            theme::wrong(),
        )));
        lines.push(Line::default());
    }

    lines.push(Line::from(Span::styled(
        format!(
            "  {}",
            if last {
                t("exam.paper.finish")
            } else {
                t("exam.paper.next")
            }
        ),
        theme::dim(),
    )));

    wait(&t("exam.title"), lines, &t("exam.hint.paper"))
}
