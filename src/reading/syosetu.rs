use std::thread;
use std::time::Duration;

use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use reqwest::blocking::Client;
use serde::Deserialize;

use crate::reading::document::{Listing, Measure, Unit};
use crate::reading::html::{condense, push_reference};
use crate::reading::source::{self, DocumentKind, Fetched, Source};

pub const API: &str = "https://api.syosetu.com/novelapi/api/";
pub const NCODE: &str = "https://ncode.syosetu.com";
pub const LANG: &str = "ja";

const SYNOPSIS: usize = 160;
const CRAWL_DELAY: Duration = Duration::from_secs(1);

#[derive(Deserialize)]
struct Entry {
    ncode: Option<String>,
    title: Option<String>,
    story: Option<String>,
    length: Option<i64>,
    general_all_no: Option<i64>,
}

fn listings(json: &str) -> Result<Vec<Listing>, serde_json::Error> {
    let entries: Vec<Entry> = serde_json::from_str(json)?;

    Ok(entries
        .into_iter()
        .filter_map(|entry| {
            let ncode = entry.ncode?;
            let title = entry.title?;

            let measure = match entry.general_all_no {
                Some(chapters) if chapters > 1 => Some(Measure::Chapters(chapters)),
                _ => entry.length.map(Measure::Chars),
            };

            Some(Listing {
                reference: ncode.to_lowercase(),
                title,
                measure,
                snippet: entry
                    .story
                    .map(|story| condense(&story).chars().take(SYNOPSIS).collect::<String>()),
            })
        })
        .collect())
}

enum Capture {
    Page,
    Chapter,
    Line,
}

fn attribute(tag: &BytesStart, name: &[u8]) -> Option<String> {
    tag.attributes()
        .flatten()
        .find(|attribute| attribute.key.as_ref() == name)
        .and_then(|attribute| String::from_utf8(attribute.value.to_vec()).ok())
}

fn capture_of(tag: &BytesStart) -> Option<Capture> {
    match tag.name().as_ref() {
        b"title" => Some(Capture::Page),
        b"h1" => attribute(tag, b"class")
            .filter(|class| class.contains("p-novel__title"))
            .map(|_| Capture::Chapter),
        b"p" => attribute(tag, b"id")
            .filter(|id| id.starts_with('L'))
            .map(|_| Capture::Line),
        _ => None,
    }
}

pub fn parse_chapter(
    html: &str,
) -> Result<(Option<String>, Vec<Unit>), Box<dyn std::error::Error>> {
    let mut reader = Reader::from_str(html);
    reader.config_mut().check_end_names = false;

    let mut page_title = None;
    let mut chapter_title = None;
    let mut units = Vec::new();
    let mut capture: Option<Capture> = None;
    let mut text = String::new();
    let mut discarding = 0usize;

    loop {
        match reader.read_event()? {
            Event::Start(tag) => match tag.name().as_ref() {
                b"rt" | b"rp" => discarding += 1,
                b"br" => text.push(' '),
                _ => {
                    if let Some(found) = capture_of(&tag) {
                        text.clear();
                        capture = Some(found);
                    }
                }
            },
            Event::Empty(tag) if tag.name().as_ref() == b"br" => text.push(' '),
            Event::End(tag) => match tag.name().as_ref() {
                b"rt" | b"rp" => discarding = discarding.saturating_sub(1),
                b"title" | b"h1" | b"p" => {
                    let condensed = condense(&text);
                    text.clear();

                    match capture.take() {
                        Some(_) if condensed.is_empty() => {}
                        Some(Capture::Page) => page_title = Some(condensed),
                        Some(Capture::Chapter) => chapter_title = Some(condensed),
                        Some(Capture::Line) => units.push(Unit::Text(condensed)),
                        None => {}
                    }
                }
                _ => {}
            },
            Event::Text(event) if discarding == 0 && capture.is_some() => {
                text.push_str(&event.decode()?)
            }
            Event::GeneralRef(event) if discarding == 0 && capture.is_some() => {
                push_reference(&mut text, &event.decode()?, event.resolve_char_ref()?)
            }
            Event::Eof => break,
            _ => {}
        }
    }

    Ok((page_title.or(chapter_title), units))
}

pub struct Syosetu {
    client: Client,
}

impl Syosetu {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    fn listings(
        &self,
        order: &str,
        query: Option<&str>,
        limit: usize,
    ) -> source::Result<Vec<Listing>> {
        let limit = limit.clamp(1, 500).to_string();
        let mut request =
            self.client
                .get(API)
                .query(&[("out", "json"), ("order", order), ("lim", &limit)]);

        if let Some(query) = query {
            request = request.query(&[("word", query)]);
        }

        let json = request.send()?.error_for_status()?.text()?;

        Ok(listings(&json)?)
    }
}

impl Source for Syosetu {
    fn id(&self) -> &str {
        "syosetu"
    }

    fn kind(&self) -> DocumentKind {
        DocumentKind::Book
    }

    fn suggest(&self, limit: usize) -> source::Result<Vec<Listing>> {
        self.listings("weekly", None, limit)
    }

    fn search(&self, query: &str, limit: usize) -> source::Result<Vec<Listing>> {
        self.listings("hyoka", Some(query), limit)
    }

    fn fetch(&self, reference: &str) -> source::Result<Fetched> {
        let reference = reference.trim_matches('/');
        let mut url = format!("{NCODE}/{reference}/");
        let html = self.client.get(&url).send()?.error_for_status()?.text()?;
        let (mut title, mut units) = parse_chapter(&html)?;

        if units.is_empty() && !reference.contains('/') {
            thread::sleep(CRAWL_DELAY);
            url = format!("{NCODE}/{reference}/1/");
            let html = self.client.get(&url).send()?.error_for_status()?.text()?;
            (title, units) = parse_chapter(&html)?;
        }

        if units.is_empty() {
            return Err(format!("{reference} has no readable text").into());
        }

        Ok(Fetched {
            title: title.unwrap_or_else(|| reference.to_string()),
            author: None,
            reading: None,
            url: Some(url),
            lang: LANG.to_string(),
            license: None,
            revision: None,
            units,
        })
    }
}
