use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, Timelike};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock before unix epoch")
        .as_secs() as i64
}

pub fn start_of_today() -> i64 {
    let now = Local::now();
    now.timestamp() - now.num_seconds_from_midnight() as i64
}
