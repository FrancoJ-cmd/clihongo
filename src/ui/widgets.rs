use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Padding, Paragraph};
use tui_big_text::{BigText, PixelSize};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::ui::theme;

const FILLED: &str = "▰";
const EMPTY: &str = "▱";
const SHIMMER_WIDTH: usize = 4;

pub const PAD_X: u16 = 3;
pub const PAD_Y: u16 = 1;

const MEASURE: u16 = 74;
const READING_MEASURE: u16 = 108;
const BIG_TEXT_MAX: usize = 12;
const SPACED_MAX: usize = 8;
const STAGE_MARGIN: u16 = 2;

const MIN_PANEL_WIDTH: u16 = 52;
const MAX_PANEL_WIDTH: u16 = 160;
const MIN_PANEL_HEIGHT: u16 = 22;
const MAX_PANEL_HEIGHT: u16 = 64;

pub fn frame(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border())
        .title(Line::from(vec![
            Span::styled(" ✦ ", theme::border_active()),
            Span::styled(title.to_string(), theme::title()),
            Span::styled(" ", theme::border_active()),
        ]))
        .padding(Padding::symmetric(PAD_X, PAD_Y))
}

pub fn shimmer_bar(width: usize, ratio: f64, phase: usize) -> Line<'static> {
    let filled = ((width as f64 * ratio).round() as usize).min(width);
    let crest = phase % (filled + SHIMMER_WIDTH).max(1);

    let mut spans = Vec::with_capacity(width);

    for cell in 0..filled {
        let distance = crest.abs_diff(cell);
        spans.push(Span::styled(FILLED, theme::shimmer(distance)));
    }

    for _ in filled..width {
        spans.push(Span::styled(EMPTY, theme::border()));
    }

    Line::from(spans)
}

pub fn step(label: &str, state: StepState) -> Line<'static> {
    let (marker, style) = match state {
        StepState::Done => ("✦", theme::border_active()),
        StepState::Active => ("◈", theme::cursor()),
        StepState::Waiting => ("·", theme::dim()),
    };

    let label_style = match state {
        StepState::Waiting => theme::dim(),
        _ => theme::panel(),
    };

    Line::from(vec![
        Span::styled(format!("  {marker}  "), style),
        Span::styled(label.to_string(), label_style),
    ])
}

#[derive(Clone, Copy)]
pub enum StepState {
    Done,
    Active,
    Waiting,
}

pub fn stat(label: &str, value: &str, note: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {label:<12}"), theme::dim()),
        Span::styled(format!("{value:<10}"), theme::panel()),
        Span::styled(note.to_string(), theme::dim()),
    ])
}

const CLINGING: [char; 15] = [
    '。', '、', '」', '』', '）', '？', '！', '・', '，', '．', ',', '.', ')', ';', ':',
];

pub fn wrap(text: &str, width: u16) -> Vec<String> {
    wrap_indexed(text, width)
        .into_iter()
        .map(|(_, line)| line)
        .collect()
}

fn emit(line: &[(usize, char)]) -> (usize, String) {
    let start = line.first().map(|(index, _)| *index).unwrap_or_default();
    let mut text: String = line.iter().map(|(_, character)| *character).collect();

    while text.ends_with(' ') {
        text.pop();
    }

    (start, text)
}

pub fn wrap_indexed(text: &str, width: u16) -> Vec<(usize, String)> {
    let limit = (width.max(1) as usize).max(2);
    let mut lines = Vec::new();
    let mut line: Vec<(usize, char)> = Vec::new();
    let mut filled = 0;
    let mut breakpoint = None;

    for (index, character) in text.chars().enumerate() {
        let step = UnicodeWidthChar::width(character).unwrap_or(0);

        if character == ' ' {
            if line.is_empty() {
                continue;
            }
            breakpoint = Some(line.len());
        }

        if filled + step > limit && !line.is_empty() && !CLINGING.contains(&character) {
            match breakpoint.filter(|_| character.is_ascii_alphanumeric()) {
                Some(at) => {
                    let carried = line.split_off(at + 1);
                    line.truncate(at);
                    lines.push(emit(&line));
                    filled = carried
                        .iter()
                        .map(|(_, character)| UnicodeWidthChar::width(*character).unwrap_or(0))
                        .sum();
                    line = carried;
                }
                None => {
                    lines.push(emit(&line));
                    line.clear();
                    filled = 0;
                }
            }

            breakpoint = None;
        }

        line.push((index, character));
        filled += step;
    }

    if line.iter().any(|(_, character)| !character.is_whitespace()) {
        lines.push(emit(&line));
    }

    lines
}

pub fn block(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let x = area.x + (area.width - width) / 2;

    Rect {
        x,
        y: area.y,
        width,
        height: height.min(area.height),
    }
}

pub fn measure(area: Rect) -> Rect {
    let width = area.width.min(MEASURE);
    let x = area.x + (area.width - width) / 2;

    Rect {
        x,
        y: area.y,
        width,
        height: area.height,
    }
}

fn spaced(text: &str) -> String {
    text.chars()
        .map(|glyph| glyph.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn spotlight_height(text: &str) -> u16 {
    if is_big_text(text) { 4 } else { 1 }
}

pub fn stage_height(subject: &str) -> u16 {
    spotlight_height(subject) + STAGE_MARGIN * 2
}

pub fn stage(frame: &mut Frame, area: Rect, subject: &str) {
    let height = spotlight_height(subject);
    let top = area.y + STAGE_MARGIN.min(area.height.saturating_sub(height));

    spotlight(
        frame,
        Rect {
            x: area.x,
            y: top,
            width: area.width,
            height,
        },
        subject,
    );
}

fn is_big_text(text: &str) -> bool {
    text.is_ascii() && !text.trim().is_empty() && text.chars().count() <= BIG_TEXT_MAX
}

pub fn spotlight(frame: &mut Frame, area: Rect, text: &str) {
    if is_big_text(text) {
        let width = text.chars().count() as u16 * 8;
        let big = BigText::builder()
            .pixel_size(PixelSize::HalfHeight)
            .style(theme::title())
            .lines(vec![Line::from(text.to_string())])
            .build();

        frame.render_widget(big, centered(area, width, 4));
        return;
    }

    let rendered = if text.chars().count() <= SPACED_MAX {
        spaced(text)
    } else {
        text.to_string()
    };

    let width = rendered.width() as u16;
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(rendered, theme::title()))),
        centered(area, width.min(area.width), 1),
    );
}

pub fn reading_measure(area: Rect) -> Rect {
    let width = area.width.min(READING_MEASURE);
    let x = area.x + (area.width - width) / 2;

    Rect {
        x,
        y: area.y,
        width,
        height: area.height,
    }
}

pub fn fitted_panel(screen: Rect, wanted_height: u16) -> Rect {
    let full = panel_area(screen);
    let height = wanted_height.clamp(MIN_PANEL_HEIGHT, full.height);

    centered(screen, full.width, height)
}

pub fn panel_area(screen: Rect) -> Rect {
    let width = (screen.width * 3 / 4).clamp(MIN_PANEL_WIDTH, MAX_PANEL_WIDTH);
    let height = (screen.height * 4 / 5).clamp(MIN_PANEL_HEIGHT, MAX_PANEL_HEIGHT);

    centered(screen, width, height)
}

pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;

    Rect {
        x,
        y,
        width: width.min(area.width),
        height: height.min(area.height),
    }
}
