use crate::settings;

const KANJI_MEANING_LANGS: &[&str] = &["en", "es", "fr", "pt"];
const WORD_GLOSS_LANGS: &[(&str, &str)] = &[("en", "eng")];

const FALLBACK_KANJI_MEANING_LANG: &str = "en";
const FALLBACK_WORD_GLOSS_LANG: &str = "eng";

pub fn app_lang() -> String {
    settings::language()
}

pub fn kanji_meaning_lang() -> String {
    let language = app_lang();
    if KANJI_MEANING_LANGS.contains(&language.as_str()) {
        language
    } else {
        FALLBACK_KANJI_MEANING_LANG.to_string()
    }
}

pub fn word_gloss_lang() -> String {
    let language = app_lang();
    WORD_GLOSS_LANGS
        .iter()
        .find(|(app, _)| *app == language)
        .map(|(_, gloss)| (*gloss).to_string())
        .unwrap_or_else(|| FALLBACK_WORD_GLOSS_LANG.to_string())
}

pub fn show_romaji() -> bool {
    settings::show_romaji()
}
