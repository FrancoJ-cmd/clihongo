use std::io;
use std::path::{Path, PathBuf};

use crate::exam::format::{self, FILE_NAME};
use crate::exam::screen;
use crate::i18n::{t, tf};
use crate::ui::picker;
use crate::utils::paths::exams_dir;

pub fn holds_exam(folder: &Path) -> bool {
    folder.join(FILE_NAME).is_file()
}

pub fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;

    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let target = to.join(entry.file_name());

        if entry.file_type()?.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }

    Ok(())
}

pub fn free_name(root: &Path, wanted: &str) -> PathBuf {
    let stem = if wanted.is_empty() { "exam" } else { wanted };

    if !root.join(stem).exists() {
        return root.join(stem);
    }

    for suffix in 2..100 {
        let candidate = root.join(format!("{stem}-{suffix}"));
        if !candidate.exists() {
            return candidate;
        }
    }

    root.join(format!("{stem}-{}", crate::utils::time::now_unix()))
}

const IMAGES: [&str; 4] = ["png", "jpg", "jpeg", "gif"];

fn media_kinds() -> &'static [&'static str] {
    static ALL: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();

    ALL.get_or_init(|| {
        let mut kinds = format::PLAYABLE.to_vec();
        kinds.extend_from_slice(&IMAGES);
        kinds
    })
}

fn media_folder(path: &Path) -> &'static str {
    let image = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .is_some_and(|extension| IMAGES.contains(&extension.as_str()));

    if image { "images" } else { "audio" }
}

pub fn add_media(exam: &Path) -> io::Result<Option<String>> {
    let Some(chosen) = picker::choose(
        &t("picker.media_title"),
        picker::Want::File(media_kinds()),
        holds_exam,
    )?
    else {
        return Ok(None);
    };

    add_media_from(exam, &chosen).map(Some)
}

pub fn add_media_from(exam: &Path, chosen: &Path) -> io::Result<String> {
    let name = chosen
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::other("that file has no usable name"))?;

    let folder = media_folder(chosen);
    let into = exam.join(folder);
    std::fs::create_dir_all(&into)?;
    std::fs::copy(chosen, into.join(name))?;

    Ok(format!("{folder}/{name}"))
}

fn spawn_editor(path: &Path) -> io::Result<()> {
    use std::process::Command;

    if let Some(editor) = std::env::var_os("VISUAL").or_else(|| std::env::var_os("EDITOR"))
        && !editor.is_empty()
    {
        return Command::new(editor).arg(path).status().map(|_| ());
    }

    #[cfg(target_os = "windows")]
    let mut command = Command::new("notepad");
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg("-t");
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = Command::new("xdg-open");

    command.arg(path).status().map(|_| ())
}

pub fn edit(exam: &Path) -> io::Result<()> {
    let file = exam.join(FILE_NAME);

    crate::ui::screen::restore();
    let outcome = spawn_editor(&file);
    crate::ui::screen::init();

    if let Err(error) = outcome {
        screen::notice(&tf(
            "exam.install.no_editor",
            &[("error", &error.to_string())],
        ))?;
        return Ok(());
    }

    if let Err(problems) = format::load(exam) {
        screen::rejected(exam, &problems)?;
    }

    Ok(())
}

pub fn add() -> io::Result<Option<String>> {
    let Some(chosen) = picker::choose(&t("picker.title"), picker::Want::Folder, holds_exam)? else {
        return Ok(None);
    };

    let loaded = match format::load(&chosen) {
        Ok(loaded) => loaded,
        Err(problems) => {
            screen::rejected(&chosen, &problems)?;
            return Ok(None);
        }
    };

    let questions = crate::exam::library::questions(&loaded);
    let title = loaded.exam.exam.title.clone();
    let id = loaded.exam.exam.id.clone();

    if !screen::confirm_import(&title, loaded.exam.paper.len(), questions, &chosen)? {
        return Ok(None);
    }

    let root = exams_dir().map_err(|error| io::Error::other(error.to_string()))?;
    std::fs::create_dir_all(&root)?;

    let destination = free_name(&root, &id);
    copy_tree(&chosen, &destination)?;

    if let Err(problems) = format::load(&destination) {
        let _ = std::fs::remove_dir_all(&destination);
        screen::rejected(&destination, &problems)?;
        return Ok(None);
    }

    if screen::confirm_removal(&chosen)? {
        match std::fs::remove_dir_all(&chosen) {
            Ok(()) => screen::notice(&tf("exam.install.removed", &[("title", &title)]))?,
            Err(error) => {
                screen::notice(&tf("exam.install.kept", &[("error", &error.to_string())]))?;
            }
        }
    }

    Ok(Some(title))
}
