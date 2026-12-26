//! The REPL under the cards, for actions too rare to be worth a shortcut.

use super::{App, Kind, Target};
use crate::backend::http::Transport;
use crate::system::clipboard::Clip;
use crate::tui::text::delete_key;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

const MESSAGE_FOR: Duration = Duration::from_secs(3);
/// How much of a command has to be typed before it counts (less for a shorter command).
const MIN_TYPED: usize = 3;

pub const HELP: &str = "park · unpark [n|title] · cp-path";
pub const NO_PARK_WHILE_EDITING: &str =
    "a card is being edited: ctrl+v inserts into it, park needs editing stopped";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Park,
    Unpark,
    CopyPath,
}

const COMMANDS: [(&str, Command); 3] = [
    ("park", Command::Park),
    ("unpark", Command::Unpark),
    ("cp-path", Command::CopyPath),
];

#[derive(Default)]
pub struct Repl {
    pub focused: bool,
    pub input: String,
    /// What `park` would stash, read while `park` is typed.
    pub clip: Option<Result<Clip, String>>,
    message: Option<(Kind, String, Instant)>,
}

impl Repl {
    pub fn message(&self) -> Option<(Kind, &str)> {
        self.message
            .as_ref()
            .filter(|(_, _, at)| at.elapsed() < MESSAGE_FOR)
            .map(|(kind, text, _)| (*kind, text.as_str()))
    }

    pub fn say(&mut self, kind: Kind, text: String) {
        self.message = Some((kind, text, Instant::now()));
    }

    /// The command typed so far and its argument. Enough of a name is as good as all of it.
    pub fn command(&self) -> Option<(Command, &str)> {
        let (name, arg) = self.input.split_once(' ').unwrap_or((&self.input, ""));
        COMMANDS
            .iter()
            .find(|(full, _)| full.starts_with(name) && name.len() >= MIN_TYPED.min(full.len()))
            .map(|(_, command)| (*command, arg.trim_start()))
    }

    /// The rest of what is being typed, shown dimmed and taken with tab. `titles` are the parked ones.
    pub fn ghost(&self, titles: &[&str]) -> String {
        match self.input.split_once(' ') {
            None if self.input.is_empty() => String::new(),
            None => {
                let names = COMMANDS.iter().map(|(name, _)| *name);
                rest_of(&self.input, names)
            }
            Some(("unpark", arg)) => rest_of(arg, titles.iter().copied()),
            Some(_) => String::new(),
        }
    }

    fn complete(&mut self, titles: &[&str]) {
        let ghost = self.ghost(titles);
        self.input.push_str(&ghost);
        if self.input == "unpark" {
            self.input.push(' ');
        }
    }
}

/// What all the options starting with `typed` agree on, past `typed`.
fn rest_of<'a>(typed: &str, options: impl Iterator<Item = &'a str>) -> String {
    let common = options
        .filter(|o| o.starts_with(typed))
        .map(|o| o[typed.len()..].to_string())
        .reduce(|a, b| {
            a.chars()
                .zip(b.chars())
                .take_while(|(x, y)| x == y)
                .map(|(x, _)| x)
                .collect()
        });
    common.unwrap_or_default()
}

/// Which parked item (from 0) `unpark <arg>` means: a number, a title or the start of one.
pub fn parked_index(arg: &str, titles: &[&str]) -> Option<usize> {
    let arg = arg.trim();
    if arg.is_empty() {
        return None;
    }
    if let Some(i) = titles.iter().position(|t| *t == arg) {
        return Some(i);
    }
    if let Ok(n) = arg.parse::<usize>() {
        return n.checked_sub(1).filter(|i| *i < titles.len());
    }
    let mut matching = titles.iter().enumerate().filter(|(_, t)| t.starts_with(arg));
    match (matching.next(), matching.next()) {
        (Some((i, _)), None) => Some(i),
        _ => None,
    }
}

impl<T: Transport + 'static> App<T> {
    pub fn parked_titles(&self) -> Vec<&str> {
        self.parked.iter().map(|p| p.title.as_str()).collect()
    }

    pub(super) fn focus_repl(&mut self) {
        self.repl.focused = true;
        self.refresh_parked();
        self.read_preview();
    }

    /// Keeps the clipboard preview in step with what is typed.
    pub(super) fn read_preview(&mut self) {
        self.repl.clip = match self.repl.command() {
            Some((Command::Park, _)) if self.repl.focused && !self.editing() => {
                Some(self.engine.read_clipboard())
            }
            _ => None,
        };
    }

    pub(super) fn repl_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if delete_key(&mut self.repl.input, key) {
            return self.read_preview();
        }
        match key.code {
            KeyCode::Esc => self.repl.focused = false,
            KeyCode::Char('[') if ctrl => self.repl.focused = false,
            KeyCode::Char('v') if ctrl => return self.paste(),
            KeyCode::Char(c) if !ctrl => {
                self.repl.message = None;
                self.repl.input.push(c);
            }
            KeyCode::Tab => {
                let titles: Vec<&str> = self.parked.iter().map(|p| p.title.as_str()).collect();
                self.repl.complete(&titles);
            }
            KeyCode::Enter => return self.run_repl(),
            _ => return,
        }
        self.read_preview();
    }

    fn run_repl(&mut self) {
        if self.repl.input.trim().is_empty() {
            return;
        }
        let Some((command, arg)) = self.repl.command() else {
            let text = format!("unknown command: {}", self.repl.input.trim());
            return self.repl.say(Kind::Error, text);
        };
        let arg = arg.to_string();
        match command {
            // The input stays until the form is done with.
            Command::Park if self.editing() => self.repl.say(Kind::Error, NO_PARK_WHILE_EDITING.into()),
            Command::Park => self.stash(),
            Command::Unpark => self.unpark(&arg),
            Command::CopyPath => {
                let (kind, text) = match self.engine.path() {
                    Ok(path) => (Kind::Info, format!("copied {path}")),
                    Err(e) => (Kind::Error, e.to_string()),
                };
                self.repl.say(kind, text);
                self.clear_repl();
            }
        }
    }

    pub(super) fn clear_repl(&mut self) {
        self.repl.input.clear();
        self.repl.clip = None;
    }

    fn unpark(&mut self, arg: &str) {
        self.refresh_parked();
        if self.parked.is_empty() {
            return self.repl.say(Kind::Error, "nothing parked".into());
        }
        // No argument means all of them.
        let i = match parked_index(arg, &self.parked_titles()) {
            None if !arg.trim().is_empty() => {
                return self
                    .repl
                    .say(Kind::Error, format!("no single parked item matches '{arg}'"));
            }
            i => i,
        };
        let result = match i {
            Some(i) => self.engine.apply(Some(&(i + 1).to_string())),
            None => self.engine.apply_all(),
        };
        match result {
            Ok(text) => {
                self.repl.say(Kind::Info, text);
                self.clear_repl();
            }
            Err(e) => self.repl.say(Kind::Error, e.to_string()),
        }
        self.refresh();
    }

    /// Parks the clipboard through a form that takes the cards' place.
    pub(super) fn stash(&mut self) {
        let mut session = self.engine.park_session();
        if let Err(e) = session.read_clipboard() {
            return self.repl.say(Kind::Error, e);
        }
        let (clip, is_text) = super::form::describe(session.pending());
        self.stash = Some(session);
        self.open_form(Target::Stash, format!("parking {clip}"), is_text);
    }
}
