pub mod call_acw;
pub mod cli_tab;
pub mod header;
pub mod manual;
pub mod portals;

use crate::sim::ShiftEngine;
use crate::tui::app::UiState;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph, Wrap},
};

/// Renders the complete Sabanet 1524 Support Desk TUI workspace or a resize guard if too small.
pub fn render_workspace(f: &mut Frame, engine: &ShiftEngine, ui: &UiState) {
    let area = f.area();
    if area.width < 100 || area.height < 30 {
        let msg = format!(
            "Terminal too small ({}x{}). Resize to at least 100x30 for Sabanet 1524 Desk.",
            area.width, area.height
        );
        f.render_widget(
            Paragraph::new(msg)
                .style(Style::default().fg(Color::Yellow))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title("Resize Required"),
                ),
            area,
        );
        return;
    }

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6),
            Constraint::Min(14),
            Constraint::Length(2),
        ])
        .split(area);

    header::render_header(f, root[0], engine);

    let main_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(root[1]);

    call_acw::render_call_acw(f, main_cols[0], engine, ui);
    portals::render_portals(f, main_cols[1], engine, ui);

    let footer = format!(
        " {} | 1-6:Tabs | Tab:Pane | v:Verify h:Hold x:Hangup b:Break ?:Manual q:Quit",
        ui.status_banner
    );
    f.render_widget(
        Paragraph::new(footer)
            .wrap(Wrap { trim: false })
            .style(Style::default().fg(Color::White).bg(Color::DarkGray)),
        root[2],
    );

    if ui.manual_open {
        manual::render_manual_modal(f, area, &ui.manual_query, ui.manual_scroll);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::build_shift_queue;
    use crate::sim::ShiftEngine;
    use crate::sim::models::{AgentProfile, Rank};
    use crate::tui::app::PortalTab;
    use ratatui::{Terminal, backend::TestBackend};

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect()
    }

    #[test]
    fn small_terminal_renders_resize_guard_without_panic() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let (q, z) = build_shift_queue(Rank::Trainee, 1, 1, 2);
        let engine = ShiftEngine::new(AgentProfile::new(), q, z, vec![]);
        let ui = UiState::default();
        terminal
            .draw(|f| render_workspace(f, &engine, &ui))
            .unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains("100x30"));
    }

    #[test]
    fn full_workspace_renders_portals_cli_and_manual_modal() {
        let backend = TestBackend::new(120, 36);
        let mut terminal = Terminal::new(backend).unwrap();
        let (q, z) = build_shift_queue(Rank::Trainee, 1, 1, 2);
        let mut engine = ShiftEngine::new(AgentProfile::new(), q, z, vec![]);
        let _ = engine.apply(crate::sim::SimAction::Tick { paused: false });
        let _ = engine.apply(crate::sim::SimAction::Answer);

        let mut ui = UiState::default();
        for tab in PortalTab::all() {
            ui.tab = tab;
            terminal
                .draw(|f| render_workspace(f, &engine, &ui))
                .unwrap();
        }

        ui.manual_open = true;
        ui.manual_query = "GPON".into();
        terminal
            .draw(|f| render_workspace(f, &engine, &ui))
            .unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains("SabaFiber GPON"));
        assert!(!text.contains("PPPoE / VPI / VCI"));
    }
}
