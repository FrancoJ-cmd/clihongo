use rusqlite::{Connection, params};

use crate::exam::format::{Kind, Loaded, Part, Question};
use crate::utils::time::now_unix;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Exam,
    Study,
}

impl Mode {
    pub fn stored(self) -> &'static str {
        match self {
            Mode::Exam => "exam",
            Mode::Study => "study",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Slot {
    pub paper: usize,
    pub part: usize,
    pub question: usize,
}

#[derive(Clone, Default)]
pub enum Given {
    #[default]
    Nothing,
    Chose(usize),
    Wrote(String),
}

impl Given {
    pub fn answered(&self) -> bool {
        match self {
            Given::Nothing => false,
            Given::Chose(_) => true,
            Given::Wrote(text) => !text.trim().is_empty(),
        }
    }
}

pub struct Session {
    pub loaded: Loaded,
    pub mode: Mode,
    pub slots: Vec<Slot>,
    pub given: Vec<Given>,
    pub flagged: Vec<bool>,
    pub played: Vec<u32>,
    pub attempt: Option<i64>,
    pub deadline: Option<i64>,
}

pub fn slots(loaded: &Loaded) -> Vec<Slot> {
    let mut found = Vec::new();

    for (paper, entry) in loaded.exam.paper.iter().enumerate() {
        for (part, section) in entry.part.iter().enumerate() {
            for question in 0..section.question.len() {
                found.push(Slot {
                    paper,
                    part,
                    question,
                });
            }
        }
    }

    found
}

impl Session {
    pub fn new(loaded: Loaded, mode: Mode) -> Self {
        let slots = slots(&loaded);
        let count = slots.len();

        Self {
            loaded,
            mode,
            slots,
            given: vec![Given::Nothing; count],
            flagged: vec![false; count],
            played: vec![0; count],
            attempt: None,
            deadline: None,
        }
    }

    pub fn part_of(&self, at: usize) -> &Part {
        let slot = self.slots[at];
        &self.loaded.exam.paper[slot.paper].part[slot.part]
    }

    pub fn question_of(&self, at: usize) -> &Question {
        let slot = self.slots[at];
        &self.part_of(at).question[slot.question]
    }

    pub fn kind_of(&self, at: usize) -> Kind {
        self.part_of(at).kind
    }

    pub fn choices(&self, at: usize) -> usize {
        let question = self.question_of(at);

        question.spoken_options.unwrap_or(question.options.len())
    }

    pub fn correct(&self, at: usize) -> bool {
        let Given::Chose(chosen) = self.given[at] else {
            return false;
        };

        self.question_of(at)
            .answer
            .is_some_and(|answer| answer == chosen + 1)
    }

    pub fn plays_left(&self, at: usize) -> Option<u32> {
        if self.mode == Mode::Study {
            return None;
        }

        let question = self.question_of(at);
        let cap = question.plays.or(self.part_of(at).plays).unwrap_or(1);

        if cap == 0 {
            return None;
        }

        Some(cap.saturating_sub(self.played[at]))
    }

    pub fn range(&self, paper: usize) -> std::ops::Range<usize> {
        let start = self
            .slots
            .iter()
            .position(|slot| slot.paper == paper)
            .unwrap_or(0);
        let end = self
            .slots
            .iter()
            .rposition(|slot| slot.paper == paper)
            .map(|last| last + 1)
            .unwrap_or(start);

        start..end
    }

    pub fn begin(&mut self, conn: &Connection) {
        let meta = &self.loaded.exam.exam;

        let done = conn.execute(
            "INSERT INTO exam_attempts (exam_id, exam_title, mode, started_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![meta.id, meta.title, self.mode.stored(), now_unix()],
        );

        if done.is_ok() {
            self.attempt = Some(conn.last_insert_rowid());
        }
    }

    pub fn finish(&self, conn: &Connection) -> rusqlite::Result<()> {
        let Some(attempt) = self.attempt else {
            return Ok(());
        };

        let transaction = conn.unchecked_transaction()?;

        {
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO exam_answers
                     (attempt_id, paper, part, question, chosen, correct, written)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;

            for (at, slot) in self.slots.iter().enumerate() {
                let paper = &self.loaded.exam.paper[slot.paper];
                let part = paper.part[slot.part].number;
                let number = slot.question as i64 + 1;

                let (chosen, correct, written) = match &self.given[at] {
                    Given::Nothing => (None, None, None),
                    Given::Chose(chosen) => (
                        Some(*chosen as i64 + 1),
                        Some(self.correct(at) as i64),
                        None,
                    ),
                    Given::Wrote(text) => (None, None, Some(text.clone())),
                };

                insert.execute(params![
                    attempt,
                    paper.id,
                    part as i64,
                    number,
                    chosen,
                    correct,
                    written
                ])?;
            }
        }

        transaction.execute(
            "UPDATE exam_attempts SET finished_at = ?1 WHERE id = ?2",
            params![now_unix(), attempt],
        )?;

        transaction.commit()
    }
}
