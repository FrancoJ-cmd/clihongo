use std::sync::atomic::{AtomicBool, Ordering};

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Padding, Paragraph, Wrap};

use crate::i18n::t;
use crate::ui::theme;

pub const MIN_WIDTH: u16 = 76;
pub const WIDTH: u16 = 32;

static VISIBLE: AtomicBool = AtomicBool::new(true);

pub fn set(visible: bool) {
    VISIBLE.store(visible, Ordering::Relaxed);
}

pub fn visible() -> bool {
    VISIBLE.load(Ordering::Relaxed)
}

pub fn toggle() {
    VISIBLE.fetch_xor(true, Ordering::Relaxed);
}

pub fn label(topic: &str) -> String {
    t(&format!("help.{topic}.label"))
}

pub fn fits(area: Rect, topics: &[String]) -> bool {
    visible() && !topics.is_empty() && area.width >= MIN_WIDTH
}

pub fn split(area: Rect, topics: &[String]) -> (Rect, Option<Rect>) {
    if !fits(area, topics) {
        return (area, None);
    }

    let [main, aside] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(WIDTH)]).areas(area);

    (main, Some(aside))
}

pub fn draw(frame: &mut Frame, area: Rect, topics: &[String], scroll: u16) {
    let panel = Block::default()
        .borders(Borders::LEFT)
        .border_style(theme::border())
        .padding(Padding::new(2, 1, 0, 0));
    let inner = panel.inner(area);
    frame.render_widget(panel, area);

    let mut lines = Vec::new();
    for topic in topics {
        lines.push(Line::from(Span::styled(
            label(topic),
            theme::border_active(),
        )));
        lines.push(Line::from(Span::styled(
            t(&format!("help.{topic}.text")),
            theme::dim(),
        )));
        lines.push(Line::default());
    }

    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        inner,
    );
}
