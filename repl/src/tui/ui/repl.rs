//! The bottom panel: the repl's input line and, under it, what enter would do.

use super::{ACCENT, block, kind_style};
use crate::backend::http::Transport;
use crate::system::clipboard::Clip;
use crate::tui::app::{App, Command, HELP, NO_PARK_WHILE_EDITING, parked_index};
use crate::tui::text::clip;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

/// Borders, the input and three lines under it.
pub(super) const HEIGHT: u16 = 6;
const PREVIEW_CHARS: usize = 50;
const PARKED_SHOWN: usize = 3;
/// A real grey: some terminals (Warp) draw the `dim` attribute like normal text.
const GREY: Color = Color::Indexed(244);

pub(super) fn draw_repl<T: Transport + 'static>(frame: &mut Frame, app: &App<T>, area: Rect) {
    let repl = &app.repl;
    let focused = repl.focused && app.form.is_none();
    let outer = block("[2] repl", focused);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let ghost = if focused {
        repl.ghost(&app.parked_titles())
    } else {
        String::new()
    };
    let prompt = "> ";
    let mut lines = vec![Line::from(vec![
        Span::styled(prompt, Style::new().fg(ACCENT).bold()),
        Span::raw(repl.input.clone()),
        Span::styled(ghost, Style::new().fg(GREY)),
    ])];
    lines.extend(below(app));
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
    if focused && app.picker.is_none() {
        let x = inner.x + (prompt.len() + repl.input.chars().count()) as u16;
        frame.set_cursor_position((x.min(inner.right().saturating_sub(1)), inner.y));
    }
}

fn faded(text: impl Into<String>) -> Line<'static> {
    Line::from(Span::styled(text.into(), Style::new().fg(GREY)))
}

/// The first characters of the clipboard on one line.
fn preview(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let start: String = flat.chars().take(PREVIEW_CHARS).collect();
    if start.len() < flat.len() {
        format!("{start}...")
    } else {
        start
    }
}

fn below<T: Transport + 'static>(app: &App<T>) -> Vec<Line<'static>> {
    let repl = &app.repl;
    if let Some((kind, text)) = repl.message() {
        let style = match kind {
            crate::tui::text::Kind::Info => Style::new().fg(Color::Green),
            other => kind_style(other),
        };
        return vec![Line::from(Span::styled(text.to_string(), style))];
    }
    if repl.input.is_empty() {
        return if repl.focused { vec![faded(HELP)] } else { vec![] };
    }
    match repl.command() {
        Some((Command::Park, _)) if app.editing() => vec![faded(NO_PARK_WHILE_EDITING)],
        Some((Command::Park, _)) => match &repl.clip {
            Some(Ok(Clip::Text(text))) => vec![faded(preview(text))],
            Some(Ok(image @ Clip::Image { .. })) => vec![faded(image.preview())],
            Some(Ok(Clip::Empty)) => vec![faded("clipboard is empty")],
            Some(Err(e)) => vec![faded(e.clone())],
            None => vec![],
        },
        Some((Command::Unpark, arg)) => parked_lines(app, arg),
        Some((Command::CopyPath, _)) => vec![faded("copies the path of the bridge file")],
        // Still on the way to a command.
        None if !repl.ghost(&[]).is_empty() => vec![faded(HELP)],
        None => vec![faded(format!("unknown command, try: {HELP}"))],
    }
}

/// The parked list around the item `unpark` would take.
fn parked_lines<T: Transport + 'static>(app: &App<T>, arg: &str) -> Vec<Line<'static>> {
    if app.parked.is_empty() {
        return vec![faded("nothing parked")];
    }
    if !app.editing() {
        return vec![faded("edit a card first (esc, then enter on a card)")];
    }
    let all = arg.trim().is_empty();
    let chosen = parked_index(arg, &app.parked_titles());
    if all && app.parked.len() > 1 {
        let titles = app.parked_titles().join(", ");
        return vec![
            Line::from(Span::styled(
                format!("enter inserts all {}, one per $$", app.parked.len()),
                Style::new().fg(ACCENT),
            )),
            faded(clip(&titles, 80)),
        ];
    }
    let chosen = chosen.or(all.then_some(0));
    let first = chosen.unwrap_or(0).saturating_sub(PARKED_SHOWN - 1);
    app.parked
        .iter()
        .enumerate()
        .skip(first)
        .take(PARKED_SHOWN)
        .map(|(i, p)| {
            let text = clip(&format!("{} {} · {}", i + 1, p.title, p.size()), 80);
            if chosen == Some(i) {
                Line::from(Span::styled(format!("> {text}"), Style::new().fg(ACCENT)))
            } else {
                faded(format!("  {text}"))
            }
        })
        .collect()
}
