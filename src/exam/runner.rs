use std::io;

use crossterm::event::KeyCode;
use rusqlite::Connection;

use crate::audio;
use crate::exam::format::{Kind, Loaded, plain, resolve};
use crate::exam::screen::{Asked, Verdict, Writing};
use crate::exam::session::{Given, Mode, Session};
use crate::exam::{report, screen};
use crate::i18n::{t, tf};
use crate::settings;
use crate::ui::screen as terminal;
use crate::utils::time::now_unix;

enum Step {
    Back,
    Forward,
    Leave,
    Quit,
}

fn clock(session: &Session) -> Option<String> {
    let deadline = session.deadline?;
    let left = (deadline - now_unix()).max(0);

    Some(tf(
        "exam.question.time",
        &[
            ("minutes", &format!("{:02}", left / 60)),
            ("seconds", &format!("{:02}", left % 60)),
        ],
    ))
}

fn expired(session: &Session) -> bool {
    session
        .deadline
        .is_some_and(|deadline| now_unix() >= deadline)
}

fn sound(session: &mut Session, at: usize) {
    let Some(relative) = session.question_of(at).audio.clone() else {
        return;
    };

    if session.plays_left(at) == Some(0) {
        return;
    }

    if let Some(path) = resolve(&session.loaded.folder, &relative) {
        audio::play(&path);
        session.played[at] += 1;
    }
}

fn choose(session: &mut Session, at: usize, chosen: usize) -> io::Result<Step> {
    session.given[at] = Given::Chose(chosen);

    if session.mode == Mode::Exam {
        return Ok(Step::Forward);
    }

    let question = session.question_of(at);
    let answer = question
        .answer
        .and_then(|answer| question.options.get(answer.saturating_sub(1)))
        .map(|option| plain(option));

    let carry_on = screen::feedback(&Verdict {
        correct: session.correct(at),
        answer: answer.as_deref(),
        explanation: question.explanation.as_deref(),
        script: question.script.as_deref(),
    })?;

    Ok(if carry_on { Step::Forward } else { Step::Quit })
}

fn ask_choice(session: &mut Session, at: usize, span: (usize, usize)) -> io::Result<Step> {
    let mut phase = 0;

    if session.question_of(at).audio.is_some() && session.played[at] == 0 {
        sound(session, at);
    }

    loop {
        if expired(session) {
            return Ok(Step::Leave);
        }

        let slot = session.slots[at];
        let paper = &session.loaded.exam.paper[slot.paper];
        let part = &paper.part[slot.part];
        let question = &part.question[slot.question];

        let asked = Asked {
            paper: &paper.title,
            part: part.number,
            instructions: part.instructions.as_deref(),
            passage: part.passage.as_deref(),
            text: question.text.as_deref(),
            options: &question.options,
            spoken: question.spoken_options,
            position: span,
            flagged: session.flagged[at],
            clock: clock(session),
            chosen: match session.given[at] {
                Given::Chose(chosen) => Some(chosen),
                _ => None,
            },
        };

        let footer = if question.audio.is_some() {
            t("exam.hint.choice_audio")
        } else {
            t("exam.hint.choice")
        };

        terminal::draw(|frame| screen::draw_question(frame, &asked, &footer, phase))?;
        phase += 1;

        let choices = session.choices(at);

        match terminal::key_settled(screen::TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(Step::Quit),
            Some(KeyCode::Char('f')) => session.flagged[at] = !session.flagged[at],
            Some(KeyCode::Char('r')) => sound(session, at),
            Some(KeyCode::Left) | Some(KeyCode::Char('h')) | Some(KeyCode::Char('p')) => {
                return Ok(Step::Back);
            }
            Some(KeyCode::Right) | Some(KeyCode::Char('l')) | Some(KeyCode::Char('n')) => {
                return Ok(Step::Forward);
            }
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => {
                let current = match session.given[at] {
                    Given::Chose(chosen) => chosen,
                    _ => 0,
                };
                session.given[at] = Given::Chose((current + choices - 1) % choices);
            }
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => {
                let current = match session.given[at] {
                    Given::Chose(chosen) => chosen + 1,
                    _ => 0,
                };
                session.given[at] = Given::Chose(current % choices);
            }
            Some(KeyCode::Enter) => {
                if let Given::Chose(chosen) = session.given[at] {
                    return choose(session, at, chosen);
                }
            }
            Some(KeyCode::Char(digit)) if digit.is_ascii_digit() => {
                let index = digit as usize - '0' as usize;
                if (1..=choices).contains(&index) {
                    return choose(session, at, index - 1);
                }
            }
            _ => {}
        }
    }
}

fn ask_writing(session: &mut Session, at: usize, span: (usize, usize)) -> io::Result<Step> {
    let slot = session.slots[at];
    let paper = &session.loaded.exam.paper[slot.paper];
    let part = &paper.part[slot.part];
    let question = &part.question[slot.question];

    let writing = Writing {
        paper: &paper.title,
        part: part.number,
        instructions: part.instructions.as_deref(),
        prompt: question.prompt.as_deref().unwrap_or_default(),
        checklist: &question.checklist,
        min_chars: question.min_chars,
        max_chars: question.max_chars,
        position: span,
        clock: clock(session),
    };

    let existing = match &session.given[at] {
        Given::Wrote(text) => text.clone(),
        _ => String::new(),
    };

    let (written, _) = screen::compose(&writing, &existing, settings::kana_input())?;
    session.given[at] = Given::Wrote(written);

    Ok(Step::Forward)
}

fn run_paper(session: &mut Session, paper: usize) -> io::Result<bool> {
    let range = session.range(paper);
    let total = range.len();

    session.deadline = match (session.mode, session.loaded.exam.paper[paper].minutes) {
        (Mode::Exam, Some(minutes)) => Some(now_unix() + minutes as i64 * 60),
        _ => None,
    };

    let mut at = range.start;

    loop {
        if at >= range.end {
            break;
        }

        let span = (at - range.start, total);

        let step = match session.kind_of(at) {
            Kind::Choice => ask_choice(session, at, span)?,
            Kind::Writing => ask_writing(session, at, span)?,
        };

        match step {
            Step::Quit => return Ok(false),
            Step::Leave => break,
            Step::Back => at = at.saturating_sub(1).max(range.start),
            Step::Forward => at += 1,
        }
    }

    session.deadline = None;

    let unanswered = session
        .range(paper)
        .filter(|at| !session.given[*at].answered())
        .count();

    let last = paper + 1 == session.loaded.exam.paper.len();
    let title = session.loaded.exam.paper[paper].title.clone();

    screen::paper_done(&title, unanswered, last)
}

pub fn run(conn: &Connection, loaded: Loaded, mode: Mode) -> io::Result<()> {
    let mut session = Session::new(loaded, mode);

    if session.slots.is_empty() {
        return Ok(());
    }

    session.begin(conn);

    for paper in 0..session.loaded.exam.paper.len() {
        if !run_paper(&mut session, paper)? {
            break;
        }
    }

    let _ = session.finish(conn);

    report::show(conn, &session)
}
