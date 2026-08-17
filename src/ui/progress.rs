use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::i18n::t;
use crate::ui::{logo, theme, widgets};

const BAR_WIDTH: usize = 34;

pub struct Tracker {
    label: String,
    position: AtomicU64,
    total: AtomicU64,
    done: AtomicBool,
}

impl Tracker {
    fn new(label: &str, total: u64) -> Self {
        Self {
            label: label.to_string(),
            position: AtomicU64::new(0),
            total: AtomicU64::new(total),
            done: AtomicBool::new(false),
        }
    }

    pub fn set_total(&self, total: u64) {
        self.total.store(total, Ordering::Relaxed);
    }

    pub fn set_position(&self, position: u64) {
        self.position.store(position, Ordering::Relaxed);
    }

    pub fn advance(&self, amount: u64) {
        self.position.fetch_add(amount, Ordering::Relaxed);
    }

    pub fn finish(&self) {
        self.done.store(true, Ordering::Relaxed);
    }

    pub fn is_done(&self) -> bool {
        self.done.load(Ordering::Relaxed)
    }

    pub fn wrap<R: Read>(&self, reader: R) -> Tracked<'_, R> {
        Tracked {
            inner: reader,
            tracker: self,
        }
    }

    fn ratio(&self) -> Option<f64> {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return None;
        }

        Some((self.position.load(Ordering::Relaxed) as f64 / total as f64).clamp(0.0, 1.0))
    }

    fn share(&self) -> f64 {
        if self.is_done() {
            1.0
        } else {
            self.ratio().unwrap_or(0.0)
        }
    }
}

pub struct Tracked<'a, R> {
    inner: R,
    tracker: &'a Tracker,
}

impl<R: Read> Read for Tracked<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        self.tracker.advance(read as u64);

        Ok(read)
    }
}

static REGISTRY: Mutex<Vec<Arc<Tracker>>> = Mutex::new(Vec::new());

pub fn register(label: &str, total: u64) -> Arc<Tracker> {
    let tracker = Arc::new(Tracker::new(label, total));

    if let Ok(mut registry) = REGISTRY.lock() {
        registry.push(Arc::clone(&tracker));
    }

    tracker
}

pub fn snapshot() -> Vec<Arc<Tracker>> {
    REGISTRY
        .lock()
        .map(|registry| registry.clone())
        .unwrap_or_default()
}

pub fn clear() {
    if let Ok(mut registry) = REGISTRY.lock() {
        registry.clear();
    }
}

fn state(tracker: &Tracker) -> widgets::StepState {
    if tracker.is_done() {
        widgets::StepState::Done
    } else if tracker.share() > 0.0 {
        widgets::StepState::Active
    } else {
        widgets::StepState::Waiting
    }
}

fn overall(trackers: &[Arc<Tracker>]) -> f64 {
    if trackers.is_empty() {
        return 0.0;
    }

    trackers.iter().map(|tracker| tracker.share()).sum::<f64>() / trackers.len() as f64
}

pub fn draw(frame: &mut Frame, trackers: &[Arc<Tracker>], phase: usize) {
    let area = widgets::panel_area(frame.area());
    let panel = widgets::frame(&t("bootstrap.title"));
    let inner = panel.inner(area);
    frame.render_widget(panel, area);

    let size = logo::size_for(inner.width);

    let [mark, _gap, caption, bar, steps] = Layout::vertical([
        Constraint::Length(size.torii_height),
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .areas(inner);

    frame.render_widget(
        Paragraph::new(logo::torii(size)),
        widgets::centered(mark, size.torii_width, size.torii_height),
    );

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("  {}", t("bootstrap.caption")),
            theme::dim(),
        ))),
        caption,
    );

    let ratio = overall(trackers);
    let mut spans = vec![Span::styled("  ", theme::panel())];
    spans.extend(widgets::shimmer_bar(BAR_WIDTH, ratio, phase).spans);
    spans.push(Span::styled(
        format!("  {:.0}%", ratio * 100.0),
        theme::dim(),
    ));

    frame.render_widget(Paragraph::new(Line::from(spans)), bar);

    let lines: Vec<Line> = trackers
        .iter()
        .map(|tracker| widgets::step(&tracker.label, state(tracker)))
        .collect();

    frame.render_widget(Paragraph::new(lines), steps);
}
