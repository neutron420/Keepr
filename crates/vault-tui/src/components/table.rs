use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Cell, Row, Table, TableState};
use ratatui::Frame;

use crate::theme::Theme;

pub fn render_clean_table(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    headers: Vec<&str>,
    rows: Vec<Vec<String>>,
    widths: Vec<Constraint>,
    selected_index: Option<usize>,
) {
    let header_cells = headers
        .into_iter()
        .map(|h| Cell::from(h).style(theme.subtitle().add_modifier(Modifier::BOLD)));
    let header = Row::new(header_cells).height(1).bottom_margin(1);

    let table_rows = rows.into_iter().enumerate().map(|(idx, cols)| {
        let is_selected = selected_index == Some(idx);
        let row_style = if is_selected {
            theme.selected_row()
        } else {
            Style::default()
                .bg(theme.palette.surface)
                .fg(theme.palette.text_primary)
        };
        let cells = cols.into_iter().map(Cell::from);
        Row::new(cells).height(1).style(row_style)
    });

    let mut state = TableState::default();
    state.select(selected_index);

    let table = Table::new(table_rows, widths)
        .header(header)
        .row_highlight_style(theme.selected_row())
        .column_spacing(2);

    frame.render_stateful_widget(table, area, &mut state);
}
