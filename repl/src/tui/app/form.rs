use super::{App, Kind};
use crate::backend::http::Transport;
use crate::engine::card_file::PLACEHOLDER;
use crate::engine::fields::Fields;
use crate::system::clipboard::Clip;
use crate::tui::text::delete_key;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

const TOAST_FOR: Duration = Duration::from_secs(2);

/// Where a pasted resource goes, and so where its form is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Into the card being edited: the form opens under that card.
    Insert,
    /// Into the park list: the form is the right-hand pane of the park dialog.
    Park,
    /// Into the park list without the dialog: the form takes the cards' place.
    Stash,
}

pub const FIELDS: usize = 3;

#[derive(Debug)]
pub struct Form {
    pub target: Target,
    pub header: String,
    pub labels: [&'static str; FIELDS],
    pub values: [String; FIELDS],
    pub active: usize,
}

#[derive(Debug)]
pub struct Toast {
    pub target: Target,
    pub kind: Kind,
    pub text: String,
    at: Instant,
}

impl<T: Transport + 'static> App<T> {
    pub fn toast(&self) -> Option<&Toast> {
        self.toast.as_ref().filter(|t| t.at.elapsed() < TOAST_FOR)
    }

    pub(super) fn expire_toast(&mut self) {
        if self.toast.as_ref().is_some_and(|t| t.at.elapsed() >= TOAST_FOR) {
            self.toast = None;
        }
    }

    pub(super) fn drop_insert(&mut self) {
        self.insert = None;
        if self.form.as_ref().is_some_and(|f| f.target == Target::Insert) {
            self.form = None;
        }
    }

    pub(super) fn paste(&mut self) {
        if let Some(park) = self.park.as_mut() {
            let opened = park.read_clipboard().map(|()| describe(park.pending()));
            return match opened {
                Ok(clip) => self.open_form(Target::Park, format!("parking {}", clip.0), clip.1),
                Err(e) => self.set_status(Kind::Error, e),
            };
        }
        if !self.editing() {
            return self.stash();
        }
        if self.insert.is_none() {
            match self.engine.insert_session() {
                Ok(session) => self.insert = Some(session),
                Err(failure) => return self.show(Err(failure), None),
            }
        }
        let Some(session) = self.insert.as_mut() else {
            return;
        };
        let opened = session
            .read_clipboard()
            .map(|()| (describe(session.pending()), session.remaining()));
        match opened {
            Ok((clip, left)) => {
                let header = format!("inserting {} · {PLACEHOLDER} left: {left}", clip.0);
                self.open_form(Target::Insert, header, clip.1);
            }
            Err(e) => self.set_status(Kind::Error, e),
        }
    }

    pub(super) fn open_form(&mut self, target: Target, header: String, is_text: bool) {
        self.toast = None;
        self.form = Some(Form {
            target,
            header,
            labels: [
                "title",
                if is_text { "language" } else { "alt text" },
                "description",
            ],
            values: Default::default(),
            active: 0,
        });
    }

    pub(super) fn form_key(&mut self, key: KeyEvent) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if delete_key(&mut form.values[form.active], key) {
            return;
        }
        match key.code {
            KeyCode::Esc => self.cancel_form(),
            KeyCode::Enter => self.submit_form(),
            KeyCode::Tab | KeyCode::Down => form.active = (form.active + 1) % FIELDS,
            KeyCode::BackTab | KeyCode::Up => form.active = (form.active + FIELDS - 1) % FIELDS,
            KeyCode::Char(c) if !ctrl => form.values[form.active].push(c),
            _ => {}
        }
    }

    pub(super) fn cancel_form(&mut self) {
        match self.form.take().map(|f| f.target) {
            Some(Target::Insert) => {
                if let Some(s) = self.insert.as_mut() {
                    s.cancel();
                }
            }
            Some(Target::Park) => {
                if let Some(s) = self.park.as_mut() {
                    s.cancel();
                }
            }
            Some(Target::Stash) => {
                self.stash = None;
                self.clear_repl();
            }
            None => {}
        }
    }

    pub(super) fn submit_form(&mut self) {
        let Some(form) = self.form.as_ref() else {
            return;
        };
        let title = form.values[0].trim().to_string();
        if title.is_empty() {
            return self.set_status(Kind::Error, "title is required (esc cancels)".into());
        }
        let optional = |s: &str| Some(s.trim()).filter(|t| !t.is_empty()).map(String::from);
        let fields = Fields {
            title: title.clone(),
            second: optional(&form.values[1]),
            description: optional(&form.values[2]),
        };
        let target = form.target;
        let result = match target {
            Target::Insert => self.insert.as_mut().map(|s| {
                let had_placeholder = s.remaining() > 0;
                s.submit_fields(fields).map(|_| {
                    if had_placeholder {
                        format!("inserted · replaced {PLACEHOLDER} with [[{title}]]")
                    } else {
                        format!(
                            "inserted [[{title}]] · no {PLACEHOLDER} left, only added to the resource list"
                        )
                    }
                })
            }),
            Target::Park => self
                .park
                .as_mut()
                .map(|s| s.submit_fields(fields).map(|_| format!("parked · {title}"))),
            Target::Stash => self.stash.as_mut().map(|s| {
                let kind = match s.pending() {
                    Some(Clip::Image { .. }) => "image",
                    _ => "snippet",
                };
                s.submit_fields(fields)
                    .map(|_| format!("parked a {title} {kind}"))
            }),
        };
        match result {
            Some(Ok(text)) if target == Target::Stash => {
                self.form = None;
                self.stash = None;
                self.clear_repl();
                self.repl.say(Kind::Info, text);
                self.refresh_parked();
            }
            Some(Ok(text)) => {
                self.form = None;
                self.toast = Some(Toast {
                    target,
                    kind: Kind::Info,
                    text,
                    at: Instant::now(),
                });
                self.refresh_parked();
            }
            Some(Err(e)) => self.set_status(Kind::Error, e),
            None => self.form = None,
        }
    }
}

/// What the form header says about the clipboard, and whether it is text (then the second field is a language).
pub(super) fn describe(clip: Option<&Clip>) -> (String, bool) {
    match clip {
        Some(clip) => (clip.preview(), matches!(clip, Clip::Text(_))),
        None => ("nothing".into(), true),
    }
}
