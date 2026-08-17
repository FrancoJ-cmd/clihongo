mod common;

use rusqlite::params;

use clihongo::reading::document::Unit;
use clihongo::reading::library;
use clihongo::reading::notes::{self, NoteKind};
use clihongo::reading::source::{DocumentKind, Fetched, Source};

struct Fake;

impl Source for Fake {
    fn id(&self) -> &str {
        "fake"
    }

    fn kind(&self) -> DocumentKind {
        DocumentKind::Article
    }

    fn suggest(
        &self,
        _limit: usize,
    ) -> clihongo::reading::source::Result<Vec<clihongo::reading::document::Listing>> {
        Ok(Vec::new())
    }

    fn search(
        &self,
        _query: &str,
        _limit: usize,
    ) -> clihongo::reading::source::Result<Vec<clihongo::reading::document::Listing>> {
        Ok(Vec::new())
    }

    fn fetch(&self, _reference: &str) -> clihongo::reading::source::Result<Fetched> {
        Ok(document(&["山と川", "日本語", "東京の町"]))
    }
}

fn document(paragraphs: &[&str]) -> Fetched {
    Fetched {
        title: "テスト".to_string(),
        author: None,
        reading: Some("てすと".to_string()),
        url: Some("https://example.test/doc".to_string()),
        lang: "ja".to_string(),
        license: Some("CC BY-SA 4.0".to_string()),
        revision: Some("1".to_string()),
        units: paragraphs
            .iter()
            .map(|text| Unit::Text(text.to_string()))
            .collect(),
    }
}

#[test]
fn storing_twice_updates_the_same_document() {
    let conn = common::database();
    let source = Fake;

    let first = library::store(&conn, &source, "doc", &document(&["ひとつ"])).unwrap();
    let second = library::store(&conn, &source, "doc", &document(&["ひとつ", "ふたつ"])).unwrap();

    assert_eq!(first, second);
    assert_eq!(library::document(&conn, first).unwrap().units, 2);
    assert_eq!(library::find(&conn, "fake", "doc").unwrap(), Some(first));
}

#[test]
fn refetching_keeps_unit_ids_so_notes_survive() {
    let conn = common::database();
    let source = Fake;
    let id = library::store(&conn, &source, "doc", &document(&["ひとつ", "ふたつ"])).unwrap();

    let second_unit = library::units(&conn, id).unwrap()[1].id;
    notes::add(
        &conn,
        id,
        second_unit,
        None,
        None,
        Some("grammar"),
        Some("note"),
    )
    .unwrap();

    library::store(&conn, &source, "doc", &document(&["ひとつ", "ふたつ！"])).unwrap();

    let units = library::units(&conn, id).unwrap();
    assert_eq!(units[1].id, second_unit);
    assert_eq!(notes::for_document(&conn, id).unwrap().len(), 1);

    match &units[1].unit {
        Unit::Text(text) => assert_eq!(text, "ふたつ！"),
        _ => panic!("expected text"),
    }
}

#[test]
fn refetching_refuses_to_delete_an_annotated_paragraph() {
    let conn = common::database();
    let source = Fake;
    let id = library::store(&conn, &source, "doc", &document(&["ひとつ", "ふたつ"])).unwrap();

    let last = library::units(&conn, id).unwrap()[1].id;
    notes::add(&conn, id, last, None, None, None, None).unwrap();

    let shrunk = library::store(&conn, &source, "doc", &document(&["ひとつ"]));

    assert!(shrunk.is_err());
    assert_eq!(library::document(&conn, id).unwrap().units, 2);
    assert_eq!(notes::for_document(&conn, id).unwrap().len(), 1);
}

#[test]
fn note_kinds_are_derived_from_the_row() {
    let conn = common::database();
    let id = library::store(&conn, &Fake, "doc", &document(&["ひとつ"])).unwrap();
    let unit = library::units(&conn, id).unwrap()[0].id;

    notes::add(&conn, id, unit, None, None, None, None).unwrap();
    notes::add(&conn, id, unit, Some((0, 2)), Some("ひと"), None, None).unwrap();
    notes::add(&conn, id, unit, None, None, Some("grammar"), Some("text")).unwrap();

    let kinds: Vec<NoteKind> = notes::for_unit(&conn, unit)
        .unwrap()
        .iter()
        .map(|note| note.kind())
        .collect();

    assert!(kinds.contains(&NoteKind::Bookmark));
    assert!(kinds.contains(&NoteKind::Highlight));
    assert!(kinds.contains(&NoteKind::Note));
    assert_eq!(
        notes::labels(&conn, id).unwrap(),
        vec![("grammar".to_string(), 1)]
    );
}

#[test]
fn notes_are_ordered_by_paragraph() {
    let conn = common::database();
    let id = library::store(
        &conn,
        &Fake,
        "doc",
        &document(&["ひとつ", "ふたつ", "みっつ"]),
    )
    .unwrap();
    let units = library::units(&conn, id).unwrap();

    notes::add(&conn, id, units[2].id, None, None, None, None).unwrap();
    notes::add(&conn, id, units[0].id, None, None, None, None).unwrap();

    let positions: Vec<i64> = notes::for_document(&conn, id)
        .unwrap()
        .iter()
        .map(|note| note.position)
        .collect();

    assert_eq!(positions, vec![0, 2]);
}

#[test]
fn half_a_character_range_is_rejected_by_the_schema() {
    let conn = common::database();
    let id = library::store(&conn, &Fake, "doc", &document(&["ひとつ"])).unwrap();
    let unit = library::units(&conn, id).unwrap()[0].id;

    let broken = conn.execute(
        "INSERT INTO document_notes (document_id, unit_id, char_start, created_at, updated_at)
         VALUES (?1, ?2, 0, 0, 0)",
        params![id, unit],
    );

    assert!(broken.is_err());
}

#[test]
fn coverage_counts_distinct_kanji_the_learner_has_met() {
    let conn = common::database();
    let id = library::store(&conn, &Fake, "doc", &document(&["山と川", "山の日"])).unwrap();

    let yama = common::seed_kanji(&conn, "山", Some(1));
    common::seed_kanji(&conn, "川", Some(1));
    common::seed_kanji(&conn, "日", Some(1));

    assert_eq!(library::coverage(&conn, id).unwrap(), 0.0);

    common::learn_kanji(&conn, yama);

    let share = library::coverage(&conn, id).unwrap();
    assert!((share - 1.0 / 3.0).abs() < 1e-9, "got {share}");
}

#[test]
fn coverage_of_a_document_without_kanji_is_complete() {
    let conn = common::database();
    let id = library::store(&conn, &Fake, "doc", &document(&["ひらがなだけ"])).unwrap();

    assert_eq!(library::coverage(&conn, id).unwrap(), 1.0);
}

#[test]
fn removing_a_document_takes_its_units_and_notes() {
    let conn = common::database();
    let id = library::store(&conn, &Fake, "doc", &document(&["ひとつ"])).unwrap();
    let unit = library::units(&conn, id).unwrap()[0].id;
    notes::add(&conn, id, unit, None, None, None, None).unwrap();

    library::remove(&conn, id).unwrap();

    assert_eq!(library::find(&conn, "fake", "doc").unwrap(), None);
    assert!(library::units(&conn, id).unwrap().is_empty());
    assert!(library::recent(&conn, 10).unwrap().is_empty());
}
