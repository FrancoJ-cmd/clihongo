use std::path::{Path, PathBuf};

use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::Value;

use crate::i18n::{portable, tf};
use crate::reading::document::{Listing, Measure, Unit};
use crate::reading::feed;
use crate::reading::images;
use crate::reading::local;
use crate::reading::scrape;
use crate::reading::source::{DocumentKind, Fetched, Result, Source};
use crate::utils::paths::sources_dir;

const DELIVERED: &str = ".delivered";

const SHIPPED: [(&str, &str); 10] = [
    (
        "aozora.toml",
        include_str!("../../assets/sources/aozora.toml"),
    ),
    (
        "peppercarrot.toml",
        include_str!("../../assets/sources/peppercarrot.toml"),
    ),
    (
        "ja-wikisource.toml",
        include_str!("../../assets/sources/ja-wikisource.toml"),
    ),
    (
        "ja-wikibooks.toml",
        include_str!("../../assets/sources/ja-wikibooks.toml"),
    ),
    (
        "ja-wikivoyage.toml",
        include_str!("../../assets/sources/ja-wikivoyage.toml"),
    ),
    (
        "ja-wikinews.toml",
        include_str!("../../assets/sources/ja-wikinews.toml"),
    ),
    (
        "wikipedia-example.toml.example",
        include_str!("../../assets/sources/wikipedia-example.toml.example"),
    ),
    (
        "asura.toml.example",
        include_str!("../../assets/sources/asura.toml.example"),
    ),
    (
        "rawkuma.toml.example",
        include_str!("../../assets/sources/rawkuma.toml.example"),
    ),
    ("README.md", include_str!("../../assets/sources/README.md")),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Descriptor {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default = "japanese")]
    pub lang: String,
    pub description: Option<String>,
    pub caveat: Option<String>,
    pub suggest: Option<Query>,
    pub search: Option<Query>,
    pub feed: Option<Feed>,
    pub fetch: Option<Fetch>,
    pub scrape: Option<Scrape>,
    pub index: Option<Index>,
    pub chapters: Option<Chapters>,
    pub pages: Option<Pages>,
    pub referer: Option<String>,
    pub auth: Option<toml::Value>,
}

fn japanese() -> String {
    "ja".to_string()
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Article,
    Book,
    Manga,
}

