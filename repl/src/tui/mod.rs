//! Full-screen UI over the `Engine`.

mod app;
mod text;
mod ui;

use crate::backend::http::Transport;
use crate::engine::commands::Engine;
use ratatui::crossterm::event::{self, Event};
use std::time::{Duration, Instant};

pub use app::App;

const POLL: Duration = Duration::from_millis(250);
/// How often to check that the web has not taken the edit session over.
const TICK: Duration = Duration::from_secs(3);

pub fn run<T: Transport + 'static>(engine: Engine<T>) -> Result<(), String> {
    let mut app = App::new(engine);
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
}

fn event_loop<T: Transport + 'static>(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut App<T>,
) -> Result<(), String> {
    let mut last_tick = Instant::now();
    loop {
        terminal
            .draw(|frame| ui::draw(frame, app))
            .map_err(|e| e.to_string())?;
        if app.quit {
            return Ok(());
        }
        if event::poll(POLL).map_err(|e| e.to_string())?
            && let Event::Key(key) = event::read().map_err(|e| e.to_string())?
        {
            app.handle_key(key);
        }
        if last_tick.elapsed() >= TICK {
            app.tick();
            last_tick = Instant::now();
        }
    }
}
