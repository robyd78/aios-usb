// src/main.rs

mod app;
mod devices;
mod ui;
mod flash;
mod iso;
mod notify;


use std::{env, error::Error, io, path::PathBuf};

use app::{App, Screen};
use devices::detect_devices;

use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

fn main() -> Result<(), Box<dyn Error>> {
    // Optional ISO argument: aios-usb /path/to/image.iso
    let iso_arg: Option<PathBuf> = env::args().nth(1).map(PathBuf::from);

    let devices = detect_devices();
    let mut app = App::new(devices);

    // If CLI ISO is provided, use it; otherwise, we'll show the ISO picker
    // if we found any ISOs.
    if let Some(path) = iso_arg {
        app.selected_iso = Some(path);
    } else if !app.isos.is_empty() {
        app.screen = Screen::IsoPicker;
    }

    // Set up terminal UI
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = run_app(&mut terminal, &mut app);

    // Tear down terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        eprintln!("error: {err:?}");
    }

    // Dump log lines so the user can see what happened after exit.
    for line in app.log {
        eprintln!("[aios-usb] {line}");
    }

    Ok(())
}

fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
) -> anyhow::Result<()> {
    loop {
        terminal.draw(|f| ui::draw(f, app))?;

        if app.should_quit {
            break;
        }

        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                match app.screen {
                    Screen::IsoPicker => match key.code {
                        KeyCode::Char('q') => app.should_quit = true,
                        KeyCode::Down => app.next_iso(),
                        KeyCode::Up => app.prev_iso(),
                        KeyCode::Enter => app.choose_iso(),
                        _ => {}
                    },
                    Screen::DevicePicker => match key.code {
                        KeyCode::Char('q') => app.should_quit = true,
                        KeyCode::Down => app.next_device(),
                        KeyCode::Up => app.prev_device(),
                        KeyCode::Enter => app.select_device(),
                        KeyCode::Char('i') => app.screen = Screen::IsoPicker,

                        _ => {}
                    },
                    Screen::Confirm => match key.code {
                        KeyCode::Char('q') => app.should_quit = true,
                        KeyCode::Esc => app.cancel_confirm(),
                        KeyCode::Enter => app.confirm_flash(),
                        _ => {}
                    },
                    Screen::Flashing => {
                        // Optional: ignore keys during flashing, or allow 'q' to abort UI only.
                        if let KeyCode::Char('q') = key.code {
                            // Only exits UI; dd keeps running in background until it's done.
                            app.should_quit = true;
                        }
                    }
                    Screen::Done => match key.code {
                        KeyCode::Char('q') | KeyCode::Enter | KeyCode::Esc => {
                            app.should_quit = true
                        }
                        _ => {}
                    },
                }
            }
        }

        // Tick flashing animation & state machine.
        if let Screen::Flashing = app.screen {
            app.tick_flashing();
        }
    }

    Ok(())
}