impl Kind {
    fn document(self) -> DocumentKind {
        match self {
            Kind::Article => DocumentKind::Article,
            Kind::Book => DocumentKind::Book,
            Kind::Manga => DocumentKind::Manga,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub url: String,
    pub items: String,
    pub reference: String,
    pub title: String,
    pub snippet: Option<String>,
    pub words: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feed {
    pub url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scrape {
    pub url: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub body: String,
    pub follow: Option<String>,
    pub charset: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    pub url: String,
    pub items: String,
    pub charset: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chapters {
    pub url: String,
    pub items: Option<String>,
    pub reference: Option<String>,
    pub links: Option<String>,
    pub title: Option<String>,
    pub number: Option<String>,
    pub charset: Option<String>,
    #[serde(default)]
    pub newest_first: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pages {
    pub url: String,
    pub items: Option<String>,
    pub image: Option<String>,
    pub images: Option<String>,
    pub title: Option<String>,
    pub charset: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fetch {
    pub url: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub body: Option<String>,
    pub paragraphs: Option<String>,
    pub license: Option<String>,
}

pub struct Declared {
    descriptor: Descriptor,
    client: Client,
}

fn encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());

    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }

    encoded
}

const ADDRESSES: [&str; 2] = ["reference", "chapter"];

pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut url = template.to_string();

    for (name, value) in values {
        let held = if ADDRESSES.contains(name) && value.starts_with("http") {
            (*value).to_string()
        } else {
            encode(value)
        };

        url = url.replace(&format!("{{{name}}}"), &held);
    }

    url
}

fn pick<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut at = value;

    for step in path.split('.') {
        if step.is_empty() {
            continue;
        }

        at = match step.parse::<usize>() {
            Ok(index) => at.get(index)?,
            Err(_) if step == "*" => match at {
                Value::Object(fields) => fields.values().next()?,
                Value::Array(items) => items.first()?,
                _ => return None,
            },
            Err(_) => at.get(step)?,
        };
    }

    Some(at)
}

pub fn tidy_title(raw: &str) -> String {
    crate::reading::html::condense(&crate::reading::html::unescape(&feed::strip(raw)))
}

fn marked_up(body: &str) -> bool {
    [
        "<p", "<div", "<br", "<h1", "<h2", "<h3", "<span", "<article",
    ]
    .iter()
    .any(|tag| body.contains(tag))
}

pub fn readable(body: &str) -> Vec<Unit> {
    if marked_up(body)
        && let Ok((units, _)) = scrape::units(body, "body")
        && !units.is_empty()
    {
        return units;
    }

    local::units(&crate::reading::html::unescape(body))
}

fn text(value: &Value, path: &str) -> Option<String> {
    match pick(value, path)? {
        Value::String(found) => Some(found.clone()),
        Value::Number(found) => Some(found.to_string()),
        _ => None,
    }
}

impl Declared {
    pub fn new(descriptor: Descriptor, client: Client) -> Self {
        Self { descriptor, client }
    }

    pub fn describe(&self) -> &Descriptor {
        &self.descriptor
    }

    fn entries(&self) -> Result<Vec<feed::Entry>> {
        let Some(feed) = &self.descriptor.feed else {
            return Ok(Vec::new());
        };

        let mut request = self.client.get(&feed.url);

        if let Some(referer) = &self.descriptor.referer {
            request = request.header(reqwest::header::REFERER, referer);
        }

        let source = request.send()?.error_for_status()?.text()?;
        Ok(feed::parse(&source))
    }

    fn page(&self, url: &str, charset: Option<&str>) -> Result<String> {
        let mut request = self.client.get(url);

        if let Some(referer) = &self.descriptor.referer {
            request = request.header(reqwest::header::REFERER, referer);
        }

        let response = request.send()?.error_for_status()?;
        let from_header = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| scrape::sniff(value.as_bytes()));

        let bytes = response.bytes()?;
        let declared = charset.map(str::to_string).or(from_header);

        Ok(scrape::decode(&bytes, declared.as_deref()))
    }

    fn listed(&self, index: &Index, query: Option<&str>, limit: usize) -> Result<Vec<Listing>> {
        let url = match query {
            Some(needle) => fill(&index.url, &[("query", needle)]),
            None => fill(&index.url, &[]),
        };

        let source = self.page(&url, index.charset.as_deref())?;
        let mut found = scrape::links(&source, &index.items, &url)?;

        if let Some(needle) = query {
            let wanted = needle.to_lowercase();
            found.retain(|listing| listing.title.to_lowercase().contains(&wanted));
        }

        found.truncate(limit);
        Ok(found)
    }

    fn scraped(&self, scrape_at: &Scrape, reference: &str) -> Result<Fetched> {
        let mut url = if reference.starts_with("http") {
            reference.to_string()
        } else {
            fill(&scrape_at.url, &[("reference", reference)])
        };

        let mut source = self.page(&url, scrape_at.charset.as_deref())?;

        if let Some(selector) = &scrape_at.follow
            && scrape::units(&source, &scrape_at.body)
                .map(|(units, _)| units.is_empty())
                .unwrap_or(true)
            && let Some(onward) = scrape::first_link(&source, selector, &url)
        {
            url = onward;
            source = self.page(&url, scrape_at.charset.as_deref())?;
        }

        let scrape = scrape_at;
        let (units, reading) = scrape::units(&source, &scrape.body)?;

        if units.is_empty() {
            return Err(format!("\"{}\" matched nothing on that page", scrape.body).into());
        }

        Ok(Fetched {
            title: scrape
                .title
                .as_deref()
                .and_then(|selector| crate::reading::scrape::select(&source, selector))
                .unwrap_or_else(|| reference.to_string()),
            author: scrape
                .author
                .as_deref()
                .and_then(|selector| crate::reading::scrape::select(&source, selector)),
            reading,
            url: Some(url),
            lang: self.descriptor.lang.clone(),
            license: None,
            revision: None,
            units,
        })
    }

    fn picture_links(&self, pages: &Pages, url: &str) -> Result<(Vec<String>, Option<String>)> {
        if let Some(selector) = &pages.images {
            let markup = self.page(url, pages.charset.as_deref())?;
            let found = scrape::images(&markup, selector, url)?;
            let named = pages
                .title
                .as_deref()
                .and_then(|wanted| scrape::select(&markup, wanted))
                .map(|raw| tidy_title(&raw))
                .filter(|raw| !raw.is_empty());

            return Ok((found, named));
        }

        let payload = self.body(url)?;
        let listed = pages.items.as_deref().unwrap_or_default();

        let Some(Value::Array(items)) = pick(&payload, listed) else {
            return Err(format!("\"{listed}\" is not a list in the response").into());
        };

        let found = items
            .iter()
            .filter_map(|item| match &pages.image {
                Some(path) => text(item, path),
                None => item.as_str().map(str::to_string),
            })
            .collect();

        Ok((found, None))
    }

    fn download_pages(
        &self,
        links: &[String],
        reference: &str,
        chapter: &str,
    ) -> Result<Vec<Unit>> {
        let folder = images::chapter_dir(&self.descriptor.id, reference, chapter)?;
        let referer = self.descriptor.referer.as_deref();
        let mut units = Vec::with_capacity(links.len());

        for (index, link) in links.iter().enumerate() {
            units.push(Unit::Image(images::store(
                &self.client,
                link,
                referer,
                &folder,
                index,
            )?));
        }

        Ok(units)
    }

    fn body(&self, url: &str) -> Result<Value> {
        let mut request = self.client.get(url);

        if let Some(referer) = &self.descriptor.referer {
            request = request.header(reqwest::header::REFERER, referer);
        }

        let response = request.send()?.error_for_status()?.text()?;

        Ok(serde_json::from_str(&response)?)
    }

    fn listings(&self, query: &Query, url: &str, limit: usize) -> Result<Vec<Listing>> {
        let payload = self.body(url)?;

        let Some(Value::Array(items)) = pick(&payload, &query.items) else {
            return Err(format!("\"{}\" is not a list in the response", query.items).into());
        };

        Ok(items
            .iter()
            .take(limit)
            .filter_map(|item| {
                Some(Listing {
                    reference: text(item, &query.reference)?,
                    title: tidy_title(&text(item, &query.title)?),
                    measure: query
                        .words
                        .as_deref()
                        .and_then(|path| pick(item, path))
                        .and_then(Value::as_i64)
                        .map(Measure::Words),
                    snippet: query
                        .snippet
                        .as_deref()
                        .and_then(|path| text(item, path))
                        .map(|found| tidy_title(&found))
                        .filter(|found| !found.is_empty()),
                })
            })
            .collect())
    }
}

impl Source for Declared {
    fn id(&self) -> &str {
        &self.descriptor.id
    }

