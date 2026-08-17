use std::path::PathBuf;

pub enum Unit {
    Heading { level: u8, text: String },
    Text(String),
    Image(PathBuf),
}

pub enum Measure {
    Views(i64),
    Words(i64),
    Chars(i64),
    Chapters(i64),
}

pub struct Listing {
    pub reference: String,
    pub title: String,
    pub measure: Option<Measure>,
    pub snippet: Option<String>,
}
