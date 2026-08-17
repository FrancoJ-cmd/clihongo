pub mod format;
pub mod install;
pub mod library;
pub mod report;
pub mod results;
pub mod runner;
pub mod screen;
pub mod session;

use rusqlite::Connection;

use crate::exam::library::Listing;
use crate::exam::screen::Choice;
use crate::exam::session::Mode;

fn open(conn: &Connection, listing: &Listing) -> Result<(), Box<dyn std::error::Error>> {
    if listing.broken() {
        screen::problems(listing)?;
        return Ok(());
    }

    let loaded = match format::load(&listing.folder) {
        Ok(loaded) => loaded,
        Err(problems) => {
            screen::rejected(&listing.folder, &problems)?;
            return Ok(());
        }
    };

    let briefing = screen::Briefing {
        title: &loaded.exam.exam.title,
        level: loaded.exam.exam.level.as_deref(),
        description: loaded.exam.exam.description.as_deref(),
        papers: loaded
            .exam
            .paper
            .iter()
            .map(|paper| {
                (
                    paper.title.clone(),
                    paper.part.iter().map(|part| part.question.len()).sum(),
                    paper.minutes,
                )
            })
            .collect(),
    };

    let Some(timed) = screen::brief(&briefing)? else {
        return Ok(());
    };

    runner::run(conn, loaded, if timed { Mode::Exam } else { Mode::Study })?;

    Ok(())
}

pub fn run(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let mut listings = library::list();
    let mut at = 0;

    loop {
        match screen::pick(&listings, at)? {
            Choice::Back => return Ok(()),
            Choice::Add => {
                install::add()?;
                listings = library::list();
                at = 0;
            }
            Choice::Open(index) => {
                at = index;
                open(conn, &listings[index])?;
                listings = library::list();
            }
            Choice::Edit(index) => {
                at = index;
                install::edit(&listings[index].folder)?;
                listings = library::list();
            }
            Choice::AddMedia(index) => {
                at = index;
                if let Some(relative) = install::add_media(&listings[index].folder)? {
                    screen::notice(&crate::i18n::tf(
                        "exam.install.media_added",
                        &[("path", &relative)],
                    ))?;
                }
                listings = library::list();
            }
        }
    }
}
