//! The paste form as lines, shared by the cards list and the park dialog.

use super::ACCENT;
use crate::tui::app::{Form, Target};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

const LABEL_WIDTH: usize = 12;
const DELIMITER: &str = "| ";

/// The form as lines, the index of the active field's line and the cursor's column within them.
pub(super) fn form_lines(form: &Form, width: usize, indent: usize) -> (Vec<Line<'static>>, usize, u16) {
    let mut lines = vec![Line::from(Span::styled(
        form.header.clone(),
        Style::new().fg(ACCENT),
    ))];
    let value_width = width
        .saturating_sub(indent + LABEL_WIDTH + DELIMITER.len())
        .max(2);
    let mut column = 0;
    for (i, (label, value)) in form.labels.iter().zip(&form.values).enumerate() {
        let is_active = i == form.active;
        let shown: String = {
            let count = value.chars().count();
            value
                .chars()
                .skip(count.saturating_sub(value_width - 1))
                .collect()
        };
        if is_active {
            column = (indent + LABEL_WIDTH + DELIMITER.len() + shown.chars().count()) as u16;
        }
        let label_style = if is_active {
            Style::new().fg(ACCENT).bold()
        } else {
            Style::new().dim()
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{label:<LABEL_WIDTH$}"), label_style),
            Span::styled(DELIMITER, Style::new().fg(ACCENT)),
            Span::raw(shown),
        ]));
    }
    let verb = match form.target {
        Target::Insert => "inserts",
        Target::Park | Target::Stash => "parks",
    };
    lines.push(Line::from(
        Span::raw(format!("enter {verb} · tab next field · esc cancels")).dim(),
    ));
    let lines = lines
        .into_iter()
        .map(|l| indent_line(l, indent))
        .collect::<Vec<_>>();
    (lines, 1 + form.active, column)
}

fn indent_line(line: Line<'static>, indent: usize) -> Line<'static> {
    let mut spans = vec![Span::raw(" ".repeat(indent))];
    spans.extend(line.spans);
    Line::from(spans)
}
