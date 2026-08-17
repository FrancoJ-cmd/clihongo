mod common;

use clihongo::reading::document::Unit;
use clihongo::reading::local;

fn shapes(units: &[Unit]) -> Vec<&str> {
    units
        .iter()
        .map(|unit| match unit {
            Unit::Heading { .. } => "heading",
            Unit::Text(_) => "text",
            Unit::Image(_) => "image",
        })
        .collect()
}

fn text(unit: &Unit) -> &str {
    match unit {
        Unit::Text(body) => body,
        Unit::Heading { text, .. } => text,
        Unit::Image(_) => "",
    }
}

#[test]
fn a_file_with_blank_lines_joins_each_block_into_one_paragraph() {
    let units = local::units("あさは あめでしたが、\nひるから はれました。\n\n海へ 行きました。\n");

    assert_eq!(shapes(&units), ["text", "text"]);
    assert_eq!(
        text(&units[0]),
        "あさは あめでしたが、ひるから はれました。",
        "japanese lines inside a block join without a space"
    );
}

#[test]
fn latin_lines_inside_a_block_join_with_a_space() {
    let units = local::units("the cat sat\non the mat\n\nthe end\n");

    assert_eq!(shapes(&units), ["text", "text"]);
    assert_eq!(text(&units[0]), "the cat sat on the mat");
}

#[test]
fn a_file_without_blank_lines_keeps_one_paragraph_per_line() {
    let units = local::units("一行目です。\n二行目です。\n三行目です。\n");

    assert_eq!(
        shapes(&units),
        ["text", "text", "text"],
        "with no blank lines each line stands alone rather than merging into a wall"
    );
    assert_eq!(text(&units[2]), "三行目です。");
}

#[test]
fn markdown_headings_become_heading_units_at_their_level() {
    let units = local::units("# 第一章\n\nむかしむかし。\n\n### こまかい みだし\n\nおわり。\n");

    assert_eq!(shapes(&units), ["heading", "text", "heading", "text"]);

    match &units[0] {
        Unit::Heading { level, text } => {
            assert_eq!(*level, 1);
            assert_eq!(text, "第一章");
        }
        _ => panic!("expected a heading"),
    }

    match &units[2] {
        Unit::Heading { level, .. } => assert_eq!(*level, 3),
        _ => panic!("expected a heading"),
    }
}

#[test]
fn a_lone_hash_is_not_a_heading() {
    let units = local::units("####### too many\n\n# \n");

    assert!(
        !shapes(&units).contains(&"heading"),
        "seven hashes is past the limit and a bare # has no text, so neither is a heading: {:?}",
        shapes(&units)
    );
}

#[test]
fn only_text_files_are_offered_and_the_language_is_guessed() {
    use std::path::Path;

    assert!(local::readable(Path::new("story.txt")));
    assert!(local::readable(Path::new("STORY.MD")));
    assert!(!local::readable(Path::new("story.pdf")));
    assert!(!local::readable(Path::new("story")));

    let root = std::env::temp_dir().join(format!("clihongo-read-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("staging");
    std::fs::write(root.join("jp.txt"), "むかしむかし。\n").expect("jp");
    std::fs::write(root.join("en.md"), "# Title\n\nOnce upon a time.\n").expect("en");
    std::fs::write(root.join("skip.pdf"), b"not text").expect("pdf");

    let found = local::documents_in(&root);
    assert_eq!(found.len(), 2, "only the readable files: {found:?}");

    let japanese = local::parse(&root.join("jp.txt")).expect("parse jp");
    assert_eq!(japanese.lang, "ja");
    assert_eq!(japanese.title, "jp", "the filename stem becomes the title");

    let english = local::parse(&root.join("en.md")).expect("parse en");
    assert_eq!(english.lang, "en");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_empty_file_is_refused_rather_than_stored_blank() {
    let root = std::env::temp_dir().join(format!("clihongo-blank-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("staging");
    std::fs::write(root.join("empty.txt"), "\n\n   \n").expect("write");

    assert!(local::parse(&root.join("empty.txt")).is_err());

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_windows_authored_file_loses_its_bom_and_carriage_returns() {
    let root = std::env::temp_dir().join(format!("clihongo-bom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("staging");
    std::fs::write(root.join("win.txt"), "\u{feff}一行目。\r\n\r\n二行目。\r\n").expect("write");

    let fetched = local::parse(&root.join("win.txt")).expect("parse");
    let bodies: Vec<&str> = fetched.units.iter().map(text).collect();

    assert_eq!(bodies, ["一行目。", "二行目。"]);
    assert!(
        !bodies
            .iter()
            .any(|body| body.contains('\r') || body.starts_with('\u{feff}')),
        "no stray carriage returns or byte order marks: {bodies:?}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_imported_document_lands_in_the_library_with_its_units() {
    use clihongo::reading::library;
    use clihongo::reading::local::Local;

    let conn = common::database();
    let root = std::env::temp_dir().join(format!("clihongo-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("staging");

    let path = root.join("chapter.md");
    std::fs::write(&path, "# 第一章\n\nむかしむかし。\n\nおわり。\n").expect("write");

    let fetched = local::parse(&path).expect("parse");
    let reference = path.to_string_lossy().to_string();
    let document_id = library::store(&conn, &Local, &reference, &fetched).expect("store");

    let row = library::document(&conn, document_id).expect("row");
    assert_eq!(row.title, "chapter");
    assert_eq!(row.kind, "book");

    let units = library::units(&conn, document_id).expect("units");
    assert_eq!(units.len(), 3);

    let again = library::store(&conn, &Local, &reference, &fetched).expect("store again");
    assert_eq!(
        again, document_id,
        "re-importing the same file updates it rather than duplicating"
    );

    let _ = std::fs::remove_dir_all(&root);
}
