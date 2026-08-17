use reqwest::blocking::Client;

use crate::reading::declared;
use crate::reading::document::{Listing, Unit};
use crate::reading::local::Local;
use crate::reading::syosetu::Syosetu;
use crate::reading::wikipedia::Wikipedia;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub enum Auth {
    None,
    Login,
    Cookie,
}

#[derive(Clone, Copy)]
pub enum DocumentKind {
    Article,
    Book,
    Manga,
}

impl DocumentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DocumentKind::Article => "article",
            DocumentKind::Book => "book",
            DocumentKind::Manga => "manga",
        }
    }
}

pub struct Fetched {
    pub title: String,
    pub author: Option<String>,
    pub reading: Option<String>,
    pub url: Option<String>,
    pub lang: String,
    pub license: Option<String>,
    pub revision: Option<String>,
    pub units: Vec<Unit>,
}

pub fn named(source_id: &str) -> String {
    let key = format!("source.{source_id}.label");
    let found = crate::i18n::t(&key);

    if found == key {
        declared::label_of(source_id).unwrap_or_else(|| source_id.to_string())
    } else {
        found
    }
}

pub trait Source {
    fn id(&self) -> &str;

    fn label(&self) -> String {
        named(self.id())
    }

    fn description(&self) -> String {
        crate::i18n::t(&format!("source.{}.description", self.id()))
    }

    fn caveat(&self) -> String {
        crate::i18n::t(&format!("source.{}.caveat", self.id()))
    }

    fn kind(&self) -> DocumentKind;

    fn auth(&self) -> Auth {
        Auth::None
    }

    fn suggest(&self, limit: usize) -> Result<Vec<Listing>>;

    fn search(&self, query: &str, limit: usize) -> Result<Vec<Listing>>;

    fn fetch(&self, reference: &str) -> Result<Fetched>;

    fn lang(&self) -> String {
        "ja".to_string()
    }

    fn serial(&self) -> bool {
        false
    }

    fn chapters(&self, _reference: &str) -> Result<Vec<Listing>> {
        Ok(Vec::new())
    }

    fn pages(&self, _reference: &str, _chapter: &str) -> Result<Fetched> {
        Err("this source has no chapters".into())
    }
}

pub fn remote(client: Client) -> Vec<Box<dyn Source>> {
    vec![
        Box::new(Wikipedia::new(client.clone())),
        Box::new(Syosetu::new(client)),
    ]
}

pub fn sources(client: Client) -> Vec<Box<dyn Source>> {
    let mut found = remote(client.clone());

    found.push(Box::new(Local));
    found.extend(declared::declared(&client));
    found
}

pub fn find<'a>(sources: &'a [Box<dyn Source>], id: &str) -> Option<&'a dyn Source> {
    sources
        .iter()
        .map(|source| source.as_ref())
        .find(|source| source.id() == id)
}
