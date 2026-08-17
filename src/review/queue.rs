use std::collections::VecDeque;

use rand::RngExt;
use rusqlite::{Connection, params};

use crate::srs::{self, CardState};

const MIN_REQUEUE_GAP: usize = 3;
const MAX_ATTEMPTS: i64 = 3;
const REFRESHER_CAP: i64 = 3;
const REFRESHER_WINDOW_DAYS: i64 = 14;

const CARD_COLUMNS: &str = "id, card_type, word_id, kana_id, kanji_id, sentence_id, answer_side, interval, ease, reviews, sense_cursor";

pub enum Subject {
    Kana(i64),
    Kanji(i64),
    Word(i64),
    Sentence(i64),
    Listening(i64),
}

pub enum AnswerSide {
    Romaji,
    Meaning,
    Translation,
    Reading,
    Sentence,
}

pub struct QueuedCard {
    pub card_id: i64,
    pub subject: Subject,
    pub answer_side: AnswerSide,
    pub state: CardState,
    pub attempts: i64,
    pub sense_cursor: i64,
}

impl QueuedCard {
    pub fn schedules(&self) -> bool {
        self.attempts == 0
    }
}

fn queued_card(row: &rusqlite::Row) -> rusqlite::Result<QueuedCard> {
    let card_type: String = row.get(1)?;
    let answer_side: String = row.get(6)?;

    let subject = match card_type.as_str() {
        "katakana" | "hiragana" => Subject::Kana(row.get(3)?),
        "word" => Subject::Word(row.get(2)?),
        "kanji" => Subject::Kanji(row.get(4)?),
        "sentence_translate" => Subject::Sentence(row.get(5)?),
        "sentence_listen" => Subject::Listening(row.get(5)?),
        other => unreachable!("unknown card_type {other}"),
    };

    let answer_side = match answer_side.as_str() {
        "romaji" => AnswerSide::Romaji,
        "meaning" => AnswerSide::Meaning,
        "translation" => AnswerSide::Translation,
        "reading" => AnswerSide::Reading,
        "sentence" => AnswerSide::Sentence,
        other => unreachable!("unknown answer_side {other}"),
    };

    Ok(QueuedCard {
        card_id: row.get(0)?,
        subject,
        answer_side,
        state: CardState {
            interval: row.get(7)?,
            ease: row.get(8)?,
            reviews: row.get(9)?,
        },
        attempts: 0,
        sense_cursor: row.get(10)?,
    })
}

pub struct Queue {
    pending: VecDeque<QueuedCard>,
}

impl Queue {
    pub fn build(conn: &Connection, now: i64) -> rusqlite::Result<Queue> {
        let mut queue = Queue::rebuild(conn, now)?;

        if queue.is_empty() {
            return Ok(queue);
        }

        let window_start = now - REFRESHER_WINDOW_DAYS * srs::SECONDS_PER_DAY;
        let target = refresher_target(sessions_since(conn, window_start)?);
        for card in refreshers(conn, target)? {
            queue.insert_at_random(card, 0);
        }

        Ok(queue)
    }

    pub fn rebuild(conn: &Connection, now: i64) -> rusqlite::Result<Queue> {
        let mut stmt = conn.prepare(&format!(
            "
        SELECT {CARD_COLUMNS}
        FROM cards
        WHERE due_at <= ?1 AND interval < ?2 {audible}
        ORDER BY due_at, RANDOM()
                ",
            audible = if crate::audio::usable() {
                ""
            } else {
                "AND card_type <> 'sentence_listen'"
            }
        ))?;

        let pending = stmt
            .query_map(params![now, srs::MASTERED_INTERVAL], queued_card)?
            .collect::<Result<VecDeque<_>, _>>()?;

        Ok(Queue { pending })
    }

    fn insert_at_random(&mut self, card: QueuedCard, min_gap: usize) {
        let len = self.len();
        let index = if len <= min_gap {
            len
        } else {
            rand::rng().random_range(min_gap..=len)
        };

        self.pending.insert(index, card);
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<QueuedCard> {
        self.pending.pop_front()
    }

    pub fn requeue(&mut self, mut card: QueuedCard) {
        card.attempts += 1;
        if card.attempts >= MAX_ATTEMPTS {
            return;
        }

        self.insert_at_random(card, MIN_REQUEUE_GAP);
    }
}

pub fn due_count(conn: &Connection, now: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM cards WHERE due_at <= ?1 AND interval < ?2",
        params![now, srs::MASTERED_INTERVAL],
        |row| row.get(0),
    )
}

pub fn next_due_at(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT MIN(due_at) FROM cards WHERE interval < ?1",
        params![srs::MASTERED_INTERVAL],
        |row| row.get(0),
    )
}

fn refreshers(conn: &Connection, count: i64) -> rusqlite::Result<Vec<QueuedCard>> {
    if count == 0 {
        return Ok(Vec::new());
    }

    let mut stmt = conn.prepare(&format!(
        "
    SELECT {CARD_COLUMNS}
    FROM cards
    WHERE interval >= ?1
    ORDER BY RANDOM()
    LIMIT ?2
            "
    ))?;

    stmt.query_map(params![srs::MASTERED_INTERVAL, count], queued_card)?
        .collect()
}

fn sessions_since(conn: &Connection, since: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM sessions WHERE mode = 'flashcard' AND started_at >= ?1",
        params![since],
        |row| row.get(0),
    )
}

fn refresher_target(sessions_in_window: i64) -> i64 {
    let scaled = sessions_in_window as f64 / REFRESHER_WINDOW_DAYS as f64 * REFRESHER_CAP as f64;
    scaled.min(REFRESHER_CAP as f64).round() as i64
}
