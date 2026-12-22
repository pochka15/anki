use super::{ACCENT, block, centered, key_span};
use crate::backend::http::Transport;
use crate::tui::app::{App, PickKind, Picker};
use crate::tui::text::clip;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, List, ListItem, ListState, Padding, Paragraph, Wrap};

pub(super) fn draw_entry<T: Transport + 'static>(frame: &mut Frame, app: &App<T>, area: Rect) {
    let Some(entry) = &app.entry else {
        return;
    };
    let text = entry.buffer.clone();
    frame.render_widget(
        Paragraph::new(text.clone()).block(block(&entry.label, true)),
        area,
    );
    let x = area.x + 1 + text.chars().count() as u16;
    frame.set_cursor_position((x.min(area.right().saturating_sub(2)), area.y + 1));
}

pub(super) fn draw_picker(frame: &mut Frame, picker: &Picker) {
    let area = centered(frame.area(), 60, 10);
    frame.render_widget(Clear, area);
    let title = match (picker.kind, picker.filter.is_empty()) {
        (PickKind::Card, _) => "search card",
        (PickKind::Collection, true) => "search collection · recent",
        (PickKind::Collection, false) => "search collection",
    };
    let outer = block(title, true);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    let [input, list_area] = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(inner);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("/ ", Style::new().fg(ACCENT)),
            Span::raw(picker.filter.clone()),
        ])),
        input,
    );
    frame.set_cursor_position((input.x + 2 + picker.filter.chars().count() as u16, input.y));
    let visible = picker.visible();
    let items: Vec<ListItem> = visible
        .iter()
        .map(|i| ListItem::new(clip(&i.label, list_area.width.saturating_sub(3) as usize)))
        .collect();
    let mut state = ListState::default().with_selected((!items.is_empty()).then_some(picker.cursor));
    let list = List::new(items)
        .highlight_symbol("> ")
        .highlight_style(Style::new().add_modifier(Modifier::BOLD).fg(ACCENT));
    frame.render_stateful_widget(list, list_area, &mut state);
}

pub(super) fn draw_confirm(frame: &mut Frame, prompt: &str) {
    let area = centered(frame.area(), 64, 6);
    frame.render_widget(Clear, area);
    let lines = vec![
        Line::from(Span::styled(prompt.to_string(), Style::new().fg(Color::Yellow))),
        Line::raw(""),
        Line::from(vec![
            key_span("y"),
            Span::raw(" yes   "),
            key_span("n"),
            Span::raw(" cancel"),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(block("confirm", true).padding(Padding::horizontal(1))),
        area,
    );
}
