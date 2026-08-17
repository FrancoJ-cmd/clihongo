use std::collections::BTreeSet;

use rusqlite::Connection;

use crate::dictionary::segment;
use crate::exam::format::{Kind, plain};
use crate::exam::session::{Given, Session};

#[derive(Clone)]
pub struct Tally {
    pub label: String,
    pub correct: usize,
    pub total: usize,
    pub written: usize,
}

impl Tally {
    pub fn ratio(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.correct as f64 / self.total as f64
        }
    }
}

pub fn papers(session: &Session) -> Vec<Tally> {
    session
        .loaded
        .exam
        .paper
        .iter()
        .enumerate()
        .map(|(index, paper)| {
            let mut tally = Tally {
                label: paper.title.clone(),
                correct: 0,
                total: 0,
                written: 0,
            };

            for at in session.range(index) {
                if session.kind_of(at) == Kind::Writing {
                    if session.given[at].answered() {
                        tally.written += 1;
                    }
                    continue;
                }

                tally.total += 1;
                if session.correct(at) {
                    tally.correct += 1;
                }
            }

            tally
        })
        .collect()
}

pub fn parts(session: &Session, paper: usize) -> Vec<Tally> {
    let entry = &session.loaded.exam.paper[paper];
    let mut tallies: Vec<Tally> = entry
        .part
        .iter()
        .map(|part| Tally {
            label: format!("{}", part.number),
            correct: 0,
            total: 0,
            written: 0,
        })
        .collect();

    for at in session.range(paper) {
        let slot = session.slots[at];

        if session.kind_of(at) == Kind::Writing {
            tallies[slot.part].written += session.given[at].answered() as usize;
            continue;
        }

        tallies[slot.part].total += 1;
        if session.correct(at) {
            tallies[slot.part].correct += 1;
        }
    }

    tallies.retain(|tally| tally.total > 0);
    tallies
}

pub fn overall(session: &Session) -> Tally {
    let mut tally = Tally {
        label: String::new(),
        correct: 0,
        total: 0,
        written: 0,
    };

    for sheet in papers(session) {
        tally.correct += sheet.correct;
        tally.total += sheet.total;
        tally.written += sheet.written;
    }

    tally
}

fn has_card(conn: &Connection, surface: &str) -> bool {
    let found: rusqlite::Result<i64> = conn.query_row(
        "SELECT 1 FROM cards
         WHERE word_id IN (
             SELECT word_id FROM word_readings WHERE reading = ?1
             UNION
             SELECT word_id FROM word_kanji    WHERE kanji   = ?1
         )
         LIMIT 1",
        [surface],
        |row| row.get(0),
    );

    found.is_ok()
}

pub fn learned_in_misses(conn: &Connection, session: &Session) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();

    for at in 0..session.slots.len() {
        if session.kind_of(at) == Kind::Writing || session.correct(at) {
            continue;
        }

        let question = session.question_of(at);
        let mut subject = question.text.as_deref().map(plain).unwrap_or_default();

        if let (Some(answer), false) = (question.answer, question.options.is_empty())
            && let Some(option) = question.options.get(answer.saturating_sub(1))
        {
            subject.push('\n');
            subject.push_str(&plain(option));
        }

        for mut token in segment::tokens(&subject) {
            let surface = if token.base_form.is_empty() {
                std::mem::take(&mut token.surface)
            } else {
                std::mem::take(&mut token.base_form)
            };

            if surface.chars().count() < 2 || !seen.insert(surface.clone()) {
                continue;
            }

            if has_card(conn, &surface) {
                found.push(surface);
            }
        }
    }

    found
}

pub fn written(session: &Session) -> Vec<(String, String)> {
    let mut found = Vec::new();

    for at in 0..session.slots.len() {
        if session.kind_of(at) != Kind::Writing {
            continue;
        }

        let Given::Wrote(text) = &session.given[at] else {
            continue;
        };

        if text.trim().is_empty() {
            continue;
        }

        let prompt = session
            .question_of(at)
            .prompt
            .clone()
            .unwrap_or_else(|| String::from("?"));

        found.push((prompt, text.clone()));
    }

    found
}
