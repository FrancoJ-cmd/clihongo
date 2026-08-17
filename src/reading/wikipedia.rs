use std::collections::HashMap;

use chrono::{Duration, Utc};
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use reqwest::blocking::Client;
use serde::Deserialize;

use crate::import::xml::expand_predefined;
use crate::reading::document::{Listing, Measure, Unit};
use crate::reading::html::condense;
use crate::reading::source::{self, DocumentKind, Fetched, Source};

pub const API: &str = "https://ja.wikipedia.org/w/api.php";
pub const PAGEVIEWS: &str =
    "https://wikimedia.org/api/rest_v1/metrics/pageviews/top/ja.wikipedia/all-access";
pub const LICENSE: &str = "CC BY-SA 4.0";
pub const LANG: &str = "ja";

const SUGGEST_DAYS: i64 = 7;

const PARAGRAPHS: [&[u8]; 5] = [b"p", b"li", b"dd", b"dt", b"blockquote"];
const DISCARDED: [&[u8]; 1] = [b"sup"];

const MAIN_PAGE: &str = "メインページ";
const NAMESPACES: [&str; 22] = [
    "特別",
    "ノート",
    "利用者",
    "利用者・トーク",
    "Wikipedia",
    "Wikipedia・トーク",
    "ファイル",
    "ファイル・トーク",
    "MediaWiki",
    "Template",
    "Template・トーク",
    "ヘルプ",
    "Help",
    "Category",
    "カテゴリ",
    "カテゴリ・トーク",
    "Portal",
    "プロジェクト",
    "Talk",
    "User",
    "File",
    "Module",
];

enum Open {
    Heading(u8),
    Paragraph,
}

fn heading_level(name: &[u8]) -> Option<u8> {
    match name {
        b"h2" => Some(2),
        b"h3" => Some(3),
        b"h4" => Some(4),
        b"h5" => Some(5),
        b"h6" => Some(6),
        _ => None,
    }
}

fn flush(units: &mut Vec<Unit>, open: &mut Option<Open>, text: &mut String) {
    let Some(kind) = open.take() else {
        text.clear();
        return;
    };

    let condensed = condense(text);
    text.clear();

    if condensed.is_empty() {
        return;
    }

    units.push(match kind {
        Open::Heading(level) => Unit::Heading {
            level,
            text: condensed,
        },
        Open::Paragraph => Unit::Text(condensed),
    });
}

#[derive(Deserialize)]
struct TopResponse {
    items: Vec<TopDay>,
}

#[derive(Deserialize)]
struct TopDay {
    articles: Vec<TopArticle>,
}

#[derive(Deserialize)]
struct TopArticle {
    article: String,
    views: i64,
}

#[derive(Deserialize)]
struct SearchResponse {
    query: SearchQuery,
}

#[derive(Deserialize)]
struct SearchQuery {
    search: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct SearchHit {
    title: String,
    wordcount: Option<i64>,
    snippet: Option<String>,
}

#[derive(Deserialize)]
struct ExtractResponse {
    query: ExtractQuery,
}

#[derive(Deserialize)]
struct ExtractQuery {
    pages: HashMap<String, ExtractPage>,
}

#[derive(Deserialize)]
struct ExtractPage {
    title: String,
    extract: Option<String>,
    canonicalurl: Option<String>,
    lastrevid: Option<i64>,
}

fn is_article(reference: &str) -> bool {
    if reference == MAIN_PAGE || reference == "-" {
        return false;
    }

    match reference.split_once(':') {
        Some((prefix, _)) => !NAMESPACES.contains(&prefix),
        None => true,
    }
}

fn readable(reference: &str) -> String {
    reference.replace('_', " ")
}

fn strip_markup(snippet: &str) -> String {
    let mut out = String::with_capacity(snippet.len());
    let mut inside_tag = false;
    let mut entity = String::new();

    for character in snippet.chars() {
        match character {
            '<' => inside_tag = true,
            '>' if inside_tag => inside_tag = false,
            _ if inside_tag => {}
            '&' => entity.push('&'),
            ';' if !entity.is_empty() => {
                let name = &entity[1..];

                if let Some(digits) = name.strip_prefix('#') {
                    let code = digits
                        .strip_prefix('x')
                        .or_else(|| digits.strip_prefix('X'))
                        .map(|hex| u32::from_str_radix(hex, 16))
                        .unwrap_or_else(|| digits.parse());

                    if let Some(decoded) = code.ok().and_then(char::from_u32) {
                        out.push(decoded);
                    }
                } else if let Some(decoded) = expand_predefined(name) {
                    out.push(decoded);
                } else if name == "nbsp" {
                    out.push(' ');
                }

                entity.clear();
            }
            _ if !entity.is_empty() => entity.push(character),
            _ => out.push(character),
        }
    }

    condense(&out)
}

fn is_kana(character: char) -> bool {
    ('\u{3040}'..='\u{309f}').contains(&character) || ('\u{30a0}'..='\u{30ff}').contains(&character)
}

pub fn reading_of(units: &[Unit]) -> Option<String> {
    let Unit::Text(opening) = units.first()? else {
        return None;
    };

    let inside = opening
        .split_once('\u{ff08}')
        .and_then(|(_, rest)| rest.split_once('\u{ff09}'))
        .map(|(inside, _)| inside)?;

    let kana: String = inside
        .chars()
        .filter(|character| is_kana(*character))
        .collect();

    (kana.chars().count() * 2 >= inside.chars().count() && !kana.is_empty()).then_some(kana)
}

pub struct Wikipedia {
    client: Client,
}

impl Wikipedia {
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

impl Source for Wikipedia {
    fn id(&self) -> &str {
        "wikipedia"
    }

