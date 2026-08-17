use rand::RngExt;
use rusqlite::Connection;

use crate::config::{kanji_meaning_lang, word_gloss_lang};
use crate::learning::selection::{total_kanjis, total_words};
use crate::learning::{
    cards::{insert_kanji_card, insert_listening_cards, insert_sentence_card, insert_word_cards},
    intros, lessons, onboarding,
    progression::{unlocked_kanji_count, unlocked_word_count},
    selection::{
        get_kanji, get_sentence, get_word, kanji_within_frontier,
        next_unlearned_listening_sentence, next_unlearned_sentence, word_within_frontier,
    },
    slides::{self, Advance},
    teach::{teach_kanji, teach_listening, teach_sentence, teach_word},
};

pub enum Taught {
    One,
    Empty,
    Quit,
}

pub enum Track {
    Kanji,
    Word,
    Sentence,
    Listening,
}

#[derive(Clone, Copy)]
pub enum LearnStatus {
    ReviewGated,
    Exhausted,
    Available,
}

type Candidate = (Track, u32, i64);

fn available_tracks(conn: &Connection) -> Result<Vec<Candidate>, Box<dyn std::error::Error>> {
    let mut candidates = Vec::new();
    if let Some(id) = word_within_frontier(conn, unlocked_word_count(conn)?)? {
        candidates.push((Track::Word, 3, id));
    }
    if let Some(id) = kanji_within_frontier(conn, unlocked_kanji_count(conn)?)? {
        candidates.push((Track::Kanji, 2, id));
    }
    if let Some(id) = next_unlearned_sentence(conn)? {
        candidates.push((Track::Sentence, 1, id));
    }
    Ok(candidates)
}

pub fn teach_new_kanji(
    conn: &Connection,
    kanji_id: i64,
) -> Result<Taught, Box<dyn std::error::Error>> {
    let info = get_kanji(conn, kanji_id, kanji_meaning_lang())?;
    match teach_kanji(&info)? {
        Advance::Quit => Ok(Taught::Quit),
        Advance::Continue => {
            insert_kanji_card(conn, kanji_id)?;
            Ok(Taught::One)
        }
    }
}

pub fn teach_new_word(
    conn: &Connection,
    word_id: i64,
) -> Result<Taught, Box<dyn std::error::Error>> {
    let info = get_word(conn, word_id, word_gloss_lang())?;
    match teach_word(&info)? {
        Advance::Quit => Ok(Taught::Quit),
        Advance::Continue => {
            insert_word_cards(conn, word_id)?;
            Ok(Taught::One)
        }
    }
}

pub fn teach_new_sentence(
    conn: &Connection,
    sentence_id: i64,
) -> Result<Taught, Box<dyn std::error::Error>> {
    let info = get_sentence(conn, sentence_id, word_gloss_lang())?;
    match teach_sentence(&info)? {
        Advance::Quit => Ok(Taught::Quit),
        Advance::Continue => {
            insert_sentence_card(conn, sentence_id)?;
            Ok(Taught::One)
        }
    }
}

pub fn teach_new_listening(
    conn: &Connection,
    sentence_id: i64,
) -> Result<Taught, Box<dyn std::error::Error>> {
    let info = get_sentence(conn, sentence_id, word_gloss_lang())?;
    let recording = crate::audio::ensure(conn, sentence_id);

    match teach_listening(&info, recording.as_deref())? {
        Advance::Quit => Ok(Taught::Quit),
        Advance::Continue => {
            insert_listening_cards(conn, sentence_id)?;
            Ok(Taught::One)
        }
    }
}

pub fn listening_status(conn: &Connection) -> Result<LearnStatus, Box<dyn std::error::Error>> {
    if next_unlearned_listening_sentence(conn)?.is_some() {
        return Ok(LearnStatus::Available);
    }

    Ok(LearnStatus::ReviewGated)
}

pub fn run_listening(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    if !intros::is_complete(conn, "listening")? {
        if let Advance::Quit = slides::show(&lessons::listening::slide())? {
            return Ok(());
        }

        intros::mark_complete(conn, "listening")?;
    }

    loop {
        match next_unlearned_listening_sentence(conn)? {
            None => break,
            Some(id) => match teach_new_listening(conn, id)? {
                Taught::One | Taught::Empty => continue,
                Taught::Quit => break,
            },
        }
    }

    Ok(())
}

pub fn learn_status(conn: &Connection) -> Result<LearnStatus, Box<dyn std::error::Error>> {
    if !available_tracks(conn)?.is_empty() {
        return Ok(LearnStatus::Available);
    }
    let locked = unlocked_word_count(conn)? < total_words(conn)?
        || unlocked_kanji_count(conn)? < total_kanjis(conn)?;
    Ok(if locked {
        LearnStatus::ReviewGated
    } else {
        LearnStatus::Exhausted
    })
}

pub fn pick_track(conn: &Connection) -> Result<Option<(Track, i64)>, Box<dyn std::error::Error>> {
    let candidates = available_tracks(conn)?;

    if candidates.is_empty() {
        return Ok(None);
    }

    let total: u32 = candidates.iter().map(|(_, w, _)| w).sum();
    let mut roll = rand::rng().random_range(0..total);
    for (track, weight, id) in candidates {
        if roll < weight {
            return Ok(Some((track, id)));
        }
        roll -= weight;
    }
    unreachable!()
}

pub fn teach_one(
    conn: &Connection,
    track: Track,
    id: i64,
) -> Result<Taught, Box<dyn std::error::Error>> {
    match track {
        Track::Kanji => teach_new_kanji(conn, id),
        Track::Word => teach_new_word(conn, id),
        Track::Sentence => teach_new_sentence(conn, id),
        Track::Listening => teach_new_listening(conn, id),
    }
}

pub fn run(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    if let Taught::Quit = onboarding::run(conn)? {
        return Ok(());
    }
    loop {
        match pick_track(conn)? {
            None => break,
            Some((track, id)) => match teach_one(conn, track, id)? {
                Taught::One | Taught::Empty => continue,
                Taught::Quit => break,
            },
        }
    }
    Ok(())
}
