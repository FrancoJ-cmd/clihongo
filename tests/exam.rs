mod common;

use std::path::{Path, PathBuf};

use clihongo::exam::format::{self, Kind, Piece};
use clihongo::exam::results;
use clihongo::exam::session::{Given, Mode, Session};

fn shipped() -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "assets", "exam"]
        .iter()
        .collect()
}

fn parse(source: &str) -> Result<format::Loaded, Vec<format::Problem>> {
    format::parse(&shipped(), source)
}

fn reasons(problems: &[format::Problem]) -> String {
    problems
        .iter()
        .map(|problem| format!("{} — {}", problem.where_at, problem.message))
        .collect::<Vec<_>>()
        .join("; ")
}

const MINIMAL: &str = r#"
[exam]
id = "t"
title = "T"

[[paper]]
id = "p"
title = "P"

  [[paper.part]]
  number = 1

    [[paper.part.question]]
    text = "a"
    options = ["one", "two"]
    answer = 1
"#;

#[test]
fn the_shipped_example_loads_without_a_single_problem() {
    let loaded = format::load(&shipped())
        .unwrap_or_else(|problems| panic!("example exam is broken: {}", reasons(&problems)));

    assert_eq!(loaded.exam.exam.id, "example");
    assert_eq!(loaded.exam.paper.len(), 3);

    let questions: usize = loaded
        .exam
        .paper
        .iter()
        .flat_map(|paper| &paper.part)
        .map(|part| part.question.len())
        .sum();

    assert_eq!(questions, 9);

    let writing = loaded
        .exam
        .paper
        .iter()
        .flat_map(|paper| &paper.part)
        .filter(|part| part.kind == Kind::Writing)
        .count();

    assert_eq!(writing, 1, "the example should exercise the writing path");
}

#[test]
fn every_answer_in_the_example_points_at_a_real_option() {
    let loaded = format::load(&shipped()).expect("example exam");

    for paper in &loaded.exam.paper {
        for part in &paper.part {
            if part.kind == Kind::Writing {
                continue;
            }

            for (index, question) in part.question.iter().enumerate() {
                let answer = question.answer.expect("an answer");

                assert!(
                    (1..=question.options.len()).contains(&answer),
                    "{} part {} question {} answers {answer} of {}",
                    paper.id,
                    part.number,
                    index + 1,
                    question.options.len()
                );
            }
        }
    }
}

#[test]
fn an_answer_past_the_last_option_is_refused() {
    let source = MINIMAL.replace("answer = 1", "answer = 3");
    let problems = parse(&source).err().expect("should not load");

    assert!(
        reasons(&problems).contains("only 2 options"),
        "{}",
        reasons(&problems)
    );
}

#[test]
fn answers_count_from_one_so_zero_is_refused() {
    let source = MINIMAL.replace("answer = 1", "answer = 0");
    let problems = parse(&source).err().expect("should not load");

    assert!(
        reasons(&problems).contains("count from 1"),
        "{}",
        reasons(&problems)
    );
}

#[test]
fn options_and_spoken_options_cannot_both_be_set() {
    let source = MINIMAL.replace("answer = 1", "answer = 1\n    spoken_options = 3");
    let problems = parse(&source).err().expect("should not load");

    assert!(
        reasons(&problems).contains("cannot both be set"),
        "{}",
        reasons(&problems)
    );
}

