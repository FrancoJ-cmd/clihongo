use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::i18n::portable;
use crate::utils::script::is_kanji;

pub const FILE_NAME: &str = "exam.toml";

pub const PLAYABLE: [&str; 5] = ["mp3", "wav", "ogg", "oga", "flac"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exam {
    pub exam: Meta,
    #[serde(default)]
    pub paper: Vec<Paper>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    pub id: String,
    pub title: String,
    pub level: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paper {
    pub id: String,
    pub title: String,
    pub minutes: Option<u32>,
    #[serde(default)]
    pub part: Vec<Part>,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Choice,
    Writing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub number: u32,
    pub instructions: Option<String>,
    #[serde(default)]
    pub kind: Kind,
    pub passage: Option<String>,
    pub passage_file: Option<String>,
    pub plays: Option<u32>,
    #[serde(default)]
    pub question: Vec<Question>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub text: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
    pub answer: Option<usize>,
    pub explanation: Option<String>,
    pub audio: Option<String>,
    pub script: Option<String>,
    pub spoken_options: Option<usize>,
    pub image: Option<String>,
    pub plays: Option<u32>,
    pub prompt: Option<String>,
    pub min_chars: Option<usize>,
    pub max_chars: Option<usize>,
    #[serde(default)]
    pub checklist: Vec<String>,
}

#[derive(Debug)]
pub struct Problem {
    pub where_at: String,
    pub message: String,
}

pub struct Loaded {
    pub folder: PathBuf,
    pub exam: Exam,
}

pub enum Piece {
    Plain(String),
    Underlined(String),
    Ruby { base: String, reading: String },
}

fn trailing_kanji(text: &mut String) -> String {
    let taken: String = text.chars().rev().take_while(is_kanji).collect();
    let base: String = taken.chars().rev().collect();

    text.truncate(text.len() - base.len());
    base
}

fn flush(plain: &mut String, pieces: &mut Vec<Piece>) {
    if !plain.is_empty() {
        pieces.push(Piece::Plain(std::mem::take(plain)));
    }
}

fn scan(text: &str) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    let mut plain = String::new();
    let mut characters = text.chars().peekable();

    while let Some(character) = characters.next() {
        match character {
            '\\' => match characters.next() {
                Some(escaped) => plain.push(escaped),
                None => return Err("a trailing backslash escapes nothing".to_string()),
            },
            '[' => {
                let mut marked = String::new();
                loop {
                    match characters.next() {
                        Some(']') => break,
                        Some(inner) => marked.push(inner),
                        None => return Err("an underline [ is never closed with ]".to_string()),
                    }
                }
                flush(&mut plain, &mut pieces);
                pieces.push(Piece::Underlined(marked));
            }
            '{' => {
                let mut reading = String::new();
                loop {
                    match characters.next() {
                        Some('}') => break,
                        Some(inner) => reading.push(inner),
                        None => return Err("a reading { is never closed with }".to_string()),
                    }
                }

                let base = trailing_kanji(&mut plain);
                if base.is_empty() {
                    return Err(format!("the reading {{{reading}}} follows no kanji"));
                }

                flush(&mut plain, &mut pieces);
                pieces.push(Piece::Ruby { base, reading });
            }
            ']' | '}' => return Err(format!("a stray {character} — escape it as \\{character}")),
            _ => plain.push(character),
        }
    }

    flush(&mut plain, &mut pieces);

    Ok(pieces)
}

pub fn pieces(text: &str) -> Vec<Piece> {
    scan(text).unwrap_or_else(|_| vec![Piece::Plain(text.to_string())])
}

pub fn plain(text: &str) -> String {
    pieces(text)
        .into_iter()
        .map(|piece| match piece {
            Piece::Plain(run) | Piece::Underlined(run) => run,
            Piece::Ruby { base, .. } => base,
        })
        .collect()
}

pub fn resolve(folder: &Path, relative: &str) -> Option<PathBuf> {
    let direct = folder.join(relative.replace('\\', "/"));
    if direct.exists() {
        return Some(direct);
    }

    let mut walked = folder.to_path_buf();

    for wanted in relative.replace('\\', "/").split('/') {
        if wanted.is_empty() || wanted == "." {
            continue;
        }

        let found = std::fs::read_dir(&walked).ok()?.flatten().find(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(wanted))
        })?;

        walked = found.path();
    }

    Some(walked)
}

struct Checker<'a> {
    folder: &'a Path,
    problems: Vec<Problem>,
}

impl<'a> Checker<'a> {
    fn fault(&mut self, where_at: &str, message: impl Into<String>) {
        self.problems.push(Problem {
            where_at: where_at.to_string(),
            message: message.into(),
        });
    }

    fn markup(&mut self, where_at: &str, label: &str, text: &str) {
        if let Err(reason) = scan(text) {
            self.fault(where_at, format!("{label}: {reason}"));
        }
    }

    fn playable(&mut self, where_at: &str, relative: &str) {
        let extension = Path::new(relative)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();

        if !PLAYABLE.contains(&extension.as_str()) {
            self.fault(
                where_at,
                format!(
                    "audio \"{relative}\" is a format clihongo cannot play — convert it to one of {}",
                    PLAYABLE.join(", ")
                ),
            );
        }
    }

