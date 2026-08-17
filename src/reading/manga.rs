use std::io;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use crossterm::event::KeyCode;
use image::DynamicImage;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Size};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui_image::Resize;
use ratatui_image::picker::Picker;
use ratatui_image::sliced::{SignedPosition, SlicedImage, SlicedProtocol};
use rusqlite::Connection;

use crate::i18n::{t, tf};
use crate::reading::document::{Listing, Unit};
use crate::reading::library;
use crate::reading::source::Source;
use crate::ui::{screen, theme, widgets};

const TICK: Duration = Duration::from_millis(120);

static TERMINAL: OnceLock<Picker> = OnceLock::new();

fn picker() -> &'static Picker {
    TERMINAL.get_or_init(|| Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks()))
}

struct Cursor {
    selected: usize,
    offset: usize,
}

impl Cursor {
    fn step(&mut self, delta: isize, len: usize) {
        if len == 0 {
            return;
        }

        let last = len - 1;
        self.selected = self.selected.saturating_add_signed(delta).min(last);
    }
}

fn draw_chapters(
    frame: &mut Frame,
    title: &str,
    chapters: &[Listing],
    cursor: &mut Cursor,
    resume: Option<&str>,
    status: Option<&str>,
) {
    let area = widgets::panel_area(frame.area());
    let block = widgets::frame(&tf("reading.chapter.list_title", &[("title", title)]));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(2)]).areas(inner);
    let rows = body.height as usize;

    if cursor.selected < cursor.offset {
        cursor.offset = cursor.selected;
    }
    if rows > 0 && cursor.selected >= cursor.offset + rows {
        cursor.offset = cursor.selected + 1 - rows;
    }

    let mut lines = Vec::new();

    for (index, chapter) in chapters.iter().enumerate().skip(cursor.offset).take(rows) {
        let focused = index == cursor.selected;
        let read = resume.is_some_and(|last| last == chapter.reference);

        lines.push(Line::from(vec![
            Span::styled(
                if focused { "  \u{25b8}  " } else { "     " }.to_string(),
                theme::cursor(),
            ),
            Span::styled(
                chapter.title.clone(),
                if focused {
                    theme::selected()
                } else {
                    theme::panel()
                },
            ),
            Span::styled(
                if read {
                    format!("   {}", t("reading.chapter.mark"))
                } else {
                    String::new()
                },
                theme::mark(),
            ),
        ]));
    }

    if chapters.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  {}", t("reading.chapter.none")),
            theme::dim(),
        )));
    }

    frame.render_widget(Paragraph::new(lines), widgets::measure(body));
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            status
                .map(str::to_string)
                .unwrap_or_else(|| t("reading.chapter.hint")),
            theme::dim(),
        ))),
        footer,
    );
}

struct Page {
    image: Option<DynamicImage>,
    sliced: Option<SlicedProtocol>,
    tall: u16,
    built_for: u16,
    trouble: Option<String>,
    offset: u16,
}

impl Page {
    fn open(path: &Path) -> Self {
        let opened = image::ImageReader::open(path)
            .and_then(|reader| reader.with_guessed_format())
            .map_err(|error| error.to_string())
            .and_then(|reader| reader.decode().map_err(|error| error.to_string()));

        match opened {
            Ok(image) => Self {
                image: Some(image),
                sliced: None,
                tall: 0,
                built_for: 0,
                trouble: None,
                offset: 0,
            },
            Err(reason) => Self {
                image: None,
                sliced: None,
                tall: 0,
                built_for: 0,
                trouble: Some(reason),
                offset: 0,
            },
        }
    }

    fn fit(&mut self, width: u16) {
        if self.built_for == width || width == 0 {
            return;
        }

        let Some(image) = &self.image else {
            return;
        };

        let font = picker().font_size();
        let across = width as u32 * font.width.max(1) as u32;
        let down = (image.height() as u64 * across as u64 / image.width().max(1) as u64) as u32;
        let tall = down.div_ceil(font.height.max(1) as u32).max(1) as u16;

        match SlicedProtocol::new_with_resize(
            picker(),
            image.clone(),
            Size::new(width, tall),
            Resize::Scale(None),
        ) {
            Ok(sliced) => {
                self.tall = sliced.size().height;
                self.sliced = Some(sliced);
                self.built_for = width;
            }
            Err(error) => self.trouble = Some(error.to_string()),
        }
    }

    fn scroll(&mut self, delta: i32, viewport: u16) {
        let furthest = self.tall.saturating_sub(viewport);
        self.offset = (self.offset as i32 + delta).clamp(0, furthest as i32) as u16;
    }

    fn ends(&self, viewport: u16) -> bool {
        self.offset >= self.tall.saturating_sub(viewport)
    }
}

