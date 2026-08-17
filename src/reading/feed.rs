use quick_xml::events::Event;
use quick_xml::reader::Reader;

use crate::reading::document::Listing;
use crate::reading::html::condense;

#[derive(Default)]
pub struct Entry {
    pub title: String,
    pub link: String,
    pub summary: String,
    pub body: String,
}

impl Entry {
    fn usable(&self) -> bool {
        !self.title.trim().is_empty() && !self.link.trim().is_empty()
    }

    pub fn text(&self) -> &str {
        if self.body.trim().is_empty() {
            &self.summary
        } else {
            &self.body
        }
    }

    pub fn listing(&self) -> Listing {
        Listing {
            reference: self.link.clone(),
            title: tidy(&self.title),
            measure: None,
            snippet: Some(tidy(&self.summary)).filter(|found| !found.is_empty()),
        }
    }
}

pub fn tidy(raw: &str) -> String {
    condense(&crate::reading::html::unescape(&strip(raw)))
}

pub fn strip(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut inside = false;

    for glyph in raw.chars() {
        match glyph {
            '<' => inside = true,
            '>' => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(glyph),
            _ => {}
        }
    }

    out
}

pub fn parse(source: &str) -> Vec<Entry> {
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);

    let mut entries: Vec<Entry> = Vec::new();
    let mut current: Option<Entry> = None;
    let mut field = String::new();
    let mut buffer = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => {
                let name = local(tag.name().as_ref());

                match name.as_str() {
                    "item" | "entry" => current = Some(Entry::default()),
                    _ if current.is_some() => {
                        take_href(current.as_mut(), &tag, &name);
                        field = name;
                        buffer.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(tag)) => {
                let name = local(tag.name().as_ref());
                take_href(current.as_mut(), &tag, &name);
            }
            Ok(Event::Text(text)) => {
                if current.is_some() && !field.is_empty() {
                    buffer.push_str(&text.decode().unwrap_or_default());
                }
            }
            Ok(Event::CData(data)) => {
                if current.is_some() && !field.is_empty() {
                    buffer.push_str(&String::from_utf8_lossy(&data));
                }
            }
            Ok(Event::End(tag)) => {
                let name = local(tag.name().as_ref());

                if name == "item" || name == "entry" {
                    if let Some(entry) = current.take()
                        && entry.usable()
                    {
                        entries.push(entry);
                    }
                    field.clear();
                    continue;
                }

                if let Some(entry) = current.as_mut()
                    && name == field
                {
                    let value = buffer.trim().to_string();

                    match name.as_str() {
                        "title" if entry.title.is_empty() => entry.title = value,
                        "link" | "id" | "guid" if entry.link.is_empty() => entry.link = value,
                        "description" | "summary" if entry.summary.is_empty() => {
                            entry.summary = value;
                        }
                        "encoded" | "content" if entry.body.is_empty() => entry.body = value,
                        _ => {}
                    }

                    buffer.clear();
                    field.clear();
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    entries
}

fn take_href(entry: Option<&mut Entry>, tag: &quick_xml::events::BytesStart, name: &str) {
    if name != "link" {
        return;
    }

    let Some(entry) = entry else {
        return;
    };

    let alternate = attribute(tag, b"rel")
        .map(|rel| rel.eq_ignore_ascii_case("alternate"))
        .unwrap_or(true);

    if alternate
        && entry.link.is_empty()
        && let Some(href) = attribute(tag, b"href")
    {
        entry.link = href;
    }
}

fn local(raw: &[u8]) -> String {
    let name = String::from_utf8_lossy(raw);

    name.rsplit(':')
        .next()
        .unwrap_or(&name)
        .to_ascii_lowercase()
}

fn attribute(tag: &quick_xml::events::BytesStart, wanted: &[u8]) -> Option<String> {
    tag.attributes().flatten().find_map(|found| {
        (found.key.as_ref() == wanted).then(|| String::from_utf8_lossy(&found.value).to_string())
    })
}
