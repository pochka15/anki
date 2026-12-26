use super::{App, Entry, Kind, Retry, card_id};
use crate::backend::http::Transport;
use crate::tui::text::delete_key;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Lines moved by ctrl+d / ctrl+u.
const HALF_PAGE: isize = 10;

impl<T: Transport + 'static> App<T> {
    pub(super) fn normal_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('v') => self.paste(),
                KeyCode::Char('d') => self.move_cursor(HALF_PAGE),
                KeyCode::Char('u') => self.move_cursor(-HALF_PAGE),
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Char('Q') => self.quit = true,
            KeyCode::Char('1') => self.open_picker(),
            KeyCode::Char('2') => self.focus_repl(),
            KeyCode::Char('?') => self.show_shortcuts = !self.show_shortcuts,
            KeyCode::Char('/') => self.open_card_picker(),
            KeyCode::Char('a') => self.add_entry(),
            KeyCode::Enter if self.park_open() => self.apply_parked(),
            KeyCode::Char('e') | KeyCode::Enter => self.edit_cursor(),
            KeyCode::Char('P') => self.send_to_browser(),
            KeyCode::Char('p') => self.pull_from_browser(),
            KeyCode::Char('r') => {
                self.refresh();
                self.set_status(Kind::Info, "reloaded".into());
            }
            KeyCode::Char('s') => self.toggle_park(),
            KeyCode::Char('c') if self.editing() => {
                let result = self.engine.path();
                self.show(result, None);
            }
            KeyCode::Char('d') if self.park_open() => self.drop_parked(),
            KeyCode::Esc => self.escape(),
            KeyCode::Char('g') => self.move_cursor(isize::MIN),
            KeyCode::Char('G') => self.move_cursor(isize::MAX),
            KeyCode::Char('j') | KeyCode::Down => self.move_cursor(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_cursor(-1),
            _ => {}
        }
    }

    pub(super) fn move_cursor(&mut self, by: isize) {
        let (cursor, len) = if self.park_open() {
            (&mut self.park_cursor, self.parked.len())
        } else if self.editing() {
            // The edited card stays under the cursor until editing stops.
            return;
        } else {
            (&mut self.cursor, self.cards.len())
        };
        *cursor = cursor.saturating_add_signed(by).min(len.saturating_sub(1));
    }

    pub(super) fn escape(&mut self) {
        if self.park_open() {
            self.close_park();
        } else if self.editing() {
            let result = self.engine.done();
            self.show(result, None);
            self.drop_insert();
            self.refresh();
        }
    }

    pub(super) fn add_entry(&mut self) {
        self.close_park();
        self.drop_insert();
        self.entry = Some(Entry {
            label: "new card: question".into(),
            buffer: String::new(),
        });
    }

    pub(super) fn edit_cursor(&mut self) {
        let Some(id) = self.cards.get(self.cursor).and_then(card_id).map(String::from) else {
            return self.set_status(Kind::Error, "no card to edit (add one with a)".into());
        };
        self.close_park();
        self.drop_insert();
        let result = self.engine.edit(Some(&id), false);
        self.show_edit(result, Some(Retry::Edit { id }));
        self.refresh();
    }

    pub(super) fn send_to_browser(&mut self) {
        if !self.editing()
            && let Some(id) = self.cards.get(self.cursor).and_then(card_id).map(String::from)
        {
            self.engine.select_card(&id);
        }
        let result = self.engine.yank();
        self.show(result, None);
    }

    pub(super) fn pull_from_browser(&mut self) {
        self.close_park();
        self.drop_insert();
        let result = self.engine.pull();
        self.show(result, None);
        self.cursor = 0;
        self.refresh();
        self.locate_state_card();
    }

    pub(super) fn entry_key(&mut self, key: KeyEvent) {
        let Some(entry) = self.entry.as_mut() else {
            return;
        };
        if delete_key(&mut entry.buffer, key) {
            return;
        }
        match key.code {
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => entry.buffer.push(c),
            KeyCode::Esc => self.entry = None,
            KeyCode::Enter => {
                let Some(entry) = self.entry.take() else {
                    return;
                };
                let question = entry.buffer.trim().to_string();
                let result = self.engine.add(&question, false);
                self.show_edit(result, Some(Retry::Add { question }));
                self.refresh();
                self.cursor = self.cards.len().saturating_sub(1);
            }
            _ => {}
        }
    }
}
