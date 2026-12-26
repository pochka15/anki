use super::{App, Kind, card_id, first_line};
use crate::backend::http::Transport;
use crate::tui::text::delete_key;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// How many collections the picker lists before anything is typed.
const RECENT_SHOWN: usize = 5;

#[derive(Debug)]
pub struct PickItem {
    pub label: String,
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickKind {
    Collection,
    Card,
}

/// Collection or card picker. Collections are ordered most recently opened first.
#[derive(Debug)]
pub struct Picker {
    pub kind: PickKind,
    pub items: Vec<PickItem>,
    pub filter: String,
    pub cursor: usize,
}

impl Picker {
    pub fn visible(&self) -> Vec<&PickItem> {
        if self.filter.is_empty() {
            let shown = if self.kind == PickKind::Collection {
                RECENT_SHOWN
            } else {
                usize::MAX
            };
            return self.items.iter().take(shown).collect();
        }
        let needle = self.filter.to_lowercase();
        self.items
            .iter()
            .filter(|i| i.label.to_lowercase().contains(&needle))
            .collect()
    }
}

/// A command that was refused until the user agrees; repeated with the takeover or yes flag.
#[derive(Debug, PartialEq)]
pub enum Retry {
    Add { question: String },
    Edit { id: String },
}

#[derive(Debug)]
pub enum Overlay {
    Picker(Picker),
    Confirm { prompt: String, retry: Retry },
}

impl<T: Transport + 'static> App<T> {
    pub(super) fn open_picker(&mut self) {
        let items = match self.engine.collections() {
            Ok(items) => items,
            Err(e) => return self.set_status(Kind::Error, e),
        };
        let recent = &self.engine.state().recent;
        let mut items: Vec<PickItem> = items
            .iter()
            .map(|c| PickItem {
                label: c["name"].as_str().unwrap_or("?").to_string(),
                id: c["id"].as_str().unwrap_or("").to_string(),
            })
            .collect();
        // Stable, so collections never opened keep the server's order after the recent ones.
        items.sort_by_key(|i| recent.iter().position(|r| *r == i.id).unwrap_or(usize::MAX));
        self.overlay = Some(Overlay::Picker(Picker {
            kind: PickKind::Collection,
            items,
            filter: String::new(),
            cursor: 0,
        }));
    }

    pub(super) fn open_card_picker(&mut self) {
        if self.park_open() || self.editing() {
            return;
        }
        if self.cards.is_empty() {
            return self.set_status(Kind::Error, "no cards to search".into());
        }
        let items = self
            .cards
            .iter()
            .map(|c| PickItem {
                label: first_line(c).to_string(),
                id: card_id(c).unwrap_or("").to_string(),
            })
            .collect();
        self.overlay = Some(Overlay::Picker(Picker {
            kind: PickKind::Card,
            items,
            filter: String::new(),
            cursor: 0,
        }));
    }

    /// Puts the overlay back unless the key closed it.
    pub(super) fn overlay_key(&mut self, overlay: Overlay, key: KeyEvent) {
        match overlay {
            Overlay::Picker(mut picker) => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                match key.code {
                    KeyCode::Esc => return,
                    KeyCode::Enter => {
                        if let Some(id) = picker.visible().get(picker.cursor).map(|i| i.id.clone()) {
                            self.pick(picker.kind, &id);
                        }
                        return;
                    }
                    KeyCode::Down => picker.cursor += 1,
                    KeyCode::Char('n') if ctrl => picker.cursor += 1,
                    KeyCode::Up => picker.cursor = picker.cursor.saturating_sub(1),
                    KeyCode::Char('p') if ctrl => picker.cursor = picker.cursor.saturating_sub(1),
                    KeyCode::Char(c) if !ctrl => {
                        picker.filter.push(c);
                        picker.cursor = 0;
                    }
                    _ => {
                        if delete_key(&mut picker.filter, key) {
                            picker.cursor = 0;
                        }
                    }
                }
                picker.cursor = picker.cursor.min(picker.visible().len().saturating_sub(1));
                self.overlay = Some(Overlay::Picker(picker));
            }
            Overlay::Confirm { retry, .. } => {
                if matches!(key.code, KeyCode::Char('y' | 'Y') | KeyCode::Enter) {
                    let result = match retry {
                        Retry::Add { question } => self.engine.add(&question, true),
                        Retry::Edit { id } => self.engine.edit(Some(&id), true),
                    };
                    self.show_edit(result, None);
                    self.refresh();
                }
            }
        }
    }

    pub(super) fn pick(&mut self, kind: PickKind, id: &str) {
        if kind == PickKind::Card {
            if let Some(i) = self.position_of(id) {
                self.cursor = i;
            }
            return;
        }
        self.drop_insert();
        let result = self.engine.open(id);
        self.show(result, None);
        self.cursor = 0;
        self.refresh();
    }
}
