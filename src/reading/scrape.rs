use scraper::{ElementRef, Html, Selector};

use crate::reading::document::{Listing, Unit};
use crate::reading::html::condense;

pub fn decode(bytes: &[u8], declared: Option<&str>) -> String {
    if let Some(name) = declared
        && let Some(encoding) = encoding_rs::Encoding::for_label(name.as_bytes())
    {
        return encoding.decode(bytes).0.into_owned();
    }

    if let Some(name) = sniff(bytes)
        && let Some(encoding) = encoding_rs::Encoding::for_label(name.as_bytes())
    {
        return encoding.decode(bytes).0.into_owned();
    }

    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => {
            let (japanese, _, wrong) = encoding_rs::SHIFT_JIS.decode(bytes);

            if wrong {
                encoding_rs::EUC_JP.decode(bytes).0.into_owned()
            } else {
                japanese.into_owned()
            }
        }
    }
}

pub fn sniff(bytes: &[u8]) -> Option<String> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_lowercase();
    let at = head.find("charset")?;
    let rest = &head[at + 7..];
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();

    let value: String = rest
        .trim_start_matches(['"', '\''])
        .chars()
        .take_while(|glyph| glyph.is_ascii_alphanumeric() || *glyph == '-' || *glyph == '_')
        .collect();

    (!value.is_empty()).then_some(value)
}

const BREAKS: [&str; 2] = ["br", "hr"];
const BLOCKS: [&str; 9] = ["p", "div", "h1", "h2", "h3", "h4", "h5", "h6", "li"];

fn tidy(raw: &str) -> String {
    raw.lines()
        .map(condense)
        .collect::<Vec<String>>()
        .join("\n")
}

fn ruby_aware(element: ElementRef) -> (String, String) {
    let mut plain = String::new();
    let mut reading = String::new();

    walk(element, &mut plain, &mut reading);

    (tidy(&plain), tidy(&reading))
}

fn walk(element: ElementRef, plain: &mut String, reading: &mut String) {
    if element.value().name() == "ruby" {
        let base: String = element
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|child| child.value().name() == "rb")
            .map(|child| child.text().collect::<String>())
            .collect();

        let over: String = element
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|child| child.value().name() == "rt")
            .map(|child| child.text().collect::<String>())
            .collect();

        let bare = if base.is_empty() {
            element
                .children()
                .filter_map(|node| node.value().as_text().map(|text| text.to_string()))
                .collect()
        } else {
            base
        };

        plain.push_str(&bare);
        reading.push_str(if over.is_empty() { &bare } else { &over });
        return;
    }

    for node in element.children() {
        if let Some(text) = node.value().as_text() {
            plain.push_str(text);
            reading.push_str(text);
        } else if let Some(child) = ElementRef::wrap(node) {
            let name = child.value().name();

            if matches!(name, "rp" | "script" | "style") {
                continue;
            }

            if BREAKS.contains(&name) {
                plain.push('\n');
                reading.push('\n');
            }

            walk(child, plain, reading);

            if BLOCKS.contains(&name) {
                plain.push('\n');
                reading.push('\n');
            }
        }
    }
}

pub fn absolute(href: &str, page: &str) -> Option<String> {
    if href.starts_with("http") {
        return Some(href.to_string());
    }

    if let Some(rest) = href.strip_prefix("//") {
        return Some(format!("https://{rest}"));
    }

    let (scheme_host, path) = page.split_once("://")?.1.split_once('/').map_or_else(
        || (page.to_string(), String::new()),
        |(host, rest)| (format!("https://{host}"), format!("/{rest}")),
    );

    if let Some(rooted) = href.strip_prefix('/') {
        return Some(format!("{scheme_host}/{rooted}"));
    }

    let mut parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    parts.pop();

    for step in href.split('/') {
        match step {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(step),
        }
    }

    Some(format!("{scheme_host}/{}", parts.join("/")))
}

