use super::form::form_lines;
use super::{ACCENT, FADED, block, kind_style};
use crate::backend::http::Transport;
use crate::tui::app::{App, Target, first_line};
use crate::tui::text::clip;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph};

const INDENT: usize = 4;

/// A card row per card; the form, the "inserted" message or the editing line is slotted in under the card
/// being edited, which pushes the cards below it down.
pub(super) fn draw_cards<T: Transport + 'static>(frame: &mut Frame, app: &App<T>, area: Rect) {
    let outer = block(
        &format!("cards ({})", app.cards.len()),
        !app.park_open() && !app.repl.focused,
    );
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    if app.cards.is_empty() {
        let text = if app.collection_label() == "(none)" {
            "No collection. Press 1 to pick one."
        } else {
            "No cards. Press a to add one."
        };
        return frame.render_widget(
            Paragraph::new(text)
                .dim()
                .block(Block::new().padding(Padding::left(1))),
            inner,
        );
    }

    let editing = app.editing_id();
    let width = inner.width as usize;
    let mut lines: Vec<Line> = vec![];
    // Line of the card under the cursor, line of the form's active field, and the last line of this card's block.
    let (mut cursor_line, mut block_end) = (0, 0);
    let mut active: Option<(usize, u16)> = None;
    for (i, card) in app.cards.iter().enumerate() {
        let is_cursor = i == app.cursor;
        let is_edited = editing.is_some() && editing == card["id"].as_str();
        let faded = editing.is_some() && !is_edited;
        let question = first_line(card);
        let question = if question.is_empty() {
            "(no question)"
        } else {
            question
        };
        let text = clip(&format!("{}. {question}", i + 1), width.saturating_sub(2));
        let (marker, style) = if faded {
            ("  ", Style::new().fg(FADED))
        } else if is_cursor || is_edited {
            ("> ", Style::new().add_modifier(Modifier::BOLD).fg(ACCENT))
        } else {
            ("  ", Style::new())
        };
        if is_cursor {
            cursor_line = lines.len();
        }
        lines.push(Line::from(Span::styled(format!("{marker}{text}"), style)));
        if is_cursor {
            let anchor = app.form.as_ref().filter(|f| f.target == Target::Insert);
            if let Some(form) = anchor {
                let (form_lines, line, x) = form_lines(form, width, INDENT);
                active = Some((lines.len() + line, x));
                lines.extend(form_lines);
            } else if let Some(toast) = app.toast().filter(|t| t.target == Target::Insert) {
                lines.push(indented(Span::styled(
                    toast.text.clone(),
                    kind_style(toast.kind).fg(Color::Green),
                )));
            } else if is_edited {
                lines.push(indented(Span::styled(
                    "editing: ctrl+v pastes a resource into the next $$, esc stops",
                    Style::new().fg(Color::Yellow),
                )));
            }
            block_end = lines.len() - 1;
        }
    }

    let height = inner.height as usize;
    let scroll = block_end
        .saturating_sub(height.saturating_sub(1))
        .min(cursor_line);
    frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), inner);
    if let Some((line, x)) = active {
        frame.set_cursor_position((
            (inner.x + x).min(inner.right().saturating_sub(1)),
            inner.y + line.saturating_sub(scroll) as u16,
        ));
    }
}

fn indented(span: Span<'static>) -> Line<'static> {
    Line::from(vec![Span::raw(" ".repeat(INDENT)), span])
}
