use std::sync::Arc;

use crate::ui::progress::{Tracker, register};

pub fn bytes_bar(total: Option<u64>, label: &str) -> Arc<Tracker> {
    register(label, total.unwrap_or(0))
}

pub fn items_bar(total: u64, label: &str) -> Arc<Tracker> {
    register(label, total)
}

pub fn spinner(label: &str) -> Arc<Tracker> {
    register(label, 0)
}
