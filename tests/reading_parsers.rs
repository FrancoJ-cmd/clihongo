mod common;

use clihongo::reading::document::{Measure, Unit};
use clihongo::reading::syosetu;
use clihongo::reading::wikipedia;

fn text_of(unit: &Unit) -> &str {
    match unit {
        Unit::Heading { text, .. } | Unit::Text(text) => text,
        Unit::Image(_) => "",
    }
}

#[test]
fn extract_becomes_headings_and_paragraphs() {
    let units = wikipedia::parse_extract(&common::fixture("wikipedia-extract.html")).unwrap();

    assert!(units.len() > 20);
    assert!(matches!(units.first(), Some(Unit::Text(_))));
    assert!(units.iter().any(|unit| matches!(
        unit,
        Unit::Heading { level, text } if *level == 2 && text == "概要"
    )));
}

#[test]
fn extract_carries_no_markup_through() {
    let units = wikipedia::parse_extract(&common::fixture("wikipedia-extract-tokyo.html")).unwrap();

    for unit in &units {
        let text = text_of(unit);

        assert!(!text.contains('<'), "tag survived: {text}");
        assert!(!text.contains("&amp;"), "entity survived: {text}");
        assert!(!text.contains('\u{a0}'), "nbsp survived: {text}");
        assert!(!text.contains("  "), "double space survived: {text}");
        assert_eq!(text.trim(), text, "untrimmed: {text}");
    }
}

#[test]
fn top_drops_namespaces_but_keeps_colons_in_titles() {
    let listings = wikipedia::parse_top(&common::fixture("wikipedia-top.json")).unwrap();

    assert!(
        !listings
            .iter()
            .any(|listing| listing.title == "メインページ")
    );
    assert!(
        !listings
            .iter()
            .any(|listing| listing.reference.starts_with("特別:"))
    );
    assert!(
        listings
            .iter()
            .any(|listing| listing.title.contains("スパイダーマン:")),
        "a real title containing a colon was dropped"
    );
    assert!(matches!(listings[0].measure, Some(Measure::Views(_))));
}

#[test]
fn top_titles_lose_underscores_but_references_keep_them() {
    let listings = wikipedia::parse_top(&common::fixture("wikipedia-top.json")).unwrap();
    let underscored = listings
        .iter()
        .find(|listing| listing.reference.contains('_'))
        .expect("a reference with an underscore");

    assert!(!underscored.title.contains('_'));
    assert_eq!(underscored.title, underscored.reference.replace('_', " "));
}

#[test]
fn search_strips_snippet_markup() {
    let listings = wikipedia::parse_search(&common::fixture("wikipedia-search.json")).unwrap();

    assert!(!listings.is_empty());

    for listing in &listings {
        let snippet = listing.snippet.as_deref().unwrap_or_default();

        assert!(!snippet.contains("<span"), "markup survived: {snippet}");
        assert!(!snippet.contains("&gt;"), "entity survived: {snippet}");
    }

    assert!(matches!(listings[0].measure, Some(Measure::Words(_))));
}

#[test]
fn reading_comes_from_the_opening_parenthesis() {
    let units = wikipedia::parse_extract(&common::fixture("wikipedia-extract.html")).unwrap();

    assert_eq!(wikipedia::reading_of(&units).as_deref(), Some("やまのひ"));
}

#[test]
fn reading_is_refused_when_the_parenthesis_is_not_kana() {
    let units = vec![Unit::Text("アニメ（英: animation）は".to_string())];

    assert_eq!(wikipedia::reading_of(&units), None);
}

#[test]
fn chapter_keeps_base_text_and_drops_furigana() {
    let (title, units) = syosetu::parse_chapter(&common::fixture("syosetu-chapter.html")).unwrap();

    assert_eq!(
        title.as_deref(),
        Some("とんでもスキルで異世界放浪メシ - 第一話 勇者召喚に巻き込まれた")
    );
    assert!(units.len() > 30);

    let body: String = units.iter().map(text_of).collect();

    assert!(body.contains("向田剛志"), "ruby base text was lost");
    assert!(
        !body.contains("むこうだつよし"),
        "furigana leaked into the body"
    );
}
