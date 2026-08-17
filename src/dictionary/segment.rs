use std::borrow::Cow;
use std::sync::OnceLock;

use lindera::dictionary::load_fs_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;

use crate::utils::paths::ipadic_build_dir;

pub struct Token {
    pub surface: String,
    pub base_form: String,
    pub reading: Option<String>,
    pub part_of_speech: Option<String>,
    pub part_of_speech_detail: Option<String>,
    pub char_start: usize,
    pub char_end: usize,
}

static SEGMENTER: OnceLock<Option<Segmenter>> = OnceLock::new();

fn segmenter() -> Option<&'static Segmenter> {
    SEGMENTER
        .get_or_init(|| {
            let dictionary = load_fs_dictionary(&ipadic_build_dir().ok()?).ok()?;

            Some(Segmenter::new(Mode::Normal, dictionary, None))
        })
        .as_ref()
}

fn whole(text: &str) -> Vec<Token> {
    if text.is_empty() {
        return Vec::new();
    }

    vec![Token {
        surface: text.to_string(),
        base_form: text.to_string(),
        reading: None,
        part_of_speech: None,
        part_of_speech_detail: None,
        char_start: 0,
        char_end: text.chars().count(),
    }]
}

fn detail(value: Option<&str>) -> Option<String> {
    match value {
        None | Some("*") => None,
        Some(detail) => Some(detail.to_string()),
    }
}

pub fn tokens(text: &str) -> Vec<Token> {
    let Some(segmenter) = segmenter() else {
        return whole(text);
    };

    let Ok(mut segmented) = segmenter.segment(Cow::Borrowed(text)) else {
        return whole(text);
    };

    let offsets: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    let char_of = |byte: usize| offsets.binary_search(&byte).unwrap_or_else(|beyond| beyond);

    segmented
        .iter_mut()
        .map(|token| {
            let surface = token.surface.to_string();
            let base_form = detail(token.get("base_form")).unwrap_or_else(|| surface.clone());
            let reading = detail(token.get("reading"));
            let part_of_speech = detail(token.get("part_of_speech"));
            let part_of_speech_detail = detail(token.get("part_of_speech_subcategory_1"));

            Token {
                char_start: char_of(token.byte_start),
                char_end: char_of(token.byte_end),
                surface,
                base_form,
                reading,
                part_of_speech,
                part_of_speech_detail,
            }
        })
        .collect()
}

pub fn token_at(text: &str, char_index: usize) -> Option<Token> {
    tokens(text)
        .into_iter()
        .find(|token| token.char_start <= char_index && char_index < token.char_end)
}
