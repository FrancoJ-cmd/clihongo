use std::sync::RwLock;

use ratatui::style::{Color, Modifier, Style};

pub struct Theme {
    pub name: &'static str,
    pub border: Color,
    pub border_active: Color,
    pub title: Color,
    pub mark: Color,
    pub text: Color,
    pub dim: Color,
    pub cursor: Color,
    pub correct: Color,
    pub wrong: Color,
    pub shimmer: [Color; 4],
}

const VOID: Theme = Theme {
    name: "void",
    border: Color::Rgb(0x24, 0x14, 0x36),
    border_active: Color::Rgb(0xD4, 0xAF, 0x37),
    title: Color::Rgb(0xF2, 0xD6, 0x80),
    mark: Color::Rgb(0xD4, 0xAF, 0x37),
    text: Color::Rgb(0xED, 0xE6, 0xF5),
    dim: Color::Rgb(0x8A, 0x7F, 0xA6),
    cursor: Color::Rgb(0x8A, 0x5C, 0xF6),
    correct: Color::Rgb(0x6F, 0xBF, 0x8B),
    wrong: Color::Rgb(0xC7, 0x5B, 0x5B),
    shimmer: [
        Color::Rgb(0xF2, 0xD6, 0x80),
        Color::Rgb(0xE2, 0xC4, 0x5C),
        Color::Rgb(0xD4, 0xAF, 0x37),
        Color::Rgb(0x8A, 0x6F, 0x22),
    ],
};

const EMBER: Theme = Theme {
    name: "ember",
    border: Color::Rgb(0x3A, 0x1C, 0x1C),
    border_active: Color::Rgb(0xE0, 0x7A, 0x3C),
    title: Color::Rgb(0xF6, 0xC4, 0x7F),
    mark: Color::Rgb(0xE0, 0x7A, 0x3C),
    text: Color::Rgb(0xF3, 0xE6, 0xDC),
    dim: Color::Rgb(0xA1, 0x83, 0x76),
    cursor: Color::Rgb(0xD9, 0x4F, 0x3A),
    correct: Color::Rgb(0x9E, 0xC4, 0x6A),
    wrong: Color::Rgb(0xD9, 0x4F, 0x3A),
    shimmer: [
        Color::Rgb(0xF6, 0xC4, 0x7F),
        Color::Rgb(0xEE, 0xA0, 0x55),
        Color::Rgb(0xE0, 0x7A, 0x3C),
        Color::Rgb(0x8C, 0x46, 0x1F),
    ],
};

const FROST: Theme = Theme {
    name: "frost",
    border: Color::Rgb(0x1B, 0x2A, 0x38),
    border_active: Color::Rgb(0x7C, 0xC4, 0xE0),
    title: Color::Rgb(0xCF, 0xE8, 0xF5),
    mark: Color::Rgb(0x7C, 0xC4, 0xE0),
    text: Color::Rgb(0xE4, 0xEE, 0xF5),
    dim: Color::Rgb(0x76, 0x8C, 0x9E),
    cursor: Color::Rgb(0x59, 0xA8, 0xD6),
    correct: Color::Rgb(0x74, 0xC7, 0xA8),
    wrong: Color::Rgb(0xD1, 0x6B, 0x7E),
    shimmer: [
        Color::Rgb(0xE8, 0xF6, 0xFF),
        Color::Rgb(0xB4, 0xDF, 0xF0),
        Color::Rgb(0x7C, 0xC4, 0xE0),
        Color::Rgb(0x3E, 0x77, 0x92),
    ],
};

const SHU: Theme = Theme {
    name: "shu",
    border: Color::Rgb(0x3A, 0x22, 0x1E),
    border_active: Color::Rgb(0xE0, 0x52, 0x3A),
    title: Color::Rgb(0xFC, 0xFA, 0xF2),
    mark: Color::Rgb(0xE0, 0x52, 0x3A),
    text: Color::Rgb(0xF2, 0xEC, 0xE4),
    dim: Color::Rgb(0x94, 0x8B, 0x84),
    cursor: Color::Rgb(0x4A, 0x7E, 0xB5),
    correct: Color::Rgb(0x7B, 0xA0, 0x5B),
    wrong: Color::Rgb(0xB7, 0x28, 0x2E),
    shimmer: [
        Color::Rgb(0xFC, 0xFA, 0xF2),
        Color::Rgb(0xF2, 0xA9, 0x8E),
        Color::Rgb(0xE0, 0x52, 0x3A),
        Color::Rgb(0x8C, 0x2F, 0x1E),
    ],
};

pub const THEMES: &[&Theme] = &[&VOID, &EMBER, &FROST, &SHU];

static ACTIVE: RwLock<usize> = RwLock::new(0);

pub fn load(name: &str) {
    let index = THEMES
        .iter()
        .position(|theme| theme.name == name)
        .unwrap_or(0);

    if let Ok(mut slot) = ACTIVE.write() {
        *slot = index;
    }
}

pub fn current() -> &'static Theme {
    let index = ACTIVE.read().map(|slot| *slot).unwrap_or(0);

    THEMES[index.min(THEMES.len() - 1)]
}

pub fn names() -> Vec<&'static str> {
    THEMES.iter().map(|theme| theme.name).collect()
}

pub fn base() -> Style {
    Style::default().fg(current().text)
}

pub fn panel() -> Style {
    Style::default().fg(current().text)
}

pub fn border() -> Style {
    Style::default().fg(current().border)
}

pub fn border_active() -> Style {
    Style::default().fg(current().border_active)
}

pub fn title() -> Style {
    Style::default()
        .fg(current().title)
        .add_modifier(Modifier::BOLD)
}

pub fn mark() -> Style {
    Style::default().fg(current().mark)
}

pub fn dim() -> Style {
    Style::default().fg(current().dim)
}

pub fn selected() -> Style {
    Style::default()
        .fg(current().title)
        .add_modifier(Modifier::BOLD)
}

pub fn cursor() -> Style {
    Style::default()
        .fg(current().cursor)
        .add_modifier(Modifier::BOLD)
}

pub fn caret() -> Style {
    Style::default()
        .fg(current().text)
        .bg(current().border_active)
}

pub fn selection() -> Style {
    Style::default().fg(current().text).bg(current().cursor)
}

pub fn highlighted() -> Style {
    Style::default()
        .fg(current().mark)
        .add_modifier(Modifier::BOLD)
}

pub fn annotated() -> Style {
    Style::default()
        .fg(current().mark)
        .add_modifier(Modifier::UNDERLINED)
}

pub fn correct() -> Style {
    Style::default().fg(current().correct)
}

pub fn wrong() -> Style {
    Style::default().fg(current().wrong)
}

pub fn shimmer(distance: usize) -> Style {
    let palette = current().shimmer;

    Style::default().fg(palette[distance.min(palette.len() - 1)])
}
