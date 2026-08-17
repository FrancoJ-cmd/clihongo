use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crossterm::event::KeyCode;
use directories::UserDirs;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::i18n::t;
use crate::ui::{screen, theme, widgets};

const TICK: Duration = Duration::from_millis(120);
const NAME_WIDTH: usize = 40;

#[derive(Clone, Copy)]
pub enum Want {
    Folder,
    File(&'static [&'static str]),
    Either(&'static [&'static str]),
}

struct Entry {
    path: PathBuf,
    name: String,
    folder: bool,
    marked: bool,
}

struct View {
    title: String,
    want: Want,
    folder: PathBuf,
    entries: Vec<Entry>,
    places: Vec<(String, PathBuf)>,
    selected: usize,
    offset: usize,
    phase: usize,
}

#[cfg(windows)]
fn drives() -> Vec<(String, PathBuf)> {
    ('A'..='Z')
        .map(|letter| PathBuf::from(format!("{letter}:\\")))
        .filter(|root| root.is_dir())
        .map(|root| (root.display().to_string(), root))
        .collect()
}

#[cfg(not(windows))]
fn drives() -> Vec<(String, PathBuf)> {
    Vec::new()
}

#[cfg(windows)]
fn concealed(path: &Path, name: &str) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;

    if name.starts_with('.') {
        return true;
    }

    std::fs::metadata(path)
        .map(|data| data.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn concealed(_path: &Path, name: &str) -> bool {
    name.starts_with('.')
}

fn conventional(home: &Path, names: [&str; 2]) -> Option<PathBuf> {
    names
        .iter()
        .map(|name| home.join(name))
        .find(|path| path.is_dir())
}

fn shortcuts() -> Vec<(String, PathBuf)> {
    let Some(dirs) = UserDirs::new() else {
        return drives();
    };

    let home = dirs.home_dir();
    let mut found = vec![(t("picker.home"), home.to_path_buf())];

    for (label, declared, names) in [
        (
            t("picker.desktop"),
            dirs.desktop_dir(),
            ["Desktop", "desktop"],
        ),
        (
            t("picker.downloads"),
            dirs.download_dir(),
            ["Downloads", "downloads"],
        ),
        (
            t("picker.documents"),
            dirs.document_dir(),
            ["Documents", "documents"],
        ),
    ] {
        let path = declared
            .map(Path::to_path_buf)
            .filter(|path| path.is_dir())
            .or_else(|| conventional(home, names));

        if let Some(path) = path {
            found.push((label, path));
        }
    }

    found.extend(drives());
    found
}

fn wanted(path: &Path, want: Want) -> bool {
    let (Want::File(extensions) | Want::Either(extensions)) = want else {
        return false;
    };

    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .is_some_and(|extension| extensions.contains(&extension.as_str()))
}

fn read(folder: &Path, hidden: bool, want: Want, marker: fn(&Path) -> bool) -> Vec<Entry> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };

    let mut found: Vec<Entry> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_string();

            if !hidden && concealed(&path, &name) {
                return None;
            }

            let folder = path.is_dir();
            if !folder && !wanted(&path, want) {
                return None;
            }

            Some(Entry {
                marked: folder && marker(&path),
                folder,
                name,
                path,
            })
        })
        .collect();

    found.sort_by_key(|entry| (!entry.folder, entry.name.to_lowercase()));
    found
}

fn shorten(path: &Path) -> String {
    let Some(home) = UserDirs::new().map(|dirs| dirs.home_dir().to_path_buf()) else {
        return path.display().to_string();
    };

    match path.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

fn draw(frame: &mut Frame, view: &mut View) -> usize {
    let area = widgets::panel_area(frame.area());
    let block = widgets::frame(&view.title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [head, body, legend, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(2),
        Constraint::Length(1),
    ])
    .areas(inner);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            shorten(&view.folder),
            theme::title(),
        ))),
        head,
    );

    let rows = body.height as usize;

    if view.selected < view.offset {
        view.offset = view.selected;
    }
    if rows > 0 && view.selected >= view.offset + rows {
        view.offset = view.selected + 1 - rows;
    }

    let pulse = (view.phase / 4).is_multiple_of(2);
    let mut lines = Vec::new();

    for (index, entry) in view.entries.iter().enumerate().skip(view.offset).take(rows) {
        let focused = index == view.selected;
        let marker = if focused && pulse { "\u{25b8}" } else { " " };
        let style = match (focused, entry.folder) {
            (true, _) => theme::selected(),
            (false, true) => theme::panel(),
            (false, false) => theme::dim(),
        };

        let name = if entry.folder {
            format!("{}/", entry.name)
        } else {
            entry.name.clone()
        };

        lines.push(Line::from(vec![
            Span::styled(format!("  {marker}  "), theme::cursor()),
            Span::styled(format!("{name:<NAME_WIDTH$}"), style),
            Span::styled(
                if entry.marked {
                    t("picker.holds_exam")
                } else {
                    String::new()
                },
                theme::mark(),
            ),
        ]));
    }

    if view.entries.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  {}", t("picker.empty")),
            theme::dim(),
        )));
    }

    frame.render_widget(Paragraph::new(lines), widgets::measure(body));

    let shown: Vec<Span> = view
        .places
        .iter()
        .take(9)
        .enumerate()
        .flat_map(|(index, (label, _))| {
            [
                Span::styled(format!("  [{}] ", index + 1), theme::border_active()),
                Span::styled(label.clone(), theme::dim()),
            ]
        })
        .collect();

    frame.render_widget(Paragraph::new(Line::from(shown)), legend);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            match view.want {
                Want::Folder => t("picker.hint"),
                Want::File(_) => t("picker.hint_file"),
                Want::Either(_) => t("picker.hint_either"),
            },
            theme::dim(),
        ))),
        footer,
    );

    rows
}

