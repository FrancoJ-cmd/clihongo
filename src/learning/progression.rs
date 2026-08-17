use rusqlite::Connection;

use crate::learning::selection::{
    count_kanji_in_grade, count_kanjis_without_grade, count_mastered_kanji_in_grade,
    count_mastered_words_in_tier, count_words_in_tier, count_words_without_rank,
};

const WORD_TIERS: &[(i64, i64)] = &[
    (1, 1000),
    (1001, 3000),
    (3001, 6000),
    (6001, 10000),
    (10001, 45000),
];

const KANJI_GRADES: &[i64] = &[1, 2, 3, 4, 5, 6, 8, 9, 10];

const WORD_THRESHOLD: f64 = 0.6;

fn unlock_fraction(prev_completion: f64, threshold: f64) -> f64 {
    ((prev_completion - threshold) / (1.0 - threshold)).clamp(0.0, 1.0)
}

pub fn unlocked_word_count(conn: &Connection) -> rusqlite::Result<i64> {
    let mut k = 0;
    let mut prev_completion = 1.0;

    for (i, &(low, high)) in WORD_TIERS.iter().enumerate() {
        let size = count_words_in_tier(conn, low, high)?;

        let unlocked = if i == 0 {
            size
        } else {
            let fraction = unlock_fraction(prev_completion, WORD_THRESHOLD);
            (fraction * size as f64).floor() as i64
        };

        k += unlocked;

        let mastered = count_mastered_words_in_tier(conn, low, high)?;

        if mastered == 0 {
            return Ok(k);
        };

        prev_completion = mastered as f64 / size as f64;
    }

    let null_size = count_words_without_rank(conn)?;
    let fraction = unlock_fraction(prev_completion, WORD_THRESHOLD);
    k += (fraction * null_size as f64).floor() as i64;

    Ok(k)
}

pub fn unlocked_kanji_count(conn: &Connection) -> rusqlite::Result<i64> {
    let mut k = 0;
    let mut prev_completion = 1.0;

    for &grade in KANJI_GRADES {
        let size = count_kanji_in_grade(conn, grade)?;

        let unlocked = if grade == 1 {
            size
        } else {
            let fraction = unlock_fraction(prev_completion, WORD_THRESHOLD);
            (fraction * size as f64).floor() as i64
        };

        k += unlocked;

        let mastered = count_mastered_kanji_in_grade(conn, grade)?;

        if mastered == 0 {
            return Ok(k);
        };

        prev_completion = mastered as f64 / size as f64;
    }

    let null_size = count_kanjis_without_grade(conn)?;
    let fraction = unlock_fraction(prev_completion, WORD_THRESHOLD);
    k += (fraction * null_size as f64).floor() as i64;

    Ok(k)
}
