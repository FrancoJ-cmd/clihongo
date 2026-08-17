use std::io;
use std::path::Path;

use reqwest::blocking::Client;
use rusqlite::Connection;

use crate::i18n::{t, tf, tn};
use crate::reading::declared::{self, Declared};
use crate::reading::discover;
use crate::reading::local;
use crate::reading::source::Source;
use crate::reading::{library, screen};
use crate::ui::picker;
use crate::utils::paths::sources_dir;

const SMOKE_LIMIT: usize = 3;
const SMOKE_TERM: &str = "日本";

pub enum Imported {
    Opened(i64),
    Several(usize),
    Nothing,
}

fn keep(conn: &Connection, source: &dyn Source, path: &Path) -> Result<i64, String> {
    let fetched = local::parse(path).map_err(|error| error.to_string())?;
    let reference = path.to_string_lossy().to_string();

    library::store(conn, source, &reference, &fetched).map_err(|error| error.to_string())
}

pub fn add_document(conn: &Connection, source: &dyn Source) -> io::Result<Imported> {
    let Some(chosen) = picker::choose(
        &t("picker.document_title"),
        picker::Want::Either(&local::READABLE),
        |path| !local::documents_in(path).is_empty(),
    )?
    else {
        return Ok(Imported::Nothing);
    };

    if chosen.is_file() {
        return match keep(conn, source, &chosen) {
            Ok(document_id) => Ok(Imported::Opened(document_id)),
            Err(reason) => {
                screen::announce(
                    &t("reading.import.title"),
                    vec![chosen.display().to_string(), reason],
                )?;
                Ok(Imported::Nothing)
            }
        };
    }

    let files = local::documents_in(&chosen);

    if files.is_empty() {
        screen::announce(
            &t("reading.import.title"),
            vec![
                chosen.display().to_string(),
                tf(
                    "reading.import.empty_folder",
                    &[("kinds", &local::READABLE.join(", "))],
                ),
            ],
        )?;
        return Ok(Imported::Nothing);
    }

    let mut kept = 0;
    let mut failures = Vec::new();

    for path in &files {
        match keep(conn, source, path) {
            Ok(_) => kept += 1,
            Err(reason) => failures.push(format!("{} — {reason}", path.display())),
        }
    }

    let mut lines = vec![tn("reading.import.kept", kept as i64, &[])];
    lines.extend(failures.into_iter().take(8));

    screen::announce(&t("reading.import.title"), lines)?;

    Ok(if kept > 0 {
        Imported::Several(kept)
    } else {
        Imported::Nothing
    })
}

fn smoke(source: &Declared) -> Result<usize, String> {
    let descriptor = source.describe();

    if descriptor.suggest.is_some() {
        return source
            .suggest(SMOKE_LIMIT)
            .map(|found| found.len())
            .map_err(|error| error.to_string());
    }

    source
        .search(SMOKE_TERM, SMOKE_LIMIT)
        .map(|found| found.len())
        .map_err(|error| error.to_string())
}

fn keep_descriptor(id: &str, body: &str) -> io::Result<()> {
    let Ok(directory) = sources_dir() else {
        return Ok(());
    };

    std::fs::create_dir_all(&directory)?;
    std::fs::write(directory.join(format!("{id}.toml")), body)
}