    fn label(&self) -> String {
        self.descriptor.label.clone()
    }

    fn description(&self) -> String {
        self.descriptor
            .description
            .clone()
            .unwrap_or_else(|| crate::i18n::t("reading.declared.description"))
    }

    fn caveat(&self) -> String {
        self.descriptor
            .caveat
            .clone()
            .unwrap_or_else(|| crate::i18n::t("reading.declared.caveat"))
    }

    fn kind(&self) -> DocumentKind {
        self.descriptor.kind.document()
    }

    fn suggest(&self, limit: usize) -> Result<Vec<Listing>> {
        if self.descriptor.feed.is_some() {
            let entries = self.entries()?;
            return Ok(entries
                .iter()
                .take(limit)
                .map(feed::Entry::listing)
                .collect());
        }

        if let Some(index) = &self.descriptor.index {
            return self.listed(index, None, limit);
        }

        let Some(query) = &self.descriptor.suggest else {
            return Ok(Vec::new());
        };

        let url = fill(&query.url, &[("limit", &limit.to_string())]);
        self.listings(query, &url, limit)
    }

    fn search(&self, needle: &str, limit: usize) -> Result<Vec<Listing>> {
        if self.descriptor.feed.is_some() {
            let wanted = needle.to_lowercase();
            let entries = self.entries()?;

            return Ok(entries
                .iter()
                .filter(|entry| {
                    entry.title.to_lowercase().contains(&wanted)
                        || entry.summary.to_lowercase().contains(&wanted)
                })
                .take(limit)
                .map(feed::Entry::listing)
                .collect());
        }

        if let Some(index) = &self.descriptor.index {
            return self.listed(index, Some(needle), limit);
        }

        let Some(query) = &self.descriptor.search else {
            return Ok(Vec::new());
        };

        let url = fill(
            &query.url,
            &[("query", needle), ("limit", &limit.to_string())],
        );
        self.listings(query, &url, limit)
    }

    fn lang(&self) -> String {
        self.descriptor.lang.clone()
    }

    fn serial(&self) -> bool {
        self.descriptor.chapters.is_some()
    }