    fn kind(&self) -> DocumentKind {
        DocumentKind::Article
    }

    fn suggest(&self, limit: usize) -> source::Result<Vec<Listing>> {
        let mut totals: HashMap<String, i64> = HashMap::new();

        for offset in 1..=SUGGEST_DAYS {
            let day = Utc::now().date_naive() - Duration::days(offset);
            let response = self
                .client
                .get(format!("{PAGEVIEWS}/{}", day.format("%Y/%m/%d")))
                .send()?;

            if !response.status().is_success() {
                continue;
            }

            for listing in parse_top(&response.text()?)? {
                if let Some(Measure::Views(views)) = listing.measure {
                    *totals.entry(listing.reference).or_default() += views;
                }
            }
        }

        let mut ranked: Vec<(String, i64)> = totals.into_iter().collect();
        ranked.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        ranked.truncate(limit);

        Ok(ranked
            .into_iter()
            .map(|(reference, views)| Listing {
                title: readable(&reference),
                reference,
                measure: Some(Measure::Views(views)),
                snippet: None,
            })
            .collect())
    }

    fn search(&self, query: &str, limit: usize) -> source::Result<Vec<Listing>> {
        let limit = limit.to_string();
        let json = self
            .client
            .get(API)
            .query(&[
                ("action", "query"),
                ("list", "search"),
                ("format", "json"),
                ("srprop", "size|wordcount|snippet"),
                ("srsearch", query),
                ("srlimit", &limit),
            ])
            .send()?
            .error_for_status()?
            .text()?;

        Ok(parse_search(&json)?)
    }

    fn fetch(&self, reference: &str) -> source::Result<Fetched> {
        let json = self
            .client
            .get(API)
            .query(&[
                ("action", "query"),
                ("prop", "extracts|info"),
                ("inprop", "url"),
                ("format", "json"),
                ("titles", reference),
            ])
            .send()?
            .error_for_status()?
            .text()?;

        let response: ExtractResponse = serde_json::from_str(&json)?;
        let page = response
            .query
            .pages
            .into_values()
            .next()
            .ok_or("wikipedia returned no page")?;
        let extract = page.extract.ok_or("wikipedia page has no extract")?;
        let units = parse_extract(&extract)?;

        Ok(Fetched {
            title: page.title,
            author: None,
            reading: reading_of(&units),
            url: page.canonicalurl,
            lang: LANG.to_string(),
            license: Some(LICENSE.to_string()),
            revision: page.lastrevid.map(|revision| revision.to_string()),
            units,
        })
    }
}

pub fn parse_top(json: &str) -> Result<Vec<Listing>, serde_json::Error> {
    let response: TopResponse = serde_json::from_str(json)?;

    Ok(response
        .items
        .into_iter()
        .flat_map(|day| day.articles)
        .filter(|article| is_article(&article.article))
        .map(|article| Listing {
            title: readable(&article.article),
            reference: article.article,
            measure: Some(Measure::Views(article.views)),
            snippet: None,
        })
        .collect())
}

pub fn parse_search(json: &str) -> Result<Vec<Listing>, serde_json::Error> {
    let response: SearchResponse = serde_json::from_str(json)?;

    Ok(response
        .query
        .search
        .into_iter()
        .filter(|hit| is_article(&hit.title))
        .map(|hit| Listing {
            reference: hit.title.clone(),
            title: hit.title,
            measure: hit.wordcount.map(Measure::Words),
            snippet: hit
                .snippet
                .as_deref()
                .map(strip_markup)
                .filter(|snippet| !snippet.is_empty()),
        })
        .collect())
}

pub fn parse_extract(html: &str) -> Result<Vec<Unit>, Box<dyn std::error::Error>> {
    let mut reader = Reader::from_str(html);
    reader.config_mut().check_end_names = false;

    let mut units = Vec::new();
    let mut open: Option<Open> = None;
    let mut text = String::new();
    let mut discarding = 0usize;

    loop {
        match reader.read_event()? {
            Event::Start(e) => {
                let name = e.name();
                let name = name.as_ref();

                if DISCARDED.contains(&name) {
                    discarding += 1;
                } else if let Some(level) = heading_level(name) {
                    flush(&mut units, &mut open, &mut text);
                    open = Some(Open::Heading(level));
                } else if PARAGRAPHS.contains(&name) {
                    flush(&mut units, &mut open, &mut text);
                    open = Some(Open::Paragraph);
                } else if name == b"br" {
                    text.push(' ');
                }
            }
            Event::End(e) => {
                let name = e.name();
                let name = name.as_ref();

                if DISCARDED.contains(&name) {
                    discarding = discarding.saturating_sub(1);
                } else if heading_level(name).is_some() || PARAGRAPHS.contains(&name) {
                    flush(&mut units, &mut open, &mut text);
                }
            }
            Event::Text(e) if discarding == 0 => text.push_str(&e.decode()?),
            Event::GeneralRef(e) if discarding == 0 => {
                let name = e.decode()?;

                if let Some(character) = e.resolve_char_ref()? {
                    text.push(character);
                } else if let Some(character) = expand_predefined(&name) {
                    text.push(character);
                } else if name == "nbsp" {
                    text.push(' ');
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }

    flush(&mut units, &mut open, &mut text);

    Ok(units)
}