pub fn add_from_url(client: &Client) -> io::Result<Option<String>> {
    let Some(entered) = screen::ask_line(
        &t("reading.discover.title"),
        &t("reading.discover.hint"),
        "https://",
    )?
    else {
        return Ok(None);
    };

    let typed = entered.trim().to_string();

    if typed.is_empty() || typed == "https://" {
        return Ok(None);
    }

    screen::announce_busy(&t("reading.discover.title"), &t("reading.discover.working"))?;

    let found = match discover::probe(client, &typed) {
        Ok(found) => found,
        Err(tried) => {
            screen::announce(
                &t("reading.discover.title"),
                vec![
                    tf("reading.discover.nothing", &[("url", &typed)]),
                    tf("reading.discover.tried", &[("shapes", &tried.join(", "))]),
                    t("reading.discover.advice"),
                ],
            )?;
            return Ok(None);
        }
    };

    let staged = sources_dir()
        .map(|directory| directory.join(format!(".{}.probe", found.id)))
        .unwrap_or_else(|_| std::env::temp_dir().join("clihongo-probe.toml"));

    if let Some(parent) = staged.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&staged, &found.toml)?;

    let descriptor = match declared::read_descriptor(&staged) {
        Ok(descriptor) => descriptor,
        Err(reason) => {
            let _ = std::fs::remove_file(&staged);
            screen::announce(&t("reading.discover.title"), vec![found.shape, reason])?;
            return Ok(None);
        }
    };

    let _ = std::fs::remove_file(&staged);

    let serial = descriptor.chapters.is_some();
    let kind = t(&format!(
        "reading.kind.{}",
        if serial { "manga" } else { "article" }
    ));
    let probe = Declared::new(descriptor, client.clone());

    let count = match smoke(&probe) {
        Ok(count) if count > 0 => count,
        Ok(_) => {
            screen::announce(
                &t("reading.discover.title"),
                vec![found.shape, t("reading.source.smoke_empty")],
            )?;
            return Ok(None);
        }
        Err(reason) => {
            screen::announce(
                &t("reading.discover.title"),
                vec![found.shape, t("reading.source.smoke_failed"), reason],
            )?;
            return Ok(None);
        }
    };

    let keep = screen::approve(
        &t("reading.discover.title"),
        vec![
            tf("reading.discover.found", &[("shape", &found.shape)]),
            String::new(),
            tf(
                "reading.discover.summary",
                &[
                    ("label", &found.label),
                    ("kind", &kind),
                    ("count", &count.to_string()),
                ],
            ),
            String::new(),
        ],
        &t("reading.discover.keep"),
    )?;

    if !keep {
        return Ok(None);
    }

    keep_descriptor(&found.id, &found.toml)?;

    Ok(Some(found.label))
}

pub fn forget_source(source: &dyn Source) -> io::Result<bool> {
    let Ok(directory) = sources_dir() else {
        return Ok(false);
    };

    let path = directory.join(format!("{}.toml", source.id()));

    if !path.is_file() {
        screen::announce(
            &t("reading.source.title"),
            vec![tf("reading.source.built_in", &[("label", &source.label())])],
        )?;
        return Ok(false);
    }

    let gone = screen::approve(
        &t("reading.source.title"),
        vec![
            tf("reading.source.remove", &[("label", &source.label())]),
            String::new(),
            path.display().to_string(),
            String::new(),
        ],
        &t("reading.source.remove_hint"),
    )?;

    if !gone {
        return Ok(false);
    }

    std::fs::remove_file(&path)?;
    Ok(true)
}

pub fn add_source(client: &Client) -> io::Result<Option<String>> {
    let Some(chosen) = picker::choose(
        &t("picker.source_title"),
        picker::Want::File(&["toml"]),
        |_| false,
    )?
    else {
        return Ok(None);
    };

    let descriptor = match declared::read_descriptor(&chosen) {
        Ok(descriptor) => descriptor,
        Err(reason) => {
            screen::announce(
                &t("reading.source.title"),
                vec![chosen.display().to_string(), reason],
            )?;
            return Ok(None);
        }
    };

    let id = descriptor.id.clone();
    let label = descriptor.label.clone();
    let probe = Declared::new(descriptor, client.clone());

    let found = match smoke(&probe) {
        Ok(found) => found,
        Err(reason) => {
            screen::announce(
                &t("reading.source.title"),
                vec![t("reading.source.smoke_failed"), reason],
            )?;
            return Ok(None);
        }
    };

    if found == 0 {
        screen::announce(
            &t("reading.source.title"),
            vec![t("reading.source.smoke_empty")],
        )?;
        return Ok(None);
    }

    let Ok(directory) = sources_dir() else {
        return Ok(None);
    };

    std::fs::create_dir_all(&directory)?;
    std::fs::copy(&chosen, directory.join(format!("{id}.toml")))?;

    screen::announce(
        &t("reading.source.title"),
        vec![tf(
            "reading.source.added",
            &[("label", &label), ("count", &found.to_string())],
        )],
    )?;

    Ok(Some(label))
}