    fn chapters(&self, reference: &str) -> Result<Vec<Listing>> {
        let Some(chapters) = &self.descriptor.chapters else {
            return Ok(Vec::new());
        };

        let url = fill(&chapters.url, &[("reference", reference)]);

        if let Some(selector) = &chapters.links {
            let markup = self.page(&url, chapters.charset.as_deref())?;
            let mut found = scrape::links(&markup, selector, &url)?;

            if chapters.newest_first {
                found.reverse();
            }

            return Ok(found);
        }

        let payload = self.body(&url)?;
        let listed = chapters.items.as_deref().unwrap_or_default();

        let Some(Value::Array(items)) = pick(&payload, listed) else {
            return Err(format!("\"{listed}\" is not a list in the response").into());
        };

        let per_item = chapters.reference.as_deref().unwrap_or_default();

        let mut found: Vec<Listing> = items
            .iter()
            .filter_map(|item| {
                let reference = text(item, per_item)?;
                let number = chapters.number.as_deref().and_then(|path| text(item, path));

                let title = chapters
                    .title
                    .as_deref()
                    .and_then(|path| text(item, path))
                    .map(|raw| tidy_title(&raw))
                    .filter(|found| !found.trim().is_empty())
                    .or_else(|| {
                        number
                            .clone()
                            .map(|number| tf("reading.chapter.numbered", &[("number", &number)]))
                    })
                    .unwrap_or_else(|| reference.clone());

                Some(Listing {
                    reference,
                    title,
                    measure: None,
                    snippet: None,
                })
            })
            .collect();

        if chapters.newest_first {
            found.reverse();
        }

        Ok(found)
    }

    fn pages(&self, reference: &str, chapter: &str) -> Result<Fetched> {
        let Some(pages) = &self.descriptor.pages else {
            return Err("this descriptor has no [pages] block".into());
        };

        let url = fill(
            &pages.url,
            &[("reference", reference), ("chapter", chapter)],
        );

        let (links, scraped) = self.picture_links(pages, &url)?;

        if links.is_empty() {
            return Err("that chapter came back with no pages".into());
        }

        let units = self.download_pages(&links, reference, chapter)?;

        Ok(Fetched {
            title: scraped.unwrap_or_else(|| chapter.to_string()),
            author: None,
            reading: None,
            url: Some(url),
            lang: self.descriptor.lang.clone(),
            license: None,
            revision: None,
            units,
        })
    }

    fn fetch(&self, reference: &str) -> Result<Fetched> {
        if self.descriptor.feed.is_some() {
            let entries = self.entries()?;
            let Some(entry) = entries.iter().find(|entry| entry.link == reference) else {
                return Err("that item is no longer in the feed".into());
            };

            let units = local::units(&feed::strip(entry.text()));

            if units.is_empty() {
                return Err("that item carried no text".into());
            }

            return Ok(Fetched {
                title: crate::reading::html::condense(&entry.title),
                author: None,
                reading: None,
                url: Some(entry.link.clone()),
                lang: self.descriptor.lang.clone(),
                license: None,
                revision: None,
                units,
            });
        }

        if let Some(scrape) = &self.descriptor.scrape {
            return self.scraped(scrape, reference);
        }

        if let Some(pages) = &self.descriptor.pages
            && self.descriptor.chapters.is_none()
        {
            let url = fill(
                &pages.url,
                &[("reference", reference), ("chapter", reference)],
            );
            let (links, scraped) = self.picture_links(pages, &url)?;

            if links.is_empty() {
                return Err("that came back with no pages".into());
            }

            let units = self.download_pages(&links, reference, "pages")?;

            return Ok(Fetched {
                title: scraped.unwrap_or_else(|| reference.to_string()),
                author: None,
                reading: None,
                url: Some(url),
                lang: self.descriptor.lang.clone(),
                license: None,
                revision: None,
                units,
            });
        }

        let Some(fetch) = &self.descriptor.fetch else {
            return Err("this descriptor has no [fetch] block".into());
        };
        let url = fill(&fetch.url, &[("reference", reference)]);
        let payload = self.body(&url)?;

        let units = match (&fetch.paragraphs, &fetch.body) {
            (Some(path), _) => match pick(&payload, path) {
                Some(Value::Array(lines)) => lines
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|line| !line.trim().is_empty())
                    .map(|line| Unit::Text(line.trim().to_string()))
                    .collect(),
                _ => return Err(format!("\"{path}\" is not a list of paragraphs").into()),
            },
            (None, Some(path)) => match text(&payload, path) {
                Some(body) => readable(&body),
                None => return Err(format!("\"{path}\" holds no text").into()),
            },
            (None, None) => return Err("the descriptor says nothing about the body".into()),
        };

