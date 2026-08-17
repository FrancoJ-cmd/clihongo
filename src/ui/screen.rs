use std::io;
use std::sync::Mutex;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{DefaultTerminal, Frame};

static TERMINAL: Mutex<Option<DefaultTerminal>> = Mutex::new(None);

pub fn init() {
    if let Ok(mut slot) = TERMINAL.lock()
        && slot.is_none()
    {
        *slot = Some(ratatui::init());
    }
}

pub fn restore() {
    if let Ok(mut slot) = TERMINAL.lock()
        && slot.take().is_some()
    {
        ratatui::restore();
    }
}

pub fn draw(render: impl FnOnce(&mut Frame)) -> io::Result<()> {
    if let Ok(mut slot) = TERMINAL.lock()
        && let Some(terminal) = slot.as_mut()
    {
        terminal.draw(render)?;
    }

    Ok(())
}

pub fn key_settled(timeout: Duration) -> io::Result<Option<KeyCode>> {
    let Some(code) = key(timeout)? else {
        return Ok(None);
    };

    while event::poll(Duration::ZERO)? {
        let _ = event::read()?;
    }

    Ok(Some(code))
}

pub fn key(timeout: Duration) -> io::Result<Option<KeyCode>> {
    if event::poll(timeout)?
        && let Event::Key(pressed) = event::read()?
        && pressed.kind == KeyEventKind::Press
    {
        return Ok(Some(pressed.code));
    }

    Ok(None)
}
