use clihongo::utils::romaji::{fold, reading_matches, to_kana, to_romaji};

#[test]
fn transliterates_basic_kana() {
    assert_eq!(to_romaji("ひらがな"), "hiragana");
    assert_eq!(to_romaji("カタカナ"), "katakana");
    assert_eq!(to_kana("nihongo"), "にほんご");
}

#[test]
fn handles_youon_and_sokuon() {
    assert_eq!(to_romaji("きょう"), "kyou");
    assert_eq!(to_romaji("がっこう"), "gakkou");
    assert_eq!(to_romaji("まっちゃ"), "matcha");
    assert_eq!(to_kana("kyou"), "きょう");
    assert_eq!(to_kana("gakkou"), "がっこう");
}

#[test]
fn expands_chouonpu_to_its_vowel() {
    assert_eq!(fold("コーヒー"), fold("こおひい"));
    assert!(reading_matches("コーヒー", "koohii"));
}

#[test]
fn folds_indistinguishable_kana() {
    assert_eq!(fold("づ"), fold("ず"));
    assert_eq!(fold("ぢ"), fold("じ"));
    assert_eq!(fold("を"), fold("お"));
}

#[test]
fn grades_both_romanisation_systems() {
    assert!(reading_matches("し", "shi"));
    assert!(reading_matches("し", "si"));
    assert!(reading_matches("つ", "tsu"));
    assert!(reading_matches("ふ", "fu"));
    assert!(reading_matches("ふ", "hu"));
}

#[test]
fn rejects_wrong_readings() {
    assert!(!reading_matches("し", "chi"));
    assert!(!reading_matches("きょう", "kyo"));
    assert!(!reading_matches("がっこう", "gakou"));
}

#[test]
fn matches_across_scripts() {
    assert!(reading_matches("ソード", "soodo"));
    assert!(reading_matches("そーど", "soodo"));
}

#[test]
fn survives_a_leading_chouonpu() {
    assert_eq!(fold("ー"), "");
    assert!(!reading_matches("ー", "a"));
}
