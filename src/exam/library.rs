use std::path::{Path, PathBuf};

use crate::exam::format::{self, FILE_NAME, Loaded, Problem};
use crate::utils::paths::exams_dir;

const EXAMPLE_FOLDER: &str = "example";
const EXAMPLE_EXAM: &str = include_str!("../../assets/exam/exam.toml");
const EXAMPLE_GUIDE: &str = include_str!("../../assets/exam/README.md");

pub struct Listing {
    pub folder: PathBuf,
    pub id: String,
    pub title: String,
    pub level: Option<String>,
    pub papers: usize,
    pub questions: usize,
    pub problems: Vec<Problem>,
}

impl Listing {
    pub fn broken(&self) -> bool {
        !self.problems.is_empty()
    }
}

pub fn questions(loaded: &Loaded) -> usize {
    loaded
        .exam
        .paper
        .iter()
        .flat_map(|paper| &paper.part)
        .map(|part| part.question.len())
        .sum()
}

pub fn install_example() -> std::io::Result<()> {
    let Ok(root) = exams_dir() else {
        return Ok(());
    };

    let folder = root.join(EXAMPLE_FOLDER);
    std::fs::create_dir_all(&folder)?;

    let exam = folder.join(FILE_NAME);
    if !exam.exists() {
        std::fs::write(exam, EXAMPLE_EXAM)?;
    }

    let guide = folder.join("README.md");
    if !guide.exists() {
        std::fs::write(guide, EXAMPLE_GUIDE)?;
    }

    Ok(())
}

fn describe(folder: &Path) -> Listing {
    match format::load(folder) {
        Ok(loaded) => Listing {
            id: loaded.exam.exam.id.clone(),
            title: loaded.exam.exam.title.clone(),
            level: loaded.exam.exam.level.clone(),
            papers: loaded.exam.paper.len(),
            questions: questions(&loaded),
            folder: folder.to_path_buf(),
            problems: Vec::new(),
        },
        Err(problems) => Listing {
            id: String::new(),
            title: folder
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("?")
                .to_string(),
            level: None,
            papers: 0,
            questions: 0,
            folder: folder.to_path_buf(),
            problems,
        },
    }
}

pub fn list() -> Vec<Listing> {
    let Ok(root) = exams_dir() else {
        return Vec::new();
    };

    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };

    let mut found: Vec<Listing> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(FILE_NAME).is_file())
        .map(|path| describe(&path))
        .collect();

    found.sort_by(|left, right| {
        left.level
            .cmp(&right.level)
            .then_with(|| left.title.cmp(&right.title))
    });

    found
}
