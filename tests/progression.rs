mod common;

use clihongo::learning::progression::unlocked_kanji_count;
use clihongo::learning::selection::{count_mastered_kanji_in_grade, kanji_within_frontier};

fn grade_of(conn: &rusqlite::Connection, size: usize, grade: i64) -> Vec<i64> {
    (0..size)
        .map(|index| {
            let character = char::from_u32(0x4e00 + (grade as u32 * 100) + index as u32).unwrap();
            common::seed_kanji(conn, &character.to_string(), Some(grade))
        })
        .collect()
}

#[test]
fn progression_does_not_gate_on_the_kana_deck() {
    let conn = common::database();
    grade_of(&conn, 10, 1);

    assert_eq!(
        unlocked_kanji_count(&conn).unwrap(),
        10,
        "progression is a frontier calculation, not a gate"
    );

    common::complete_kana(&conn);

    assert_eq!(
        unlocked_kanji_count(&conn).unwrap(),
        10,
        "finishing kana must not change the frontier"
    );
}

#[test]
fn the_first_tier_is_free_once_kana_is_done() {
    let conn = common::database();
    grade_of(&conn, 10, 1);
    grade_of(&conn, 10, 2);
    common::complete_kana(&conn);

    assert_eq!(unlocked_kanji_count(&conn).unwrap(), 10);
}

#[test]
fn the_frontier_serves_the_easiest_unlearned_kanji() {
    let conn = common::database();
    let first_tier = grade_of(&conn, 3, 1);
    common::complete_kana(&conn);

    assert_eq!(
        kanji_within_frontier(&conn, 3).unwrap(),
        Some(first_tier[0])
    );

    common::learn_kanji(&conn, first_tier[0]);

    assert_eq!(
        kanji_within_frontier(&conn, 3).unwrap(),
        Some(first_tier[1])
    );

    for kanji in &first_tier {
        common::learn_kanji(&conn, *kanji);
    }

    assert_eq!(kanji_within_frontier(&conn, 3).unwrap(), None);
}

#[test]
fn mastery_is_counted_per_tier() {
    let conn = common::database();
    let first_tier = grade_of(&conn, 4, 1);
    common::complete_kana(&conn);

    common::learn_kanji(&conn, first_tier[0]);
    assert_eq!(count_mastered_kanji_in_grade(&conn, 1).unwrap(), 0);

    common::master_kanji(&conn, first_tier[1]);
    assert_eq!(count_mastered_kanji_in_grade(&conn, 1).unwrap(), 1);
}

#[test]
fn a_dry_tier_stops_the_walk() {
    let conn = common::database();
    let first = grade_of(&conn, 10, 1);
    grade_of(&conn, 10, 2);
    grade_of(&conn, 10, 3);
    common::complete_kana(&conn);

    for kanji in &first {
        common::master_kanji(&conn, *kanji);
    }

    let opened = unlocked_kanji_count(&conn).unwrap();

    assert_eq!(
        opened, 20,
        "grade 1 fully mastered opens all of grade 2 and nothing beyond it"
    );

    common::master_kanji(&conn, grade_of(&conn, 1, 4)[0]);

    assert_eq!(
        unlocked_kanji_count(&conn).unwrap(),
        opened,
        "a tier with no mastery stops the walk, whatever sits behind it"
    );
}

#[test]
fn crossing_the_threshold_opens_the_next_tier_proportionally() {
    let conn = common::database();
    let first = grade_of(&conn, 10, 1);
    grade_of(&conn, 10, 2);
    common::complete_kana(&conn);

    for kanji in first.iter().take(6) {
        common::master_kanji(&conn, *kanji);
    }

    assert_eq!(
        unlocked_kanji_count(&conn).unwrap(),
        10,
        "exactly at the threshold the next tier is still shut"
    );

    common::master_kanji(&conn, first[6]);

    assert_eq!(
        unlocked_kanji_count(&conn).unwrap(),
        12,
        "7/10 is a quarter of the way past 0.6, so a quarter of tier 2 opens"
    );

    for kanji in first.iter().skip(7) {
        common::master_kanji(&conn, *kanji);
    }

    assert_eq!(
        unlocked_kanji_count(&conn).unwrap(),
        20,
        "a fully mastered tier opens the next one completely"
    );
}

#[test]
fn ungraded_kanji_unlock_last() {
    let conn = common::database();
    let first = grade_of(&conn, 10, 1);
    common::seed_kanji(&conn, "\u{3007}", None);
    common::complete_kana(&conn);

    assert_eq!(
        unlocked_kanji_count(&conn).unwrap(),
        10,
        "the ungraded bucket sits behind every ranked grade"
    );

    assert_eq!(
        kanji_within_frontier(&conn, unlocked_kanji_count(&conn).unwrap())
            .unwrap()
            .unwrap(),
        first[0],
        "graded kanji are served before ungraded ones"
    );

    for kanji in &first {
        common::master_kanji(&conn, *kanji);
    }

    assert_eq!(
        unlocked_kanji_count(&conn).unwrap(),
        10,
        "one mastered grade is not enough to reach the tail of the ladder"
    );

    for grade in [2, 3, 4, 5, 6, 8, 9, 10] {
        for kanji in grade_of(&conn, 2, grade) {
            common::master_kanji(&conn, kanji);
        }
    }

    assert!(
        unlocked_kanji_count(&conn).unwrap() > 26,
        "with every ranked grade mastered the ungraded bucket finally opens"
    );
}