    fn asset(&mut self, where_at: &str, label: &str, relative: &str) {
        match resolve(self.folder, relative) {
            None => self.fault(where_at, format!("{label} \"{relative}\" is missing")),
            Some(path) if !path.exists() => {
                self.fault(where_at, format!("{label} \"{relative}\" is missing"));
            }
            Some(path) => {
                let exact = self.folder.join(relative.replace('\\', "/"));
                if path != exact {
                    self.fault(
                        where_at,
                        format!(
                            "{label} \"{relative}\" only matches when case is ignored — it is really \"{}\"",
                            path.strip_prefix(self.folder).unwrap_or(&path).display()
                        ),
                    );
                }
            }
        }
    }
}

fn check_choice(checker: &mut Checker, where_at: &str, question: &Question) {
    match (question.options.len(), question.spoken_options) {
        (0, None) => checker.fault(where_at, "no options, and no spoken_options either"),
        (0, Some(count)) if count < 2 => {
            checker.fault(where_at, "spoken_options needs at least 2 choices");
        }
        (0, Some(_)) => {}
        (_, Some(_)) => checker.fault(where_at, "options and spoken_options cannot both be set"),
        (1, None) => checker.fault(where_at, "only one option — a question needs at least 2"),
        _ => {}
    }

    let choices = question.spoken_options.unwrap_or(question.options.len());

    match question.answer {
        None => checker.fault(where_at, "no answer"),
        Some(0) => checker.fault(where_at, "answer is 0 — answers count from 1"),
        Some(answer) if answer > choices => {
            checker.fault(
                where_at,
                format!("answer {answer} but there are only {choices} options"),
            );
        }
        Some(_) => {}
    }

    if question.text.is_none() && question.audio.is_none() {
        checker.fault(where_at, "neither text nor audio — nothing to ask");
    }

    if question.prompt.is_some() {
        checker.fault(
            where_at,
            "prompt belongs to a writing question, not this one",
        );
    }
}

fn check_writing(checker: &mut Checker, where_at: &str, question: &Question) {
    if question.prompt.is_none() {
        checker.fault(where_at, "a writing question needs a prompt");
    }

    if !question.options.is_empty() {
        checker.fault(where_at, "a writing question cannot have options");
    }

    if let (Some(low), Some(high)) = (question.min_chars, question.max_chars)
        && low > high
    {
        checker.fault(
            where_at,
            format!("min_chars {low} is above max_chars {high}"),
        );
    }
}

fn validate(folder: &Path, exam: &Exam) -> Vec<Problem> {
    let mut checker = Checker {
        folder,
        problems: Vec::new(),
    };

    if exam.exam.id.trim().is_empty() {
        checker.fault("[exam]", "id is empty");
    }

    if exam.exam.title.trim().is_empty() {
        checker.fault("[exam]", "title is empty");
    }

    if exam.paper.is_empty() {
        checker.fault("[exam]", "no papers");
    }

    let mut seen: Vec<&str> = Vec::new();

    for paper in &exam.paper {
        let at = format!("paper \"{}\"", paper.id);

        if paper.id.trim().is_empty() {
            checker.fault(&at, "id is empty");
        }

        if seen.contains(&paper.id.as_str()) {
            checker.fault(&at, "two papers share this id");
        }
        seen.push(&paper.id);

        if paper.part.is_empty() {
            checker.fault(&at, "no parts");
        }

        for part in &paper.part {
            let at = format!("{at} · part {}", part.number);

            if let Some(passage) = &part.passage {
                checker.markup(&at, "passage", passage);
            }

            if let Some(relative) = &part.passage_file {
                checker.asset(&at, "passage_file", relative);
            }

            if part.passage.is_some() && part.passage_file.is_some() {
                checker.fault(&at, "both passage and passage_file — pick one");
            }

            if part.question.is_empty() {
                checker.fault(&at, "no questions");
            }

            for (index, question) in part.question.iter().enumerate() {
                let at = format!("{at} · question {}", index + 1);

                if let Some(text) = &question.text {
                    checker.markup(&at, "text", text);
                }

                if let Some(prompt) = &question.prompt {
                    checker.markup(&at, "prompt", prompt);
                }

                for option in &question.options {
                    checker.markup(&at, "option", option);
                }

                if let Some(relative) = &question.audio {
                    checker.asset(&at, "audio", relative);
                    checker.playable(&at, relative);
                }

                match part.kind {
                    Kind::Choice => check_choice(&mut checker, &at, question),
                    Kind::Writing => check_writing(&mut checker, &at, question),
                }
            }
        }
    }

    checker.problems
}

pub fn parse(folder: &Path, source: &str) -> Result<Loaded, Vec<Problem>> {
    let mut exam: Exam = toml::from_str(&portable(source.to_string())).map_err(|error| {
        let where_at = match error.span() {
            Some(span) => {
                let line = source[..span.start.min(source.len())].lines().count();
                format!("{FILE_NAME} line {line}")
            }
            None => FILE_NAME.to_string(),
        };

        vec![Problem {
            where_at,
            message: error.message().to_string(),
        }]
    })?;

    for paper in &mut exam.paper {
        for part in &mut paper.part {
            if let Some(relative) = &part.passage_file
                && let Some(path) = resolve(folder, relative)
                && let Ok(body) = std::fs::read_to_string(&path)
            {
                part.passage = Some(portable(body));
            }
        }
    }

    let problems = validate(folder, &exam);

    if problems.is_empty() {
        Ok(Loaded {
            folder: folder.to_path_buf(),
            exam,
        })
    } else {
        Err(problems)
    }
}

pub fn load(folder: &Path) -> Result<Loaded, Vec<Problem>> {
    let path = folder.join(FILE_NAME);

    let source = std::fs::read_to_string(&path).map_err(|error| {
        vec![Problem {
            where_at: FILE_NAME.to_string(),
            message: error.to_string(),
        }]
    })?;

    parse(folder, &source)
}
