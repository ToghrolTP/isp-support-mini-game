use crate::sim::ShiftEngine;
use crate::tui::app::UiState;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph, Wrap},
};

/// Renders the AS39501 diagnostic terminal output log and interactive command input line.
pub fn render_cli_tab(
    f: &mut Frame,
    area: Rect,
    engine: &ShiftEngine,
    ui: &UiState,
    border: Style,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(3)])
        .split(area);

    let history_lines: Vec<Line> = engine
        .last_cli_output
        .iter()
        .rev()
        .take(14)
        .rev()
        .map(|l| Line::from(l.as_str()))
        .collect();
    f.render_widget(
        Paragraph::new(history_lines)
            .style(Style::default().fg(Color::Green).bg(Color::Black))
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(border)
                    .title("Diagnostics Terminal (AS39501)"),
            ),
        chunks[0],
    );

    f.render_widget(
        Paragraph::new(format!("ops@sabanet:~$ {}_", ui.cli_input))
            .style(Style::default().fg(Color::Green).bg(Color::Black))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("Command Input (Enter=Run, Tab=Autocomplete, Esc=Exit CLI Focus)"),
            ),
        chunks[1],
    );
}
