use super::actions_line;
use crate::backend::http::Transport;
use crate::tui::app::App;
use ratatui::text::Line;

pub(super) fn shortcuts_line<T: Transport + 'static>(app: &App<T>) -> Line<'static> {
    if app.overlay.is_some() {
        return Line::from("type to filter · up/down or ctrl+n/ctrl+p move · enter pick · esc cancel");
    }
    if app.entry.is_some() {
        return actions_line(&[("enter", "add card"), ("esc", "cancel")]);
    }
    if app.form.is_some() {
        return actions_line(&[("enter", "submit"), ("tab", "next field"), ("esc", "cancel")]);
    }
    if app.repl.focused {
        return actions_line(&[
            ("tab", "complete"),
            ("enter", "run"),
            ("ctrl+u", "clear"),
            ("esc", "back to the cards"),
        ]);
    }
    if app.park_open() {
        return actions_line(&[
            ("ctrl+v", "paste"),
            ("j/k", "move"),
            ("g/G", "first/last"),
            ("d", "drop"),
            ("enter", "apply to the card"),
            ("esc", "close park"),
            ("Q", "quit"),
        ]);
    }
    if app.editing() {
        return actions_line(&[
            ("ctrl+v", "paste"),
            ("c", "copy file path"),
            ("P", "-> to browser"),
            ("p", "<- from browser"),
            ("r", "reload"),
            ("s", "park"),
            ("2", "repl"),
            ("esc", "stop editing"),
        ]);
    }
    actions_line(&[
        ("1", "collection"),
        ("a", "add"),
        ("j/k", "move"),
        ("g/G", "first/last"),
        ("ctrl+d/u", "half page"),
        ("enter", "edit"),
        ("P", "-> to browser"),
        ("p", "<- from browser"),
        ("r", "reload"),
        ("s", "park"),
        ("2", "repl"),
        ("Q", "quit"),
    ])
}
