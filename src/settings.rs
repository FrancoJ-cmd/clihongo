use std::sync::RwLock;
use std::time::Duration;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use rusqlite::{Connection, OptionalExtension, params};

use crate::i18n::{self, FALLBACK_LANGUAGE, t};
use crate::ui::{help, screen, theme, widgets};

const LANGUAGE: &str = "language";
const THEME: &str = "theme";
const SHOW_ROMAJI: &str = "show_romaji";
const SHOW_HELP: &str = "show_help";
const KANA_INPUT: &str = "kana_input";
const POST_ITS: &str = "post_its";
const AUDIO: &str = "audio";
const DAILY_SUGGESTION: &str = "daily_suggestion";

const DEFAULT_DAILY_SUGGESTION: i64 = 20;
const MIN_DAILY_SUGGESTION: i64 = 1;
const MAX_DAILY_SUGGESTION: i64 = 200;
const DAILY_STEP: i64 = 5;

const TICK: Duration = Duration::from_millis(120);
const ENTRY_COUNT: usize = 8;
const LABEL_WIDTH: usize = 20;

#[derive(Clone)]
pub struct Settings {
    pub language: String,
    pub theme: String,
    pub show_romaji: bool,
    pub show_help: bool,
    pub kana_input: bool,
    pub post_its: bool,
    pub audio: bool,
    pub daily_suggestion: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: FALLBACK_LANGUAGE.to_string(),
            theme: theme::THEMES[0].name.to_string(),
            show_romaji: true,
            show_help: true,
            kana_input: true,
            post_its: true,
            audio: true,
            daily_suggestion: DEFAULT_DAILY_SUGGESTION,
        }
    }
}

static SETTINGS: RwLock<Option<Settings>> = RwLock::new(None);

fn read(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |row| row.get(0),
    )
    .optional()
}

fn write(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;

    Ok(())
}

pub fn load(conn: &Connection) -> rusqlite::Result<()> {
    let defaults = Settings::default();

    let settings = Settings {
        language: read(conn, LANGUAGE)?.unwrap_or(defaults.language),
        theme: read(conn, THEME)?.unwrap_or(defaults.theme),
        show_romaji: read(conn, SHOW_ROMAJI)?
            .map(|value| value == "true")
            .unwrap_or(defaults.show_romaji),
        kana_input: read(conn, KANA_INPUT)?
            .and_then(|value| value.parse().ok())
            .unwrap_or(defaults.kana_input),
        show_help: read(conn, SHOW_HELP)?
            .map(|value| value == "true")
            .unwrap_or(defaults.show_help),
        post_its: read(conn, POST_ITS)?
            .and_then(|value| value.parse().ok())
            .unwrap_or(defaults.post_its),
        audio: read(conn, AUDIO)?
            .and_then(|value| value.parse().ok())
            .unwrap_or(defaults.audio),
        daily_suggestion: read(conn, DAILY_SUGGESTION)?
            .and_then(|value| value.parse().ok())
            .unwrap_or(defaults.daily_suggestion),
    };

    i18n::load(&settings.language);
    theme::load(&settings.theme);
    help::set(settings.show_help);

    if let Ok(mut slot) = SETTINGS.write() {
        *slot = Some(settings);
    }

    Ok(())
}

fn current() -> Settings {
    SETTINGS
        .read()
        .ok()
        .and_then(|slot| slot.clone())
        .unwrap_or_default()
}

pub fn language() -> String {
    current().language
}

pub fn show_romaji() -> bool {
    current().show_romaji
}

pub fn kana_input() -> bool {
    current().kana_input
}

pub fn post_its() -> bool {
    current().post_its
}

pub fn audio() -> bool {
    current().audio
}

pub fn set_post_its(conn: &Connection, enabled: bool) -> rusqlite::Result<()> {
    write(conn, POST_ITS, &enabled.to_string())?;
    load(conn)
}

pub fn set_kana_input(conn: &Connection, enabled: bool) -> rusqlite::Result<()> {
    write(conn, KANA_INPUT, &enabled.to_string())?;
    load(conn)
}

pub fn daily_suggestion() -> i64 {
    current().daily_suggestion
}

pub fn flush_help(conn: &Connection) -> rusqlite::Result<()> {
    let visible = help::visible();
    if visible == current().show_help {
        return Ok(());
    }

    write(conn, SHOW_HELP, &visible.to_string())?;
    load(conn)
}

fn language_name(code: &str) -> String {
    let key = format!("language.{code}");
    let name = t(&key);

    if name == key {
        code.to_string()
    } else {
        format!("{name} ({code})")
    }
}

fn theme_name(name: &str) -> String {
    let key = format!("theme.{name}");
    let label = t(&key);

    if label == key {
        name.to_string()
    } else {
        label
    }
}

fn cycle(values: &[String], active: &str, forward: bool) -> String {
    let Some(index) = values.iter().position(|value| value == active) else {
        return values.first().cloned().unwrap_or_default();
    };

    let next = if forward {
        (index + 1) % values.len()
    } else {
        (index + values.len() - 1) % values.len()
    };

    values[next].clone()
}

