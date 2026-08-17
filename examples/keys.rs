use std::io;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

fn main() -> io::Result<()> {
    enable_raw_mode()?;
    println!("type something — Esc quits\r");

    let mut typed = String::new();

    loop {
        if !event::poll(Duration::from_millis(200))? {
            continue;
        }

        let Event::Key(pressed) = event::read()? else {
            continue;
        };

        if pressed.kind != KeyEventKind::Press {
            continue;
        }

        match pressed.code {
            KeyCode::Esc => break,
            KeyCode::Backspace => {
                typed.pop();
            }
            KeyCode::Char(character) => {
                typed.push(character);
                println!(
                    "char {character:?}  U+{:04X}  {:?}\r",
                    character as u32, pressed.modifiers
                );
            }
            other => println!("{other:?}  {:?}\r", pressed.modifiers),
        }

        println!("   buffer: {typed}\r");
    }

    disable_raw_mode()?;
    println!("\nfinal buffer: {typed}");

    Ok(())
}