#[test]
fn unbalanced_markup_names_the_question_it_is_in() {
    let source = MINIMAL.replace(r#"text = "a""#, r#"text = "the [word is never closed""#);
    let problems = parse(&source).err().expect("should not load");

    assert!(
        reasons(&problems).contains("never closed"),
        "{}",
        reasons(&problems)
    );
    assert!(
        reasons(&problems).contains("question 1"),
        "the problem should say where it is: {}",
        reasons(&problems)
    );
}

#[test]
fn a_writing_question_without_a_prompt_is_refused() {
    let source = MINIMAL
        .replace("  number = 1", "  number = 1\n  kind = \"writing\"")
        .replace("    text = \"a\"\n", "")
        .replace("    options = [\"one\", \"two\"]\n", "")
        .replace("    answer = 1\n", "    min_chars = 10\n");

    let problems = parse(&source).err().expect("should not load");

    assert!(
        reasons(&problems).contains("needs a prompt"),
        "{}",
        reasons(&problems)
    );
}

#[test]
fn min_chars_above_max_chars_is_refused() {
    let source = MINIMAL
        .replace("  number = 1", "  number = 1\n  kind = \"writing\"")
        .replace("    text = \"a\"", "    prompt = \"write\"")
        .replace("    options = [\"one\", \"two\"]\n", "")
        .replace("    answer = 1", "    min_chars = 200\n    max_chars = 80");

    let problems = parse(&source).err().expect("should not load");

    assert!(
        reasons(&problems).contains("above max_chars"),
        "{}",
        reasons(&problems)
    );
}

#[test]
fn a_missing_audio_file_is_refused_rather_than_failing_at_playback() {
    let source = MINIMAL.replace("answer = 1", "answer = 1\n    audio = \"audio/nope.mp3\"");
    let problems = parse(&source).err().expect("should not load");

    assert!(
        reasons(&problems).contains("is missing"),
        "{}",
        reasons(&problems)
    );
}

#[test]
fn an_unknown_field_is_caught_instead_of_being_ignored() {
    let source = MINIMAL.replace("answer = 1", "answer = 1\n    anwser = 2");
    let problems = parse(&source).err().expect("should not load");

    assert!(
        !problems.is_empty(),
        "a typo should not be silently dropped"
    );
}

#[test]
fn markup_splits_into_plain_underlined_and_ruby() {
    let found = format::pieces("わたしの へやは [広い]です。私{わたし}");

    let shapes: Vec<&str> = found
        .iter()
        .map(|piece| match piece {
            Piece::Plain(_) => "plain",
            Piece::Underlined(_) => "underlined",
            Piece::Ruby { .. } => "ruby",
        })
        .collect();

    assert_eq!(shapes, ["plain", "underlined", "plain", "ruby"]);

    match &found[1] {
        Piece::Underlined(run) => assert_eq!(run, "広い"),
        _ => panic!("expected the underlined span"),
    }

    match &found[3] {
        Piece::Ruby { base, reading } => {
            assert_eq!(base, "私");
            assert_eq!(reading, "わたし");
        }
        _ => panic!("expected the ruby span"),
    }
}

#[test]
fn brackets_can_be_escaped_and_plain_strips_the_markup() {
    assert_eq!(
        format::plain(r"a \[literal\] bracket"),
        "a [literal] bracket"
    );
    assert_eq!(format::plain("へやは [広い]です"), "へやは 広いです");
    assert_eq!(format::plain("私{わたし}は"), "私は");
}

#[test]
fn a_reading_that_follows_no_kanji_is_refused() {
    let source = MINIMAL.replace(r#"text = "a""#, r#"text = "ひらがな{よみ}""#);
    let problems = parse(&source).err().expect("should not load");

    assert!(
        reasons(&problems).contains("follows no kanji"),
        "{}",
        reasons(&problems)
    );
}

#[test]
fn assets_resolve_case_insensitively_so_a_mac_authored_folder_still_opens() {
    let folder: PathBuf = shipped();

    assert_eq!(
        format::resolve(&folder, "exam.toml"),
        Some(folder.join("exam.toml"))
    );
    assert_eq!(
        format::resolve(&folder, "EXAM.TOML"),
        Some(folder.join("exam.toml")),
        "a wrongly cased path should still find the file"
    );
    assert_eq!(format::resolve(&folder, "nothing-here.toml"), None);
}

#[test]
fn scoring_counts_choices_and_leaves_writing_out_of_the_ratio() {
    let loaded = format::load(&shipped()).expect("example exam");
    let mut session = Session::new(loaded, Mode::Study);

    for at in 0..session.slots.len() {
        if session.kind_of(at) == Kind::Writing {
            session.given[at] = Given::Wrote("すきな きせつは なつです。".to_string());
            continue;
        }

        let answer = session.question_of(at).answer.expect("an answer");
        session.given[at] = Given::Chose(answer - 1);
    }

    let whole = results::overall(&session);

    assert_eq!(whole.total, 8, "eight scored questions");
    assert_eq!(whole.correct, 8, "answering every one correctly");
    assert_eq!(whole.written, 1, "the writing task is counted apart");
    assert!((whole.ratio() - 1.0).abs() < f64::EPSILON);
}

#[test]
fn a_wrong_choice_is_scored_wrong() {
    let loaded = format::load(&shipped()).expect("example exam");
    let mut session = Session::new(loaded, Mode::Study);

    let first = 0;
    let answer = session.question_of(first).answer.expect("an answer");
    let wrong = if answer == 1 { 1 } else { 0 };

    session.given[first] = Given::Chose(wrong);

    assert!(!session.correct(first));
    assert_eq!(results::overall(&session).correct, 0);
}

#[test]
fn an_attempt_and_its_answers_survive_a_round_trip() {
    let conn = common::database();
    let loaded = format::load(&shipped()).expect("example exam");
    let mut session = Session::new(loaded, Mode::Exam);

    session.begin(&conn);
    assert!(session.attempt.is_some(), "the attempt should be recorded");

    let answer = session.question_of(0).answer.expect("an answer");
    session.given[0] = Given::Chose(answer - 1);
    session.finish(&conn).expect("finish");

    let (mode, finished): (String, Option<i64>) = conn
        .query_row(
            "SELECT mode, finished_at FROM exam_attempts WHERE exam_id = 'example'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("the attempt row");

    assert_eq!(mode, "exam");
    assert!(finished.is_some(), "finishing should stamp finished_at");

    let stored: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM exam_answers WHERE correct = 1",
            [],
            |row| row.get(0),
        )
        .expect("count");

    assert_eq!(stored, 1);
}

#[test]
fn plays_are_capped_in_exam_mode_and_free_in_study_mode() {
    let loaded = format::load(&shipped()).expect("example exam");
    let mut session = Session::new(loaded, Mode::Exam);

    assert_eq!(
        session.plays_left(0),
        Some(1),
        "exam mode defaults to a single play"
    );

    session.played[0] = 1;
    assert_eq!(session.plays_left(0), Some(0), "the cap is reached");

    let loaded = format::load(&shipped()).expect("example exam");
    let study = Session::new(loaded, Mode::Study);

    assert_eq!(study.plays_left(0), None, "study mode never caps");
}

#[test]
fn papers_split_into_their_own_ranges() {
    let loaded = format::load(&shipped()).expect("example exam");
    let session = Session::new(loaded, Mode::Study);

    let counts: Vec<usize> = (0..session.loaded.exam.paper.len())
        .map(|paper| session.range(paper).len())
        .collect();

    assert_eq!(counts, vec![3, 5, 1]);

    let total: usize = counts.iter().sum();
    assert_eq!(total, session.slots.len());
}

#[test]
fn a_folder_without_an_exam_file_reports_that_rather_than_panicking() {
    let problems = format::load(Path::new("/definitely/not/here"))
        .err()
        .expect("should not load");

    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].where_at, "exam.toml");
}