pub fn links(source: &str, selector: &str, page: &str) -> Result<Vec<Listing>, String> {
    let document = Html::parse_document(source);
    let wanted = Selector::parse(selector).map_err(|error| error.to_string())?;

    Ok(document
        .select(&wanted)
        .filter_map(|element| {
            let href = element.value().attr("href")?;
            let (title, _) = ruby_aware(element);
            let title = title.replace('\n', " ");

            if title.trim().is_empty() {
                return None;
            }

            Some(Listing {
                reference: absolute(href, page)?,
                title,
                measure: None,
                snippet: None,
            })
        })
        .collect())
}

const PICTURE_ATTRIBUTES: [&str; 6] = [
    "src",
    "data-src",
    "data-original",
    "data-lazy-src",
    "data-url",
    "srcset",
];

pub fn images(source: &str, selector: &str, page: &str) -> Result<Vec<String>, String> {
    let document = Html::parse_document(source);
    let wanted = Selector::parse(selector).map_err(|error| error.to_string())?;

    Ok(document
        .select(&wanted)
        .filter_map(|element| {
            let value = element.value();
            let found = PICTURE_ATTRIBUTES
                .iter()
                .find_map(|name| value.attr(name).filter(|held| !held.trim().is_empty()))?;

            absolute(found.split(',').next()?.split_whitespace().next()?, page)
        })
        .collect())
}

pub fn first_link(source: &str, selector: &str, page: &str) -> Option<String> {
    let document = Html::parse_document(source);
    let wanted = Selector::parse(selector).ok()?;

    document
        .select(&wanted)
        .find_map(|element| absolute(element.value().attr("href")?, page))
}

pub fn select(source: &str, selector: &str) -> Option<String> {
    let document = Html::parse_document(source);
    let wanted = Selector::parse(selector).ok()?;

    document
        .select(&wanted)
        .next()
        .map(|element| ruby_aware(element).0)
        .filter(|found| !found.trim().is_empty())
}

fn heading_level(element: ElementRef) -> Option<u8> {
    element
        .value()
        .name()
        .strip_prefix('h')
        .and_then(|digit| digit.parse::<u8>().ok())
        .filter(|level| (1..=6).contains(level))
}

fn split(plain: &str, reading: &str) -> (Vec<Unit>, Vec<String>) {
    let voices: Vec<&str> = reading.lines().collect();
    let mut units = Vec::new();
    let mut readings = Vec::new();

    for (index, line) in plain.lines().enumerate() {
        let trimmed = line.trim();

        if trimmed.is_empty() {
            continue;
        }

        units.push(Unit::Text(trimmed.to_string()));
        readings.push(
            voices
                .get(index)
                .map(|voice| voice.trim().to_string())
                .unwrap_or_else(|| trimmed.to_string()),
        );
    }

    (units, readings)
}

pub fn units(source: &str, selector: &str) -> Result<(Vec<Unit>, Option<String>), String> {
    let document = Html::parse_document(source);
    let wanted = Selector::parse(selector).map_err(|error| error.to_string())?;

    let chosen: Vec<ElementRef> = document.select(&wanted).collect();

    if chosen.is_empty() {
        return Ok((Vec::new(), None));
    }

    let mut units = Vec::new();
    let mut readings = Vec::new();

    if chosen.len() == 1 && heading_level(chosen[0]).is_none() {
        let (plain, reading) = ruby_aware(chosen[0]);
        let (found, voices) = split(&plain, &reading);

        units = found;
        readings = voices;
    } else {
        for element in chosen {
            let (text, reading) = ruby_aware(element);
            let text = text.replace('\n', " ");

            if text.trim().is_empty() {
                continue;
            }

            match heading_level(element) {
                Some(level) => units.push(Unit::Heading { level, text }),
                None => {
                    units.push(Unit::Text(text));
                    readings.push(reading.replace('\n', " "));
                }
            }
        }
    }

    let reading = readings.join("\n");

    Ok((
        units,
        Some(reading).filter(|found| !found.trim().is_empty()),
    ))
}
