use crate::i18n::t;

pub struct RowSlide {
    pub kana_type: &'static str,
    pub row: &'static str,
    pub is_combo: bool,
    pub title: String,
    pub body: String,
}

pub struct NoteSlide {
    pub heading: String,
    pub body: String,
}

pub enum KanaSlide {
    Row(RowSlide),
    Note(NoteSlide),
}

fn row(kana_type: &'static str, row: &'static str, is_combo: bool) -> KanaSlide {
    let combo = if is_combo { "_combo" } else { "" };
    let key = format!("lesson.kana.{kana_type}_{row}{combo}");

    KanaSlide::Row(RowSlide {
        kana_type,
        row,
        is_combo,
        title: t(&format!("{key}_title")),
        body: t(&format!("{key}_body")),
    })
}

fn note(position: usize) -> KanaSlide {
    KanaSlide::Note(NoteSlide {
        heading: t(&format!("lesson.kana.note{position}_heading")),
        body: t(&format!("lesson.kana.note{position}_body")),
    })
}

pub fn deck() -> Vec<KanaSlide> {
    vec![
        row("hiragana", "vowel", false),
        row("hiragana", "k", false),
        row("hiragana", "s", false),
        row("hiragana", "t", false),
        row("hiragana", "n", false),
        row("hiragana", "h", false),
        row("hiragana", "m", false),
        row("hiragana", "y", false),
        row("hiragana", "r", false),
        row("hiragana", "w", false),
        row("hiragana", "n_standalone", false),
        row("hiragana", "g", false),
        row("hiragana", "z", false),
        row("hiragana", "d", false),
        row("hiragana", "b", false),
        row("hiragana", "p", false),
        note(1),
        note(2),
        row("hiragana", "k", true),
        row("hiragana", "s", true),
        row("hiragana", "t", true),
        row("hiragana", "n", true),
        row("hiragana", "h", true),
        row("hiragana", "m", true),
        row("hiragana", "r", true),
        row("hiragana", "g", true),
        row("hiragana", "z", true),
        row("hiragana", "b", true),
        row("hiragana", "p", true),
        note(3),
        row("katakana", "vowel", false),
        row("katakana", "k", false),
        row("katakana", "s", false),
        row("katakana", "t", false),
        row("katakana", "n", false),
        row("katakana", "h", false),
        row("katakana", "m", false),
        row("katakana", "y", false),
        row("katakana", "r", false),
        row("katakana", "w", false),
        row("katakana", "n_standalone", false),
        row("katakana", "g", false),
        row("katakana", "z", false),
        row("katakana", "d", false),
        row("katakana", "b", false),
        row("katakana", "p", false),
        row("katakana", "k", true),
        row("katakana", "s", true),
        row("katakana", "t", true),
        row("katakana", "n", true),
        row("katakana", "h", true),
        row("katakana", "m", true),
        row("katakana", "r", true),
        row("katakana", "g", true),
        row("katakana", "z", true),
        row("katakana", "b", true),
        row("katakana", "p", true),
        note(4),
        note(5),
        row("katakana", "f", true),
        row("katakana", "v", false),
        row("katakana", "v", true),
        row("katakana", "extended", true),
    ]
}
