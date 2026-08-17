use std::path::{Path, PathBuf};

use unicode_width::UnicodeWidthChar;

use crate::i18n::portable;
use crate::reading::document::{Listing, Unit};
use crate::reading::source::{DocumentKind, Fetched, Result, Source};

pub const ID: &str = "local";
pub const READABLE: [&str; 4] = ["txt", "text", "md", "markdown"];
pub const MAX_IN_FOLDER: usize = 200;

pub struct Local;

fn heading(line: &str) -> Option<(u8, String)> {
    let hashes = line.chars().take_while(|glyph| *glyph == '#').count();

    if !(1..=6).contains(&hashes) {
        return None;
    }

    let text = line[hashes..].trim();
    if text.is_empty() {
        return None;
    }

    Some((hashes as u8, text.to_string()))
}

fn joined(carried: &str, line: &str) -> String {
    if carried.is_empty() {
        return line.to_string();
    }

    let wide = carried
        .chars()
        .next_back()
        .is_some_and(|last| UnicodeWidthChar::width(last).unwrap_or(1) >= 2);

    if wide {
        format!("{carried}{line}")
    } else {
        format!("{carried} {line}")
    }
}

pub fn units(body: &str) -> Vec<Unit> {
    let separated = body.lines().any(|line| line.trim().is_empty());
    let mut found = Vec::new();
    let mut carried = String::new();

    let flush = |carried: &mut String, found: &mut Vec<Unit>| {
        if !carried.trim().is_empty() {
            found.push(Unit::Text(std::mem::take(carried)));
        } else {
            carried.clear();
        }
    };

    for line in body.lines() {
        let line = line.trim();

        if line.is_empty() {
            flush(&mut carried, &mut found);
            continue;
        }

        if let Some((level, text)) = heading(line) {
            flush(&mut carried, &mut found);
            found.push(Unit::Heading { level, text });
            continue;
        }

        if separated {
            carried = joined(&carried, line);
        } else {
            found.push(Unit::Text(line.to_string()));
        }
    }

    flush(&mut carried, &mut found);
    found
}

fn japanese(body: &str) -> bool {
    body.chars().any(|glyph| {
        matches!(glyph,
            '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff66}'..='\u{ff9d}')
    })
}

pub fn readable(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .is_some_and(|extension| READABLE.contains(&extension.as_str()))
}

pub fn documents_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };

    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && readable(path))
        .collect();

    found.sort();
    found.truncate(MAX_IN_FOLDER);
    found
}

pub fn parse(path: &Path) -> Result<Fetched> {
    let raw = std::fs::read(path)?;

    let body = match String::from_utf8(raw) {
        Ok(text) => portable(text),
        Err(_) => return Err("that file is not UTF-8 text".into()),
    };

    let units = units(&body);

    if units.is_empty() {
        return Err("that file holds no readable text".into());
    }

    let title = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("untitled")
        .to_string();

    Ok(Fetched {
        title,
        author: None,
        reading: None,
        url: None,
        lang: if japanese(&body) { "ja" } else { "en" }.to_string(),
        license: None,
        revision: None,
        units,
    })
}

impl Source for Local {
    fn id(&self) -> &str {
        ID
    }

    fn kind(&self) -> DocumentKind {
        DocumentKind::Book
    }

    fn suggest(&self, _limit: usize) -> Result<Vec<Listing>> {
        Ok(Vec::new())
    }

    fn search(&self, _query: &str, _limit: usize) -> Result<Vec<Listing>> {
        Ok(Vec::new())
    }

    fn fetch(&self, reference: &str) -> Result<Fetched> {
        parse(Path::new(reference))
    }
}