#[test]
fn the_underlined_span_is_the_only_underlined_thing_on_screen() {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::style::Modifier;

    use clihongo::exam::screen::{Asked, draw_question};

    clihongo::i18n::load("en");

    let loaded = format::load(&shipped()).expect("example exam");
    let part = &loaded.exam.paper[0].part[0];
    let question = &part.question[0];

    let asked = Asked {
        paper: &loaded.exam.paper[0].title,
        part: part.number,
        instructions: part.instructions.as_deref(),
        passage: None,
        text: question.text.as_deref(),
        options: &question.options,
        spoken: None,
        position: (0, part.question.len()),
        flagged: false,
        clock: None,
        chosen: None,
    };

    let mut terminal = Terminal::new(TestBackend::new(100, 32)).expect("terminal");
    terminal
        .draw(|frame| draw_question(frame, &asked, "hint", 0))
        .expect("draw");

    let underlined: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .filter(|cell| cell.modifier.contains(Modifier::UNDERLINED))
        .map(|cell| cell.symbol())
        .collect();

    assert_eq!(
        underlined, "広い",
        "only the [bracketed] span should be underlined"
    );
}

#[test]
fn a_hard_wrapped_passage_is_reflowed_into_paragraphs() {
    use clihongo::exam::screen::paragraphs;

    let found = paragraphs(
        "あさは あめでしたが、\nひるから いい てんきに なりました。\n\n海で しゃしんを とりました。\n",
    );

    assert_eq!(found.len(), 2, "a blank line starts a new paragraph");
    assert_eq!(
        found[0], "あさは あめでしたが、ひるから いい てんきに なりました。",
        "japanese lines join without a space"
    );

    let english = paragraphs("the cat sat\non the mat");
    assert_eq!(
        english[0], "the cat sat on the mat",
        "latin lines keep a space"
    );
}

