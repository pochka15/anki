mod cards;
mod form;
mod overlays;
mod park;
mod shortcuts;

use self::cards::draw_cards;
use self::overlays::{draw_confirm, draw_entry, draw_picker};
use self::park::draw_park_dialog;
use self::shortcuts::shortcuts_line;
use super::app::{App, Overlay};
use super::text::{Kind, clip};
use crate::backend::http::Transport;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Padding, Paragraph, Wrap};

const ACCENT: Color = Color::Cyan;
const FADED: Color = Color::Indexed(240);

fn block(title: &str, focused: bool) -> Block<'static> {
    let border = if focused {
        Style::new().fg(ACCENT)
    } else {
        Style::new().dim()
    };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(border)
        .title(format!(" {title} "))
}

fn key_span(key: &str) -> Span<'static> {
    Span::styled(format!("[{key}]"), Style::new().fg(ACCENT).bold())
}

fn actions_line(actions: &[(&str, &str)]) -> Line<'static> {
    let mut spans = vec![];
    for (key, label) in actions {
        spans.push(key_span(key));
        spans.push(Span::raw(format!(" {label}  ")));
    }
    Line::from(spans)
}

fn kind_style(kind: Kind) -> Style {
    match kind {
        Kind::Info => Style::new(),
        Kind::Warn => Style::new().fg(Color::Yellow),
        Kind::Error => Style::new().fg(Color::Red),
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

pub fn draw<T: Transport + 'static>(frame: &mut Frame, app: &App<T>) {
    let entry_height = if app.entry.is_some() { 3 } else { 0 };
    let [header, body, entry, shortcuts] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(4),
        Constraint::Length(entry_height),
        Constraint::Length(2),
    ])
    .areas(frame.area());

    draw_header(frame, app, header);
    draw_body(frame, app, body);
    if app.entry.is_some() {
        draw_entry(frame, app, entry);
    }
    frame.render_widget(
        Paragraph::new(shortcuts_line(app))
            .wrap(Wrap { trim: true })
            .dim(),
        shortcuts,
    );

    match &app.overlay {
        Some(Overlay::Picker(picker)) => draw_picker(frame, picker),
        Some(Overlay::Confirm { prompt, .. }) => draw_confirm(frame, prompt),
        None => {}
    }
}

fn draw_header<T: Transport + 'static>(frame: &mut Frame, app: &App<T>, area: Rect) {
    let name = app.collection_label();
    let width = name.chars().count() as u16 + 2;
    let [collection, status] =
        Layout::horizontal([Constraint::Length(width), Constraint::Min(10)]).areas(area);
    frame.render_widget(
        Paragraph::new(Span::styled(name, Style::new().fg(ACCENT).bold()))
            .block(Block::new().padding(Padding::left(1))),
        collection,
    );
    let (kind, text) = &app.status;
    let width = status.width.saturating_sub(2) as usize;
    frame.render_widget(
        Paragraph::new(Span::styled(clip(text, width), kind_style(*kind)))
            .block(Block::new().padding(Padding::left(2))),
        status,
    );
}

fn draw_body<T: Transport + 'static>(frame: &mut Frame, app: &App<T>, area: Rect) {
    draw_cards(frame, app, area);
    if app.park_open() {
        draw_park_dialog(frame, app, area);
    }
}
