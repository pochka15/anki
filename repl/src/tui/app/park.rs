use super::{App, Kind, Target};
use crate::backend::http::Transport;

impl<T: Transport + 'static> App<T> {
    pub(super) fn toggle_park(&mut self) {
        if self.park_open() {
            return self.close_park();
        }
        self.park = Some(self.engine.park_session());
        self.refresh_parked();
    }

    pub(super) fn drop_parked(&mut self) {
        if self.parked.is_empty() {
            return;
        }
        if let Some(park) = &self.park {
            let result = park.drop_nth(self.park_cursor + 1);
            let (kind, text) = match result {
                Ok(text) => (Kind::Info, text),
                Err(text) => (Kind::Error, text),
            };
            self.set_status(kind, text);
            self.refresh_parked();
        }
    }

    pub(super) fn apply_parked(&mut self) {
        if self.parked.is_empty() {
            return;
        }
        let result = self.engine.apply(Some(&(self.park_cursor + 1).to_string()));
        self.show(result, None);
        self.refresh_parked();
        self.refresh();
    }

    pub(super) fn close_park(&mut self) {
        if self.park.take().is_some() && self.form.as_ref().is_some_and(|f| f.target == Target::Park) {
            self.form = None;
        }
    }
}
