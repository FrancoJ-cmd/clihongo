use rusqlite::Connection;

use crate::{
    learning::slides::Advance,
    review::{
        present::{Response, ask, caught_up, feedback, summary},
        question::{Question, build},
        queue::{Queue, due_count, next_due_at},
        record::{end_session, record_answer, start_session},
    },
    srs::Rating,
    utils::{romaji::reading_matches, time::now_unix},
};

#[derive(Clone, Copy)]
pub enum ReviewStatus {
    Due(i64),
    NextDue(i64),
    Nothing,
}

pub fn review_status(conn: &Connection) -> rusqlite::Result<ReviewStatus> {
    let due = due_count(conn, now_unix())?;
    if due > 0 {
        Ok(ReviewStatus::Due(due))
    } else if let Some(at) = next_due_at(conn)? {
        Ok(ReviewStatus::NextDue(at))
    } else {
        Ok(ReviewStatus::Nothing)
    }
}

fn is_correct(question: &Question, response: &Response) -> bool {
    match (question, response) {
        (Question::Typed { expected, .. }, Response::Typed(answer)) => {
            reading_matches(expected, answer)
        }
        (Question::Choice { correct, .. }, Response::Chose(answer)) => correct == answer,
        _ => unreachable!(
            "The combination of the question type and the response type are incompatible"
        ),
    }
}

pub fn run(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let mut queue = Queue::build(conn, now_unix())?;
    if queue.is_empty() {
        caught_up()?;
        return Ok(());
    }
    let session_id = start_session(conn, now_unix())?;
    let mut reviewed = 0;
    let mut skipped = 0;
    let mut correct = 0;
    while let Some(card) = queue.next() {
        let question = build(conn, &card)?;
        let response = ask(&question, queue.len() + 1)?;
        let rating = match response {
            Response::Skip => Rating::Skip,
            Response::Quit => break,
            _ => {
                if is_correct(&question, &response) {
                    Rating::Correct
                } else {
                    Rating::Wrong
                }
            }
        };

        if card.schedules() {
            reviewed += 1;
            match rating {
                Rating::Correct => correct += 1,
                Rating::Skip => skipped += 1,
                Rating::Wrong => {}
            }
        }

        record_answer(conn, &card, rating, session_id, now_unix())?;

        if let Rating::Wrong = rating {
            queue.requeue(card);
        };

        if let Advance::Quit = feedback(&question, rating)? {
            break;
        }
    }

    end_session(conn, session_id, now_unix())?;
    summary(reviewed, correct, skipped)?;
    Ok(())
}