fn row(label: &str, value: &str, focused: bool, pulse: bool) -> Line<'static> {
    let marker = if focused && pulse { "\u{25b8}" } else { " " };

    Line::from(vec![
        Span::styled(format!("  {marker}  "), theme::cursor()),
        Span::styled(format!("{label:<LABEL_WIDTH$}"), theme::panel()),
        Span::styled(
            value.to_string(),
            if focused {
                theme::selected()
            } else {
                theme::dim()
            },
        ),
    ])
}

fn draw(frame: &mut Frame, settings: &Settings, selected: usize, phase: usize) {
    let area = widgets::panel_area(frame.area());
    let panel = widgets::frame(&t("settings.title"));
    let inner = panel.inner(area);
    frame.render_widget(panel, area);

    let [list, hint, footer] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(2),
        Constraint::Length(1),
    ])
    .areas(inner);

    let pulse = (phase / 4).is_multiple_of(2);
    let romaji = if settings.show_romaji {
        t("settings.romaji.on")
    } else {
        t("settings.romaji.off")
    };

    frame.render_widget(
        Paragraph::new(vec![
            Line::default(),
            row(
                &t("settings.language.label"),
                &language_name(&settings.language),
                selected == 0,
                pulse,
            ),
            row(
                &t("settings.theme.label"),
                &theme_name(&settings.theme),
                selected == 1,
                pulse,
            ),
            row(&t("settings.romaji.label"), &romaji, selected == 2, pulse),
            row(
                &t("settings.help.label"),
                &if settings.show_help {
                    t("settings.romaji.on")
                } else {
                    t("settings.romaji.off")
                },
                selected == 3,
                pulse,
            ),
            row(
                &t("settings.kana.label"),
                &if settings.kana_input {
                    t("settings.romaji.on")
                } else {
                    t("settings.romaji.off")
                },
                selected == 4,
                pulse,
            ),
            row(
                &t("settings.postits.label"),
                &if settings.post_its {
                    t("settings.romaji.on")
                } else {
                    t("settings.romaji.off")
                },
                selected == 5,
                pulse,
            ),
            row(
                &t("settings.audio.label"),
                &if settings.audio {
                    t("settings.romaji.on")
                } else {
                    t("settings.romaji.off")
                },
                selected == 6,
                pulse,
            ),
            row(
                &t("settings.daily.label"),
                &settings.daily_suggestion.to_string(),
                selected == 7,
                pulse,
            ),
        ]),
        list,
    );

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("  {}", t("settings.language.hint")),
            theme::dim(),
        ))),
        hint,
    );

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(t("settings.hint"), theme::dim()))),
        footer,
    );
}

fn adjust(
    conn: &Connection,
    settings: &Settings,
    selected: usize,
    forward: bool,
) -> rusqlite::Result<()> {
    match selected {
        0 => {
            let languages = i18n::available();
            let next = cycle(&languages, &settings.language, forward);
            write(conn, LANGUAGE, &next)?;
        }
        1 => {
            let themes: Vec<String> = theme::names().iter().map(|name| name.to_string()).collect();
            let next = cycle(&themes, &settings.theme, forward);
            write(conn, THEME, &next)?;
        }
        2 => write(conn, SHOW_ROMAJI, &(!settings.show_romaji).to_string())?,
        3 => write(conn, SHOW_HELP, &(!settings.show_help).to_string())?,
        4 => write(conn, KANA_INPUT, &(!settings.kana_input).to_string())?,
        5 => write(conn, POST_ITS, &(!settings.post_its).to_string())?,
        6 => write(conn, AUDIO, &(!settings.audio).to_string())?,
        7 => {
            let step = if forward { DAILY_STEP } else { -DAILY_STEP };
            let next = (settings.daily_suggestion + step)
                .clamp(MIN_DAILY_SUGGESTION, MAX_DAILY_SUGGESTION);
            write(conn, DAILY_SUGGESTION, &next.to_string())?;
        }
        _ => {}
    }

    load(conn)
}

pub fn run(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let mut selected = 0;
    let mut phase = 0;

    loop {
        let settings = current();
        screen::draw(|frame| draw(frame, &settings, selected, phase))?;
        phase += 1;

        match screen::key(TICK)? {
            Some(KeyCode::Esc) | Some(KeyCode::Char('q')) => return Ok(()),
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => {
                selected = (selected + ENTRY_COUNT - 1) % ENTRY_COUNT;
            }
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => {
                selected = (selected + 1) % ENTRY_COUNT;
            }
            Some(KeyCode::Right) | Some(KeyCode::Enter) | Some(KeyCode::Char('l')) => {
                adjust(conn, &settings, selected, true)?;
            }
            Some(KeyCode::Left) | Some(KeyCode::Char('h')) => {
                adjust(conn, &settings, selected, false)?;
            }
            _ => {}
        }
    }
}