fn draw_page(frame: &mut Frame, title: &str, at: usize, total: usize, page: &mut Page) -> u16 {
    let area = widgets::panel_area(frame.area());
    let block = widgets::frame(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);

    page.fit(body.width);
    page.scroll(0, body.height);

    match (&page.sliced, &page.trouble) {
        (Some(sliced), _) => frame.render_widget(
            SlicedImage::new(sliced, SignedPosition::from((0, -(page.offset as i16)))),
            body,
        ),
        (None, Some(reason)) => frame.render_widget(
            Paragraph::new(Line::from(Span::styled(reason.clone(), theme::dim()))),
            body,
        ),
        (None, None) => {}
    }

    let reach = if page.tall > body.height {
        format!(
            "   {}",
            tf(
                "reading.chapter.scrolled",
                &[
                    (
                        "shown",
                        &(page.offset + body.height).min(page.tall).to_string()
                    ),
                    ("tall", &page.tall.to_string()),
                ],
            )
        )
    } else {
        String::new()
    };

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                tf(
                    "reading.chapter.page_of",
                    &[
                        ("page", &(at + 1).to_string()),
                        ("total", &total.to_string()),
                    ],
                ),
                theme::title(),
            ),
            Span::styled(reach, theme::mark()),
            Span::styled(
                format!("   {}", t("reading.chapter.page_hint")),
                theme::dim(),
            ),
        ])),
        footer,
    );

    body.height
}

pub fn view(title: &str, units: &[Unit]) -> io::Result<()> {
    let paths: Vec<&Path> = units
        .iter()
        .filter_map(|unit| match unit {
            Unit::Image(path) => Some(path.as_path()),
            _ => None,
        })
        .collect();

    if paths.is_empty() {
        return Ok(());
    }

    let mut at = 0;
    let mut page = Page::open(paths[0]);
    let mut viewport = 0;

    loop {
        screen::draw(|frame| viewport = draw_page(frame, title, at, paths.len(), &mut page))?;

        let step = viewport.max(1) as i32;
        let mut turned = None;

        match screen::key(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(()),
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => page.scroll(1, viewport),
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => page.scroll(-1, viewport),
            Some(KeyCode::PageDown) | Some(KeyCode::Char(' ')) => {
                if page.ends(viewport) && at + 1 < paths.len() {
                    turned = Some(at + 1);
                } else {
                    page.scroll(step, viewport);
                }
            }
            Some(KeyCode::PageUp) => page.scroll(-step, viewport),
            Some(KeyCode::Right) => {
                if at + 1 < paths.len() {
                    turned = Some(at + 1);
                }
            }
            Some(KeyCode::Left) => {
                if at > 0 {
                    turned = Some(at - 1);
                }
            }
            Some(KeyCode::Home) => page.offset = 0,
            Some(KeyCode::End) => page.scroll(i32::from(page.tall), viewport),
            _ => {}
        }

        if let Some(next) = turned {
            at = next;
            page = Page::open(paths[at]);
        }
    }
}

pub fn series(
    conn: &Connection,
    source: &dyn Source,
    listing: &Listing,
    lang: &str,
) -> io::Result<()> {
    let document_id = library::shortcut(conn, source, listing, lang).ok();
    let mut cursor = Cursor {
        selected: 0,
        offset: 0,
    };

    let mut status = Some(t("reading.fetching"));
    screen::draw(|frame| {
        draw_chapters(
            frame,
            &listing.title,
            &[],
            &mut cursor,
            None,
            status.as_deref(),
        )
    })?;

    let chapters = match source.chapters(&listing.reference) {
        Ok(found) => {
            status = None;
            found
        }
        Err(error) => {
            status = Some(error.to_string());
            Vec::new()
        }
    };

    let mut resume = document_id
        .and_then(|id| library::document(conn, id).ok())
        .and_then(|row| row.last_chapter);

    if let Some(last) = &resume
        && let Some(at) = chapters
            .iter()
            .position(|chapter| &chapter.reference == last)
    {
        cursor.selected = at;
    }

    loop {
        screen::draw(|frame| {
            draw_chapters(
                frame,
                &listing.title,
                &chapters,
                &mut cursor,
                resume.as_deref(),
                status.as_deref(),
            )
        })?;

        match screen::key(TICK)? {
            Some(KeyCode::Char('q')) | Some(KeyCode::Esc) => return Ok(()),
            Some(KeyCode::Down) | Some(KeyCode::Char('j')) => cursor.step(1, chapters.len()),
            Some(KeyCode::Up) | Some(KeyCode::Char('k')) => cursor.step(-1, chapters.len()),
            Some(KeyCode::Enter) => {
                let Some(chapter) = chapters.get(cursor.selected) else {
                    continue;
                };

                status = Some(t("reading.fetching"));
                screen::draw(|frame| {
                    draw_chapters(
                        frame,
                        &listing.title,
                        &chapters,
                        &mut cursor,
                        resume.as_deref(),
                        status.as_deref(),
                    )
                })?;

                match source.pages(&listing.reference, &chapter.reference) {
                    Ok(fetched) => {
                        status = None;

                        if let Some(id) = document_id {
                            let _ = library::set_chapter(
                                conn,
                                id,
                                &chapter.reference,
                                cursor.selected as i64,
                            );
                            resume = Some(chapter.reference.clone());
                        }

                        view(&chapter.title, &fetched.units)?;
                    }
                    Err(error) => status = Some(error.to_string()),
                }
            }
            _ => {}
        }
    }
}