fn opened(title: &str, want: Want, marker: fn(&Path) -> bool) -> View {
    let places = shortcuts();
    let folder = places
        .first()
        .map(|(_, path)| path.clone())
        .unwrap_or_else(|| PathBuf::from("."));

    View {
        title: title.to_string(),
        entries: read(&folder, false, want, marker),
        folder,
        places,
        want,
        selected: 0,
        offset: 0,
        phase: 0,
    }
}

fn enter(view: &mut View, into: PathBuf, hidden: bool, marker: fn(&Path) -> bool) {
    view.entries = read(&into, hidden, view.want, marker);
    view.folder = into;
    view.selected = 0;
    view.offset = 0;
}

pub fn preview(frame: &mut Frame, want: Want, marker: fn(&Path) -> bool) {
    let mut view = opened(&t("picker.title"), want, marker);
    draw(frame, &mut view);
}

pub fn choose(title: &str, want: Want, marker: fn(&Path) -> bool) -> io::Result<Option<PathBuf>> {
    let mut view = opened(title, want, marker);
    let mut hidden = false;

    loop {
        let mut rows = 0;
        screen::draw(|frame| rows = draw(frame, &mut view))?;
        view.phase += 1;

        let last = view.entries.len().saturating_sub(1);

        match screen::key_settled(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(None),
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => {
                view.selected = view.selected.saturating_sub(1);
            }
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => {
                view.selected = (view.selected + 1).min(last);
            }
            Some(KeyCode::PageUp) => view.selected = view.selected.saturating_sub(rows.max(1)),
            Some(KeyCode::PageDown) => view.selected = (view.selected + rows.max(1)).min(last),
            Some(KeyCode::Home) => view.selected = 0,
            Some(KeyCode::End) => view.selected = last,
            Some(KeyCode::Char('.')) => {
                hidden = !hidden;
                let here = view.folder.clone();
                enter(&mut view, here, hidden, marker);
            }
            Some(KeyCode::Left) | Some(KeyCode::Char('h')) | Some(KeyCode::Backspace) => {
                if let Some(parent) = view.folder.parent().map(Path::to_path_buf) {
                    let leaving = view.folder.clone();
                    enter(&mut view, parent, hidden, marker);

                    if let Some(at) = view.entries.iter().position(|entry| entry.path == leaving) {
                        view.selected = at;
                    }
                }
            }
            Some(KeyCode::Right) | Some(KeyCode::Char('l')) | Some(KeyCode::Enter) => {
                let Some(entry) = view.entries.get(view.selected) else {
                    continue;
                };

                if !entry.folder {
                    return Ok(Some(entry.path.clone()));
                }

                let into = entry.path.clone();
                enter(&mut view, into, hidden, marker);
            }
            Some(KeyCode::Char('s')) | Some(KeyCode::Char(' ')) => {
                if let Some(entry) = view.entries.get(view.selected)
                    && match view.want {
                        Want::Folder => entry.folder,
                        Want::File(_) => !entry.folder,
                        Want::Either(_) => true,
                    }
                {
                    return Ok(Some(entry.path.clone()));
                }
            }
            Some(KeyCode::Char(digit @ '1'..='9')) => {
                let index = digit as usize - '1' as usize;
                if let Some((_, path)) = view.places.get(index) {
                    let into = path.clone();
                    enter(&mut view, into, hidden, marker);
                }
            }
            _ => {}
        }
    }
}
