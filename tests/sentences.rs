mod common;

use clihongo::learning::selection::get_sentence;

#[test]
fn a_breakdown_is_derived_when_tatoeba_has_no_word_links() {
    let conn = common::database();
    let sentence = common::seed_sentence(&conn, 1, "猫", "cat");

    let word = common::seed_word(&conn, 1, Some(1647));
    common::seed_word_form(&conn, word, Some("猫"), "ねこ");
    common::seed_gloss(&conn, word, "cat (esp. the domestic cat)");

    let info = get_sentence(&conn, sentence, "eng".to_string()).unwrap();

    assert_eq!(
        info.words.len(),
        1,
        "with no sentence_words rows the breakdown comes from segmentation"
    );
    assert_eq!(info.words[0].surface, "猫");
    assert_eq!(info.words[0].reading, "ねこ");
}

#[test]
fn the_linked_breakdown_is_used_when_it_exists() {
    let conn = common::database();
    let sentence = common::seed_sentence(&conn, 2, "猫", "cat");

    let linked = common::seed_word(&conn, 2, Some(1));
    common::seed_word_form(&conn, linked, Some("猫"), "ねこ");
    common::seed_gloss(&conn, linked, "the linked gloss");

    conn.execute(
        "INSERT INTO sentence_words (sentence_id, word_id) VALUES (?1, ?2)",
        rusqlite::params![sentence, linked],
    )
    .unwrap();

    let info = get_sentence(&conn, sentence, "eng".to_string()).unwrap();

    assert_eq!(info.words.len(), 1);
    assert_eq!(info.words[0].gloss, "the linked gloss");
}

#[test]
fn a_sentence_with_nothing_known_still_studies() {
    let conn = common::database();
    let sentence = common::seed_sentence(&conn, 3, "謎", "a mystery");

    let info = get_sentence(&conn, sentence, "eng".to_string()).unwrap();

    assert_eq!(info.japanese, "謎");
    assert!(info.words.is_empty(), "an empty breakdown is not an error");
}

#[test]
fn a_particle_shows_its_range_of_uses_while_a_content_word_does_not() {
    let conn = common::database();

    let particle = common::seed_word(&conn, 10, Some(82));
    common::seed_word_form(&conn, particle, None, "ね");
    common::seed_sense(&conn, particle, 0, "right?", Some("prt"));
    common::seed_sense(&conn, particle, 1, "hey", Some("int"));
    common::seed_sense(&conn, particle, 2, "you know", Some("prt"));

    let noun = common::seed_word(&conn, 11, Some(1647));
    common::seed_word_form(&conn, noun, Some("猫"), "ねこ");
    common::seed_sense(&conn, noun, 0, "cat", Some("n"));
    common::seed_sense(&conn, noun, 1, "shamisen", Some("n"));

    let sentence = common::seed_sentence(&conn, 10, "猫ね", "the cat, right");
    for word in [noun, particle] {
        conn.execute(
            "INSERT INTO sentence_words (sentence_id, word_id) VALUES (?1, ?2)",
            rusqlite::params![sentence, word],
        )
        .unwrap();
    }

    let info = get_sentence(&conn, sentence, "eng".to_string()).unwrap();
    let glosses: Vec<&str> = info.words.iter().map(|word| word.gloss.as_str()).collect();

    assert!(
        glosses.contains(&"right? \u{b7} hey \u{b7} you know"),
        "a particle must show its range, got {glosses:?}"
    );
    assert!(
        glosses.contains(&"cat"),
        "a content word keeps one gloss, got {glosses:?}"
    );
}