        if units.is_empty() {
            return Err("that document came back empty".into());
        }

        Ok(Fetched {
            title: fetch
                .title
                .as_deref()
                .and_then(|path| text(&payload, path))
                .map(|found| tidy_title(&found))
                .filter(|found| !found.is_empty())
                .unwrap_or_else(|| reference.to_string()),
            author: fetch
                .author
                .as_deref()
                .and_then(|path| text(&payload, path)),
            reading: None,
            url: Some(url),
            lang: self.descriptor.lang.clone(),
            license: fetch
                .license
                .as_deref()
                .and_then(|path| text(&payload, path)),
            revision: None,
            units,
        })
    }
}

pub fn read_descriptor(path: &Path) -> std::result::Result<Descriptor, String> {
    let raw = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let descriptor: Descriptor =
        toml::from_str(&portable(raw)).map_err(|error| error.message().to_string())?;

    if descriptor.id.trim().is_empty() {
        return Err("id is empty".to_string());
    }

    if descriptor.auth.is_some() {
        return Err(
            "this descriptor needs a login, and declared sources cannot sign in yet".to_string(),
        );
    }

    if descriptor.feed.is_some() {
        if descriptor.suggest.is_some() || descriptor.search.is_some() || descriptor.fetch.is_some()
        {
            return Err(
                "[feed] stands on its own — it cannot be mixed with the JSON blocks".to_string(),
            );
        }

        return Ok(descriptor);
    }

    if let Some(chapters) = &descriptor.chapters
        && chapters.links.is_none()
        && (chapters.items.is_none() || chapters.reference.is_none())
    {
        return Err(
            "[chapters] needs either `links` (a CSS selector) or `items` + `reference` (JSON paths)"
                .to_string(),
        );
    }

    if let Some(pages) = &descriptor.pages
        && pages.images.is_none()
        && pages.items.is_none()
    {
        return Err(
            "[pages] needs either `images` (a CSS selector) or `items` (a JSON path)".to_string(),
        );
    }

    if descriptor.index.is_some() {
        if descriptor.scrape.is_none() && descriptor.pages.is_none() {
            return Err(
                "[index] needs a [scrape] block to read its links with, or [pages] for a comic"
                    .to_string(),
            );
        }

        return Ok(descriptor);
    }

    if descriptor.suggest.is_none() && descriptor.search.is_none() {
        return Err("a source needs at least a [suggest] or a [search] block".to_string());
    }

    match (&descriptor.chapters, &descriptor.pages) {
        (Some(_), None) => {
            return Err("[chapters] needs a [pages] block to read them with".to_string());
        }
        (None, None) if descriptor.fetch.is_none() && descriptor.scrape.is_none() => {
            return Err(
                "a source needs a [fetch] or [scrape] block, or [chapters] + [pages]".to_string(),
            );
        }
        _ => {}
    }

    Ok(descriptor)
}

pub fn install_shipped() -> std::io::Result<()> {
    let Ok(root) = sources_dir() else {
        return Ok(());
    };

    deliver(&root, &SHIPPED)
}

pub fn deliver(root: &Path, shipped: &[(&str, &str)]) -> std::io::Result<()> {
    std::fs::create_dir_all(root)?;

    let ledger = root.join(DELIVERED);
    let recorded = std::fs::read_to_string(&ledger).unwrap_or_default();
    let mut delivered: Vec<&str> = recorded
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();

    let mut arrived = false;

    for (name, contents) in shipped {
        if delivered.contains(name) {
            continue;
        }

        let path = root.join(name);
        if !path.exists() {
            std::fs::write(path, contents)?;
        }

        delivered.push(name);
        arrived = true;
    }

    if arrived {
        std::fs::write(&ledger, delivered.join("\n") + "\n")?;
    }

    Ok(())
}

pub fn descriptors() -> Vec<PathBuf> {
    let Ok(directory) = sources_dir() else {
        return Vec::new();
    };

    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };

    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension == "toml")
        })
        .collect();

    found.sort();
    found
}

pub fn label_of(source_id: &str) -> Option<String> {
    let path = sources_dir().ok()?.join(format!("{source_id}.toml"));

    read_descriptor(&path)
        .ok()
        .map(|descriptor| descriptor.label)
}

pub fn declared(client: &Client) -> Vec<Box<dyn Source>> {
    descriptors()
        .iter()
        .filter_map(|path| read_descriptor(path).ok())
        .map(|descriptor| Box::new(Declared::new(descriptor, client.clone())) as Box<dyn Source>)
        .collect()
}
