//! State and key handling; drawing is in `ui/`.

mod form;
mod keys;
mod park;
mod picker;
mod repl;
#[cfg(test)]
mod tests;

pub use form::{Form, Target, Toast};
pub use picker::{Overlay, PickKind, Picker, Retry};
pub use repl::{Command, HELP, NO_PARK_WHILE_EDITING, Repl, parked_index};

use super::text::Kind;
use crate::backend::http::Transport;
use crate::engine::commands::{Engine, Failure};
use crate::engine::insert::InsertSession;
use crate::engine::park::{ParkItem, ParkSession};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use serde_json::Value;

/// The one-line input for a new card's question.
#[derive(Debug)]
pub struct Entry {
    pub label: String,
    pub buffer: String,
}

pub struct App<T: Transport + 'static> {
    engine: Engine<T>,
    pub overlay: Option<Overlay>,
    pub entry: Option<Entry>,
    pub form: Option<Form>,
    toast: Option<Toast>,
    insert: Option<InsertSession<T>>,
    park: Option<ParkSession>,
    /// The park form opened without the park dialog, from the repl or ctrl+v.
    stash: Option<ParkSession>,
    pub repl: Repl,
    /// The key hints at the bottom, toggled with `?`.
    pub show_shortcuts: bool,
    pub cards: Vec<Value>,
    pub cursor: usize,
    pub parked: Vec<ParkItem>,
    pub park_cursor: usize,
    pub status: (Kind, String),
    pub quit: bool,
}

fn one_line(text: &str) -> String {
    text.replace('\n', " · ")
}

pub fn first_line(card: &Value) -> &str {
    card["questionText"]
        .as_str()
        .unwrap_or("")
        .lines()
        .next()
        .unwrap_or("")
}

fn card_id(card: &Value) -> Option<&str> {
    card["id"].as_str()
}

impl<T: Transport + 'static> App<T> {
    pub fn new(engine: Engine<T>) -> Self {
        let mut app = App {
            engine,
            overlay: None,
            entry: None,
            form: None,
            toast: None,
            insert: None,
            park: None,
            stash: None,
            repl: Repl::default(),
            show_shortcuts: false,
            cards: vec![],
            cursor: 0,
            parked: vec![],
            park_cursor: 0,
            status: (Kind::Info, String::new()),
            quit: false,
        };
        app.refresh();
        app.locate_state_card();
        app
    }

    pub fn collection_label(&self) -> String {
        self.engine
            .state()
            .collection_name
            .clone()
            .unwrap_or_else(|| "(none)".into())
    }

    pub fn editing(&self) -> bool {
        self.engine.state().card_id.is_some()
    }

    pub fn editing_id(&self) -> Option<&str> {
        self.engine.state().card_id.as_deref()
    }

    pub fn park_open(&self) -> bool {
        self.park.is_some()
    }

    /// Reloads the cards and the parked list; the cursor stays on the same card.
    pub fn refresh(&mut self) {
        let keep = self.cards.get(self.cursor).and_then(card_id).map(String::from);
        if self.engine.state().collection_id.is_none() {
            self.cards = vec![];
        } else {
            match self.engine.cards() {
                Ok(cards) => self.cards = cards,
                // Keep what is on screen; a hiccup should not blank the list.
                Err(e) => self.set_status(Kind::Error, e),
            }
        }
        self.refresh_parked();
        if let Some(i) = keep.and_then(|id| self.position_of(&id)) {
            self.cursor = i;
        }
        self.cursor = self.cursor.min(self.cards.len().saturating_sub(1));
    }

    pub(super) fn position_of(&self, id: &str) -> Option<usize> {
        self.cards.iter().position(|c| card_id(c) == Some(id))
    }

    /// Moves the cursor to the card the saved state points at (edited, or pulled from the web).
    pub(super) fn locate_state_card(&mut self) {
        let state = self.engine.state();
        let current = state.card_id.clone().or_else(|| state.selected_id.clone());
        if let Some(i) = current.and_then(|id| self.position_of(&id)) {
            self.cursor = i;
        }
    }

    pub(super) fn refresh_parked(&mut self) {
        self.parked = self.engine.parked().unwrap_or_default();
        self.park_cursor = self.park_cursor.min(self.parked.len().saturating_sub(1));
    }

    pub(super) fn set_status(&mut self, kind: Kind, text: String) {
        if !text.is_empty() {
            self.status = (kind, text);
        }
    }

    /// Shows a command's result; a refused command that can be repeated with a flag becomes a confirm popup.
    pub(super) fn show(&mut self, result: Result<String, Failure>, retry: Option<Retry>) {
        match result {
            Ok(text) => self.set_status(Kind::Info, one_line(&text)),
            Err(failure @ Failure::NeedsTakeover { .. }) if retry.is_some() => {
                let prompt = failure.to_string();
                self.set_status(Kind::Error, prompt.clone());
                self.overlay = Some(Overlay::Confirm {
                    prompt,
                    retry: retry.unwrap(),
                });
            }
            Err(failure) => self.set_status(Kind::Error, one_line(&failure.to_string())),
        }
    }

    /// `show` for a command that starts editing: the file path after the card id is left to `cp-path`.
    pub(super) fn show_edit(&mut self, result: Result<String, Failure>, retry: Option<Retry>) {
        let result = result.map(|text| {
            let id = text.split_whitespace().next().unwrap_or("");
            format!("editing {id}")
        });
        self.show(result, retry);
    }

    /// Polled: reports a takeover of the edit session by the web.
    pub fn tick(&mut self) {
        self.expire_toast();
        self.read_preview();
        if let Some(why) = self.engine.sync_session() {
            self.drop_insert();
            self.set_status(Kind::Warn, why);
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        self.expire_toast();
        if let Some(overlay) = self.overlay.take() {
            self.overlay_key(overlay, key);
        } else if self.entry.is_some() {
            self.entry_key(key);
        } else if self.form.is_some() {
            self.form_key(key);
        } else if self.repl.focused {
            self.repl_key(key);
        } else {
            self.normal_key(key);
        }
    }
}
