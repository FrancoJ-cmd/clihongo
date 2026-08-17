mod common;

use clihongo::dictionary::lookup::{self, Hit};
use clihongo::dictionary::segment;

fn seed_words(conn: &rusqlite::Connection) {
    let cat = common::seed_word(conn, 1, Some(1647));
    common::seed_word_form(conn, cat, Some("猫"), "ねこ");
    common::seed_gloss(conn, cat, "cat");

    let bridge = common::seed_word(conn, 2, Some(3242));
    common::seed_word_form(conn, bridge, Some("橋"), "はし");
    common::seed_gloss(conn, bridge, "bridge");

    let chopsticks = common::seed_word(conn, 3, Some(1328));
    common::seed_word_form(conn, chopsticks, Some("箸"), "はし");
    common::seed_gloss(conn, chopsticks, "chopsticks");

    let unranked = common::seed_word(conn, 4, None);
    common::seed_word_form(conn, unranked, Some("端"), "はし");
    common::seed_gloss(conn, unranked, "edge");
}

#[test]
fn a_word_is_found_by_its_kanji_and_by_its_reading() {
    let conn = common::database();
    seed_words(&conn);

    let by_kanji = lookup::words_by_surface(&conn, "猫").unwrap();
    let by_reading = lookup::words_by_surface(&conn, "ねこ").unwrap();

    assert_eq!(by_kanji.len(), 1);
    assert_eq!(by_kanji, by_reading, "both routes reach the same entry");
}

#[test]
fn a_shared_reading_returns_every_homophone_best_first() {
    let conn = common::database();
    seed_words(&conn);

    let hits = lookup::words_by_surface(&conn, "はし").unwrap();
    assert_eq!(hits.len(), 3, "橋, 箸 and 端 all read はし");

    let ranks: Vec<Option<i64>> = hits
        .iter()
        .map(|id| {
            conn.query_row("SELECT freq_rank FROM words WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap()
        })
        .collect();

    assert_eq!(
        ranks,
        vec![Some(1328), Some(3242), None],
        "ranked words come first, unranked last"
    );
}

#[test]
fn a_word_matching_by_both_spelling_and_reading_appears_once() {
    let conn = common::database();
    let kana_only = common::seed_word(&conn, 9, Some(27));
    common::seed_word_form(&conn, kana_only, Some("する"), "する");

    assert_eq!(lookup::words_by_surface(&conn, "する").unwrap().len(), 1);
}

#[test]
fn kanji_lookup_answers_only_for_kanji() {
    let conn = common::database();
    let cat = common::seed_kanji(&conn, "猫", Some(8));

    assert_eq!(lookup::kanji_by_character(&conn, '猫').unwrap(), Some(cat));

    for other in ['あ', 'A', '。', '漢'] {
        assert_eq!(
            lookup::kanji_by_character(&conn, other).unwrap(),
            None,
            "{other} should not resolve"
        );
    }
}

#[test]
fn a_selection_yields_its_words_and_then_its_kanji() {
    let conn = common::database();
    seed_words(&conn);
    common::seed_kanji(&conn, "猫", Some(8));

    let hits = lookup::lookup(&conn, "猫").unwrap();

    assert!(matches!(hits.first(), Some(Hit::Word { .. })));
    assert!(matches!(
        hits.last(),
        Some(Hit::Kanji { character, .. }) if *character == '猫'
    ));
}

#[test]
fn the_same_kanji_is_not_reported_twice() {
    let conn = common::database();
    common::seed_kanji(&conn, "日", Some(1));

    let hits = lookup::lookup(&conn, "日日").unwrap();
    let kanji = hits
        .iter()
        .filter(|hit| matches!(hit, Hit::Kanji { .. }))
        .count();

    assert_eq!(kanji, 1);
}

#[test]
fn a_selection_with_nothing_to_say_is_empty_not_an_error() {
    let conn = common::database();

    assert!(lookup::lookup(&conn, "").unwrap().is_empty());
    assert!(lookup::lookup(&conn, "!!!").unwrap().is_empty());
}

#[test]
fn segmentation_covers_the_whole_text_in_order() {
    let text = "本を読んだ。";
    let tokens = segment::tokens(text);
    let characters: Vec<char> = text.chars().collect();

    assert!(!tokens.is_empty());

    let mut cursor = 0;
    for token in &tokens {
        assert!(token.char_start >= cursor, "tokens must arrive in order");
        assert!(token.char_end <= characters.len(), "range past the end");

        let slice: String = characters[token.char_start..token.char_end]
            .iter()
            .collect();
        assert_eq!(
            slice, token.surface,
            "char range does not match the surface"
        );

        cursor = token.char_start;
    }
}

#[test]
fn a_base_form_is_always_present() {
    for token in segment::tokens("読んでいた") {
        assert!(!token.base_form.is_empty());
        assert_ne!(
            token.base_form, "*",
            "the IPAdic placeholder must be resolved"
        );
    }
}