#[test]
fn importing_copies_the_whole_tree_including_audio_subfolders() {
    use clihongo::exam::install::copy_tree;

    let root = std::env::temp_dir().join(format!("clihongo-copy-{}", std::process::id()));
    let from = root.join("from");
    let to = root.join("to");

    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(from.join("audio")).expect("staging");
    std::fs::write(from.join("exam.toml"), MINIMAL).expect("write exam");
    std::fs::write(from.join("audio").join("one.mp3"), b"not really audio").expect("write audio");

    copy_tree(&from, &to).expect("copy");

    assert!(to.join("exam.toml").is_file(), "exam.toml should be copied");
    assert!(
        to.join("audio").join("one.mp3").is_file(),
        "nested assets should be copied too"
    );
    assert_eq!(
        std::fs::read(to.join("audio").join("one.mp3")).expect("read"),
        b"not really audio",
        "contents should survive the copy"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn importing_twice_does_not_overwrite_the_first_copy() {
    use clihongo::exam::install::free_name;

    let root = std::env::temp_dir().join(format!("clihongo-name-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("staging");

    assert_eq!(free_name(&root, "example"), root.join("example"));

    std::fs::create_dir_all(root.join("example")).expect("first");
    assert_eq!(
        free_name(&root, "example"),
        root.join("example-2"),
        "a taken name should step aside rather than clobber"
    );

    std::fs::create_dir_all(root.join("example-2")).expect("second");
    assert_eq!(free_name(&root, "example"), root.join("example-3"));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_folder_is_only_offered_as_an_exam_when_it_holds_an_exam_file() {
    use clihongo::exam::install::holds_exam;

    assert!(holds_exam(&shipped()), "the example folder holds one");
    assert!(!holds_exam(&shipped().join("..")), "its parent does not");
}

fn bar_column(line: &str) -> Option<usize> {
    line.chars()
        .position(|glyph| glyph == '\u{2588}' || glyph == '\u{2591}')
}

fn rendered(width: u16, height: u16, session: &Session) -> Vec<String> {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    clihongo::i18n::load("en");

    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
    terminal
        .draw(|frame| clihongo::exam::report::draw_summary(frame, &[], session))
        .expect("draw");

    let buffer = terminal.backend().buffer().clone();

    (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect::<String>()
        })
        .collect()
}

#[test]
fn every_score_bar_starts_in_the_same_column() {
    let loaded = format::load(&shipped()).expect("example exam");
    let mut session = Session::new(loaded, Mode::Study);

    for at in 0..session.slots.len() {
        if session.kind_of(at) == Kind::Writing {
            session.given[at] = Given::Wrote("something".to_string());
        } else {
            session.given[at] = Given::Chose(0);
        }
    }

    let columns: Vec<usize> = rendered(110, 34, &session)
        .iter()
        .filter_map(|line| bar_column(line))
        .collect();

    assert!(
        columns.len() >= 4,
        "expected several score bars, got {columns:?}"
    );
    assert!(
        columns.windows(2).all(|pair| pair[0] == pair[1]),
        "bars should share one column, found {columns:?}"
    );
}

#[test]
fn a_long_paper_title_is_clipped_rather_than_run_over_by_its_bar() {
    let loaded = format::load(&shipped()).expect("example exam");
    let mut session = Session::new(loaded, Mode::Study);
    session.loaded.exam.paper[0].title =
        "A paper title far longer than any column could reasonably hold".to_string();
    session.given[0] = Given::Chose(0);

    let lines = rendered(110, 34, &session);
    let row = lines
        .iter()
        .find(|line| line.contains("A paper title"))
        .expect("the long title should still be drawn");

    assert!(row.contains('\u{2026}'), "it should be elided: {row:?}");
    assert!(
        row.chars().position(|glyph| glyph == '\u{2026}').unwrap() < bar_column(row).unwrap(),
        "the ellipsis must come before the bar, not overlap it: {row:?}"
    );
}

#[test]
fn the_scoring_caveat_wraps_instead_of_being_cut_off() {
    let loaded = format::load(&shipped()).expect("example exam");
    let session = Session::new(loaded, Mode::Study);

    let lines = rendered(110, 40, &session);
    let joined: String = lines.join(" ");

    assert!(
        joined.contains("would be invented"),
        "the end of the caveat should survive wrapping"
    );
}

#[test]
fn media_is_filed_by_kind_and_reported_with_a_usable_relative_path() {
    use clihongo::exam::install::add_media_from;

    let root = std::env::temp_dir().join(format!("clihongo-media-{}", std::process::id()));
    let exam = root.join("exam");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&exam).expect("staging");
    std::fs::write(root.join("clip.WAV"), b"pretend audio").expect("audio");
    std::fs::write(root.join("chart.PNG"), b"pretend image").expect("image");

    assert_eq!(
        add_media_from(&exam, &root.join("clip.WAV")).expect("copy"),
        "audio/clip.WAV"
    );
    assert_eq!(
        add_media_from(&exam, &root.join("chart.PNG")).expect("copy"),
        "images/chart.PNG"
    );

    assert!(exam.join("audio").join("clip.WAV").is_file());
    assert!(exam.join("images").join("chart.PNG").is_file());

    let _ = std::fs::remove_dir_all(&root);
}
