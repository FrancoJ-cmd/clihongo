use clihongo::ui::screen;
use clihongo::{bootstrap, db, exam, menu, reading, settings, utils};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    utils::paths::init()?;
    let conn = db::init()?;
    settings::load(&conn)?;
    bootstrap::run(&conn)?;
    exam::library::install_example()?;
    reading::declared::install_shipped()?;

    screen::init();
    let outcome = menu::run(&conn);
    screen::restore();

    outcome
}
