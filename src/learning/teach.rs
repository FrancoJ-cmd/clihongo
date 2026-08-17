use crate::config::show_romaji;
use crate::i18n::{t, tf, tn};
use crate::learning::slides::{self, Advance, Field, Slide};
use crate::utils::romaji::to_romaji;

const FREQ_BANDS: [i64; 6] = [100, 500, 1000, 2000, 5000, 10000];

pub struct KanjiStudyInfo {
    pub character: String,
    pub stroke_count: Option<i64>,
    pub grade: Option<i64>,
    pub jlpt_level: Option<i64>,
    pub on_readings: Vec<String>,
    pub kun_readings: Vec<String>,
    pub meanings: Vec<String>,
}

pub struct WordStudyInfo {
    pub headword: String,
    pub reading: String,
    pub has_kanji: bool,
    pub glosses: Vec<Vec<String>>,
    pub freq_rank: Option<i64>,
}

pub struct SentenceWord {
    pub surface: String,
    pub reading: String,
    pub gloss: String,
}

pub struct SentenceStudyInfo {
    pub japanese: String,
    pub english: String,
    pub words: Vec<SentenceWord>,
}

fn readings_line(readings: &[String]) -> String {
    let mut line = readings.join("\u{3001}");

    if show_romaji() {
        let romaji = readings
            .iter()
            .map(|reading| to_romaji(reading))
            .collect::<Vec<_>>()
            .join(", ");
        line.push_str(&format!(" ({romaji})"));
    }

    line
}

fn grade_line(grade: i64) -> String {
    let grade_text = grade.to_string();

    match grade {
        1..=6 => tf("study.grade.primary", &[("grade", &grade_text)]),
        8 => t("study.grade.secondary"),
        9 | 10 => t("study.grade.names"),
        _ => tf("study.grade.other", &[("grade", &grade_text)]),
    }
}

fn jlpt_line(level: i64) -> String {
    let level_text = level.to_string();

    match level {
        1..=4 => tf(
            "study.jlpt.banded",
            &[
                ("level", &level_text),
                ("band", &t(&format!("study.jlpt.band.{level}"))),
            ],
        ),
        _ => tf("study.jlpt.plain", &[("level", &level_text)]),
    }
}

fn freq_line(rank: i64) -> String {
    let rank_text = rank.to_string();

    match FREQ_BANDS.iter().find(|band| rank <= **band) {
        Some(band) => tf(
            "study.freq.banded",
            &[("rank", &rank_text), ("band", &band.to_string())],
        ),
        None => tf("study.freq.plain", &[("rank", &rank_text)]),
    }
}

pub fn teach_sentence(info: &SentenceStudyInfo) -> std::io::Result<Advance> {
    slides::show(&sentence_study_slide(info))
}

fn breakdown_line(word: &SentenceWord) -> String {
    if show_romaji() && !word.reading.is_empty() && word.reading != word.surface {
        format!(
            "{} ({}) \u{2014} {}",
            word.surface,
            to_romaji(&word.reading),
            word.gloss
        )
    } else {
        format!("{} \u{2014} {}", word.surface, word.gloss)
    }
}

pub fn sentence_study_slide(info: &SentenceStudyInfo) -> Slide {
    let mut fields = vec![Field::single("translation", info.english.as_str())];

    if !info.words.is_empty() {
        fields.push(Field::list(
            "breakdown",
            info.words.iter().map(breakdown_line),
        ));
    }

    Slide::new(t("study.sentence"), String::new())
        .with_subject(info.japanese.clone())
        .with_fields(fields)
}

pub fn teach_listening(
    info: &SentenceStudyInfo,
    audio: Option<&std::path::Path>,
) -> std::io::Result<Advance> {
    slides::show_with_replay(&listening_study_slide(info), audio)
}

pub fn listening_study_slide(info: &SentenceStudyInfo) -> Slide {
    let mut fields = vec![Field::single("translation", info.english.as_str())];

    if !info.words.is_empty() {
        fields.push(Field::list(
            "breakdown",
            info.words.iter().map(breakdown_line),
        ));
    }

    let mut slide = Slide::new(t("study.listening"), String::new())
        .with_subject(info.japanese.clone())
        .with_fields(fields);
    slide.replayable = true;

    slide
}

pub fn teach_kanji(info: &KanjiStudyInfo) -> std::io::Result<Advance> {
    slides::show(&kanji_study_slide(info))
}

pub fn teach_word(info: &WordStudyInfo) -> std::io::Result<Advance> {
    slides::show(&word_study_slide(info))
}

pub fn word_study_slide(info: &WordStudyInfo) -> Slide {
    let mut fields = Vec::new();

    if info.has_kanji {
        fields.push(Field::single("reading", info.reading.as_str()));
    }
    if show_romaji() {
        fields.push(Field::single("romaji", to_romaji(&info.reading)));
    }
    if !info.glosses.is_empty() {
        fields.push(Field::list(
            "senses",
            info.glosses.iter().map(|sense| sense.join(", ")),
        ));
    }
    if let Some(rank) = info.freq_rank {
        fields.push(Field::single("freq", freq_line(rank)));
    }

    Slide::new(t("study.word"), String::new())
        .with_subject(info.headword.clone())
        .with_fields(fields)
}

pub fn kanji_study_slide(info: &KanjiStudyInfo) -> Slide {
    let mut fields = Vec::new();

    if !info.meanings.is_empty() {
        fields.push(Field::single("meanings", info.meanings.join(", ")));
    }
    if !info.on_readings.is_empty() {
        fields.push(Field::single("on", readings_line(&info.on_readings)));
    }
    if !info.kun_readings.is_empty() {
        fields.push(Field::single("kun", readings_line(&info.kun_readings)));
    }
    if let Some(grade) = info.grade {
        fields.push(Field::single("grade", grade_line(grade)));
    }
    if let Some(level) = info.jlpt_level {
        fields.push(Field::single("jlpt", jlpt_line(level)));
    }
    if let Some(strokes) = info.stroke_count {
        fields.push(Field::single("strokes", tn("study.strokes", strokes, &[])));
    }

    Slide::new(t("study.kanji"), String::new())
        .with_subject(info.character.clone())
        .with_fields(fields)
}
