mod common;

use clihongo::learning::cards::{insert_listening_cards, insert_sentence_card};
use clihongo::learning::selection::{count_listenable, next_unlearned_listening_sentence};
use clihongo::review::question::spoken_reading;

fn sentence_with_audio(conn: &rusqlite::Connection, tatoeba_id: i64) -> i64 {
    let id = common::seed_sentence(conn, tatoeba_id, "本を読んだ。", "I read a book.");
    common::give_audio(conn, id, tatoeba_id * 10);

    id
}

#[test]
fn a_sentence_is_only_listenable_once_it_is_read() {
    let conn = common::database();
    let sentence = sentence_with_audio(&conn, 1);

    assert_eq!(
        next_unlearned_listening_sentence(&conn).unwrap(),
        None,
        "audio alone must not unlock the listening track"
    );

    insert_sentence_card(&conn, sentence).unwrap();

    assert_eq!(
        next_unlearned_listening_sentence(&conn).unwrap(),
        Some(sentence),
        "learning it in the written track unlocks it by ear"
    );
}

#[test]
fn a_sentence_without_audio_is_never_offered() {
    let conn = common::database();
    let silent = common::seed_sentence(&conn, 2, "静かな文。", "A quiet sentence.");

    insert_sentence_card(&conn, silent).unwrap();

    assert_eq!(next_unlearned_listening_sentence(&conn).unwrap(), None);
    assert_eq!(count_listenable(&conn).unwrap(), 0);
}

#[test]
fn learning_by_ear_writes_three_cards_and_exhausts_the_sentence() {
    let conn = common::database();
    let sentence = sentence_with_audio(&conn, 3);
    insert_sentence_card(&conn, sentence).unwrap();

    insert_listening_cards(&conn, sentence).unwrap();

    let sides: Vec<String> = conn
        .prepare(
            "SELECT answer_side FROM cards WHERE card_type = 'sentence_listen' ORDER BY answer_side",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    assert_eq!(sides, vec!["reading", "sentence", "translation"]);

    let prompts: Vec<String> = conn
        .prepare("SELECT DISTINCT prompt_side FROM cards WHERE card_type = 'sentence_listen'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    assert_eq!(prompts, vec!["audio"]);

    assert_eq!(
        next_unlearned_listening_sentence(&conn).unwrap(),
        None,
        "a sentence learned by ear is not offered twice"
    );
}

#[test]
fn the_listenable_pool_counts_read_sentences_that_have_audio() {
    let conn = common::database();

    for tatoeba_id in 10..15 {
        let sentence = sentence_with_audio(&conn, tatoeba_id);
        insert_sentence_card(&conn, sentence).unwrap();
    }

    let unread = sentence_with_audio(&conn, 20);
    let _ = unread;

    assert_eq!(count_listenable(&conn).unwrap(), 5);
}

#[test]
fn the_spoken_reading_never_comes_back_empty() {
    for japanese in ["本を読んだ。", "ネコ", "A mixed 文 sentence"] {
        assert!(
            !spoken_reading(japanese).is_empty(),
            "no reading produced for {japanese}"
        );
    }
}

#[test]
fn the_audio_index_links_recordings_to_the_sentence_that_owns_them() {
    let conn = common::database();
    let sentence = common::seed_sentence(&conn, 4704, "何してるの？", "What are you doing?");
    let index = concat!(
        "4704\t1682\tyomi\t\t\n",
        "1\t1276691\tLeviHighway\t\t\n",
        "99999\t42\tsomeone\t\t\n",
    );

    let path = std::env::temp_dir().join("clihongo-audio-index-test.csv");
    std::fs::write(&path, index).unwrap();
    clihongo::import::audio::import(&path, &conn).unwrap();
    std::fs::remove_file(&path).ok();

    let linked: Vec<(i64, i64)> = conn
        .prepare("SELECT sentence_id, audio_id FROM audio_files")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    assert_eq!(
        linked,
        vec![(sentence, 1682)],
        "column 0 is the sentence, column 1 is the recording — reversing them links foreign audio"
    );

    assert_eq!(
        clihongo::audio::recording(&conn, sentence).unwrap(),
        Some(1682)
    );
}
