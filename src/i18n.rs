use std::collections::HashMap;
use std::sync::RwLock;

use crate::utils::paths::translations_dir;

pub const FALLBACK_LANGUAGE: &str = "en";

const EMBEDDED: &[(&str, &str)] = &[(FALLBACK_LANGUAGE, include_str!("../i18n/en.toml"))];

struct Catalog {
    entries: HashMap<String, String>,
    fallback: HashMap<String, String>,
}

static CATALOG: RwLock<Option<Catalog>> = RwLock::new(None);

fn flatten(table: &toml::Table, prefix: &str, entries: &mut HashMap<String, String>) {
    for (key, value) in table {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };

        match value {
            toml::Value::String(text) => {
                entries.insert(path, text.clone());
            }
            toml::Value::Table(nested) => flatten(nested, &path, entries),
            _ => {}
        }
    }
}

fn parse(source: &str) -> HashMap<String, String> {
    let mut entries = HashMap::new();
    if let Ok(table) = source.parse::<toml::Table>() {
        flatten(&table, "", &mut entries);
    }
    entries
}

fn embedded(language: &str) -> Option<&'static str> {
    EMBEDDED
        .iter()
        .find(|(name, _)| *name == language)
        .map(|(_, source)| *source)
}

fn from_disk(language: &str) -> Option<String> {
    let path = translations_dir().ok()?.join(format!("{language}.toml"));

    Some(portable(std::fs::read_to_string(path).ok()?))
}

pub fn portable(source: String) -> String {
    let trimmed = source.strip_prefix('\u{feff}').unwrap_or(&source);

    if trimmed.contains('\r') {
        return trimmed.replace("\r\n", "\n").replace('\r', "\n");
    }

    if trimmed.len() == source.len() {
        return source;
    }

    trimmed.to_string()
}

fn catalog_for(language: &str) -> HashMap<String, String> {
    if let Some(source) = from_disk(language) {
        let entries = parse(&source);
        if !entries.is_empty() {
            return entries;
        }
    }

    embedded(language).map(parse).unwrap_or_default()
}

pub fn available() -> Vec<String> {
    let mut languages: Vec<String> = EMBEDDED
        .iter()
        .map(|(name, _)| (*name).to_string())
        .collect();

    if let Ok(directory) = translations_dir()
        && let Ok(files) = std::fs::read_dir(directory)
    {
        for file in files.flatten() {
            let path = file.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "toml")
                && let Some(name) = path.file_stem().and_then(|stem| stem.to_str())
                && !languages.iter().any(|known| known == name)
            {
                languages.push(name.to_string());
            }
        }
    }

    languages.sort();
    languages
}

pub fn load(language: &str) {
    let catalog = Catalog {
        entries: catalog_for(language),
        fallback: catalog_for(FALLBACK_LANGUAGE),
    };

    if let Ok(mut slot) = CATALOG.write() {
        *slot = Some(catalog);
    }
}

fn lookup(key: &str) -> Option<String> {
    let slot = CATALOG.read().ok()?;
    let catalog = slot.as_ref()?;

    catalog
        .entries
        .get(key)
        .or_else(|| catalog.fallback.get(key))
        .cloned()
}

fn fill(template: &str, args: &[(&str, &str)]) -> String {
    let mut text = template.to_string();
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

pub fn t(key: &str) -> String {
    lookup(key).unwrap_or_else(|| key.to_string())
}

pub fn tf(key: &str, args: &[(&str, &str)]) -> String {
    fill(&t(key), args)
}

pub fn tn(key: &str, count: i64, args: &[(&str, &str)]) -> String {
    let form = if count == 1 { "one" } else { "other" };
    let counted = count.to_string();

    let mut all = vec![("count", counted.as_str())];
    all.extend_from_slice(args);

    tf(&format!("{key}.{form}"), &all)
}
