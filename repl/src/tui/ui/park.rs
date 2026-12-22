use super::form::form_lines;
use super::{ACCENT, FADED, block, centered, kind_style};
use crate::backend::http::Transport;
use crate::tui::app::{App, Target};
use crate::tui::text::clip;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::Span;
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap};

/// One box over the cards: the parked list on the left, the form for the next paste on the right.
pub(super) fn draw_park_dialog<T: Transport + 'static>(frame: &mut Frame, app: &App<T>, body: Rect) {
    frame.buffer_mut().set_style(body, Style::new().fg(FADED));
    let area = centered(body, body.width.saturating_sub(4).min(84), body.height.min(12));
    frame.render_widget(Clear, area);
    let outer = block("park", true);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    let [list, form] = Layout::horizontal([Constraint::Percentage(40), Constraint::Min(20)]).areas(inner);
    draw_parked(frame, app, list);
    draw_park_pane(frame, app, form);
}

fn heading(frame: &mut Frame, area: Rect, text: String) {
    frame.render_widget(
        Paragraph::new(Span::styled(text, Style::new().fg(ACCENT).bold())),
        area,
    );
}

fn draw_parked<T: Transport + 'static>(frame: &mut Frame, app: &App<T>, area: Rect) {
    let inner = Block::new().padding(Padding::horizontal(1)).inner(area);
    let [title, rows] = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(inner);
    heading(frame, title, format!("parked ({})", app.parked.len()));
    if app.parked.is_empty() {
        return frame.render_widget(
            Paragraph::new("Nothing parked yet.")
                .dim()
                .wrap(Wrap { trim: true }),
            rows,
        );
    }
    let width = rows.width.saturating_sub(2) as usize;
    let items: Vec<ListItem> = app
        .parked
        .iter()
        .map(|p| ListItem::new(clip(&format!("{} {} · {}", p.kind(), p.title, p.size()), width)))
        .collect();
    let mut state = ListState::default().with_selected(Some(app.park_cursor));
    let list = List::new(items)
        .highlight_symbol("> ")
        .highlight_style(Style::new().add_modifier(Modifier::BOLD).fg(ACCENT));
    frame.render_stateful_widget(list, rows, &mut state);
}

fn draw_park_pane<T: Transport + 'static>(frame: &mut Frame, app: &App<T>, area: Rect) {
    let divider = Block::new()
        .borders(Borders::LEFT)
        .border_style(Style::new().dim())
        .padding(Padding::horizontal(1));
    let inner = divider.inner(area);
    frame.render_widget(divider, area);
    let [title, rows] = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(inner);
    heading(frame, title, "paste".into());
    if let Some(form) = app.form.as_ref().filter(|f| f.target == Target::Park) {
        let (lines, line, x) = form_lines(form, rows.width as usize, 0);
        frame.render_widget(Paragraph::new(lines), rows);
        frame.set_cursor_position((
            (rows.x + x).min(rows.right().saturating_sub(1)),
            rows.y + line as u16,
        ));
    } else if let Some(toast) = app.toast().filter(|t| t.target == Target::Park) {
        frame.render_widget(
            Paragraph::new(Span::styled(
                toast.text.clone(),
                kind_style(toast.kind).fg(Color::Green),
            ))
            .wrap(Wrap { trim: true }),
            rows,
        );
    } else {
        frame.render_widget(
            Paragraph::new("Paste with ctrl+v.")
                .dim()
                .wrap(Wrap { trim: true }),
            rows,
        );
    }
}
