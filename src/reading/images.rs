use std::path::{Path, PathBuf};

use reqwest::blocking::Client;

use crate::reading::source::Result;
use crate::utils::paths::images_dir;

pub const KNOWN: [&str; 5] = ["webp", "jpg", "jpeg", "png", "gif"];
pub const MAX_BYTES: u64 = 24 * 1024 * 1024;

pub fn slug(value: &str) -> String {
    let mut cleaned: String = value
        .chars()
        .map(|glyph| match glyph {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' => glyph,
            _ => '-',
        })
        .collect();

    while cleaned.contains("--") {
        cleaned = cleaned.replace("--", "-");
    }

    let trimmed = cleaned.trim_matches('-');
    let short: String = trimmed.chars().take(64).collect();

    if short.is_empty() {
        "unnamed".to_string()
    } else {
        short
    }
}

fn extension(url: &str) -> String {
    let stem = url.split(['?', '#']).next().unwrap_or(url);

    stem.rsplit('.')
        .next()
        .map(|found| found.to_ascii_lowercase())
        .filter(|found| KNOWN.contains(&found.as_str()))
        .unwrap_or_else(|| "img".to_string())
}

pub fn chapter_dir(source_id: &str, reference: &str, chapter: &str) -> Result<PathBuf> {
    Ok(images_dir()?
        .join(slug(source_id))
        .join(slug(reference))
        .join(slug(chapter)))
}

pub fn decodable(path: &Path) -> bool {
    image::ImageReader::open(path)
        .ok()
        .and_then(|reader| reader.with_guessed_format().ok())
        .and_then(|reader| reader.into_dimensions().ok())
        .is_some()
}

pub fn store(
    client: &Client,
    url: &str,
    referer: Option<&str>,
    into: &Path,
    index: usize,
) -> Result<PathBuf> {
    let path = into.join(format!("{index:04}.{}", extension(url)));

    if path.is_file() && decodable(&path) {
        return Ok(path);
    }

    std::fs::create_dir_all(into)?;

    let mut request = client.get(url);
    if let Some(referer) = referer {
        request = request.header(reqwest::header::REFERER, referer);
    }

    let response = request.send()?.error_for_status()?;

    if response.content_length().is_some_and(|len| len > MAX_BYTES) {
        return Err(format!("page {index} is larger than the {MAX_BYTES} byte limit").into());
    }

    let bytes = response.bytes()?;

    if bytes.len() as u64 > MAX_BYTES {
        return Err(format!("page {index} is larger than the {MAX_BYTES} byte limit").into());
    }

    let staging = into.join(format!("{index:04}.part"));
    std::fs::write(&staging, &bytes)?;

    if !decodable(&staging) {
        let _ = std::fs::remove_file(&staging);
        return Err(format!("page {index} did not come back as a readable image").into());
    }

    std::fs::rename(&staging, &path)?;
    Ok(path)
}

pub fn forget(source_id: &str, reference: &str) -> std::io::Result<()> {
    let Ok(root) = images_dir() else {
        return Ok(());
    };

    let folder = root.join(slug(source_id)).join(slug(reference));

    if folder.is_dir() {
        std::fs::remove_dir_all(folder)?;
    }

    Ok(())
}
