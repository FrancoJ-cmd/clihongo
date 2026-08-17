use ratatui::text::{Line, Span};
use tui_big_text::{BigText, PixelSize};

use crate::ui::theme;

const TORII_LARGE: &[&str] = &[
    "  ████████████████████████████  ",
    "    ████████████████████████    ",
    "      ████████████████████      ",
    "       ███    ████    ███       ",
    "       ███    ████    ███       ",
    "      ████████████████████      ",
    "       ███            ███       ",
    "       ███            ███       ",
    "       ███            ███       ",
    "      █████          █████      ",
];

const TORII: &[&str] = &[
    " ██████████████████ ",
    "   ██████████████   ",
    "    ██   ██   ██    ",
    "   ██████████████   ",
    "    ██        ██    ",
    "    ██        ██    ",
    "   ████      ████   ",
];

const LARGE_AT: u16 = 74;

#[derive(Clone, Copy)]
pub struct Size {
    pub torii_width: u16,
    pub torii_height: u16,
    pub wordmark_width: u16,
    pub wordmark_height: u16,
    large: bool,
}

pub fn size_for(available_width: u16) -> Size {
    if available_width >= LARGE_AT {
        Size {
            torii_width: 32,
            torii_height: 10,
            wordmark_width: 64,
            wordmark_height: 4,
            large: true,
        }
    } else {
        Size {
            torii_width: 20,
            torii_height: 7,
            wordmark_width: 32,
            wordmark_height: 4,
            large: false,
        }
    }
}

pub fn torii(size: Size) -> Vec<Line<'static>> {
    let rows = if size.large { TORII_LARGE } else { TORII };

    rows.iter()
        .map(|row| Line::from(Span::styled(*row, theme::mark())))
        .collect()
}

pub fn wordmark(size: Size) -> BigText<'static> {
    let pixel = if size.large {
        PixelSize::HalfHeight
    } else {
        PixelSize::Quadrant
    };

    BigText::builder()
        .pixel_size(pixel)
        .style(theme::title())
        .lines(vec![Line::from("CLIHONGO")])
        .build()
}

pub fn compact() -> Line<'static> {
    Line::from(vec![
        Span::styled("⛩", theme::mark()),
        Span::styled("  clihongo", theme::title()),
    ])
}
