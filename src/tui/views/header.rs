use crate::sim::ShiftEngine;
use crate::sim::models::{Cra195Risk, CtiState, ZabbixSeverity};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};

/// Renders the top CTI softphone bar, agent KPI HUD, and Zabbix NOC alert banner.
pub fn render_header(f: &mut Frame, area: Rect, engine: &ShiftEngine) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Length(2)])
        .split(area);

    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(54), Constraint::Percentage(46)])
        .split(rows[0]);

    let (caller_txt, auth_badge, auth_color, timer_secs) = match &engine.active_call {
        Some(c) => (
            format!("{} ({})", c.caller_id, c.dnis),
            if c.identity_verified {
                "[VERIFIED]"
            } else {
                "[UNVERIFIED]"
            },
            if c.identity_verified {
                Color::Green
            } else {
                Color::Red
            },
            c.talk_secs + c.hold_secs + c.acw_secs,
        ),
        None => ("None".into(), "[IDLE]", Color::Gray, 0),
    };
    let cti_color = match engine.cti {
        CtiState::Ringing => Color::Yellow,
        CtiState::Talking => Color::Green,
        CtiState::Hold => Color::Cyan,
        CtiState::AcwWrapUp => Color::Magenta,
        _ => Color::Gray,
    };

    let cti_lines = vec![
        Line::from(vec![
            Span::styled(
                format!(
                    " CTI [{:?}] {:02}:{:02} ",
                    engine.cti,
                    timer_secs / 60,
                    timer_secs % 60
                ),
                Style::default().fg(cti_color).add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("| Q:{}", engine.queue.len())),
        ]),
        Line::from(vec![
            Span::raw(format!(" Caller: {} ", caller_txt)),
            Span::styled(
                auth_badge,
                Style::default().fg(auth_color).add_modifier(Modifier::BOLD),
            ),
        ]),
    ];
    f.render_widget(
        Paragraph::new(cti_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title("1524-Tech Softphone"),
        ),
        top_cols[0],
    );

    let risk_color = match engine.profile.cra_195_risk {
        Cra195Risk::Low => Color::Green,
        Cra195Risk::Elevated => Color::Yellow,
        Cra195Risk::Audit => Color::Red,
    };
    let hud_lines = vec![
        Line::from(format!(
            " {} | Shift {}",
            engine.profile.rank.label(),
            engine.profile.shift_number
        )),
        Line::from(vec![
            Span::raw(format!(
                " Nerves:{}% FCR:{}% QA:{}% ",
                engine.profile.nerves,
                engine.kpis.fcr_percent(),
                engine.kpis.qa_score
            )),
            Span::styled(
                format!("195:{:?}", engine.profile.cra_195_risk),
                Style::default().fg(risk_color).add_modifier(Modifier::BOLD),
            ),
        ]),
    ];
    f.render_widget(
        Paragraph::new(hud_lines).block(Block::default().borders(Borders::ALL).title("Agent HUD")),
        top_cols[1],
    );

    let alert_text = engine
        .zabbix
        .iter()
        .max_by_key(|z| z.severity)
        .map(|z| {
            let tag = match z.severity {
                ZabbixSeverity::Disaster => "[DISASTER]",
                ZabbixSeverity::High => "[HIGH]",
                ZabbixSeverity::Average => "[AVG]",
                ZabbixSeverity::Warning => "[WARN]",
            };
            format!(
                " ZABBIX NOC: {tag} {} — {} ({}m | Ack:{})",
                z.host,
                z.problem,
                z.duration_mins,
                if z.acked { "Yes" } else { "No" }
            )
        })
        .unwrap_or_else(|| " ZABBIX NOC: All Core AS39501 Systems Nominal".into());
    f.render_widget(
        Paragraph::new(alert_text)
            .wrap(Wrap { trim: false })
            .style(Style::default().fg(Color::Black).bg(Color::Yellow)),
        rows[1],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::build_shift_queue;
    use crate::sim::SimAction;
    use crate::sim::models::{AgentProfile, Rank};
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn render_header_displays_softphone_hud_and_zabbix_banner() {
        let (q, z) = build_shift_queue(Rank::Trainee, 1, 42, 2);
        let mut engine = ShiftEngine::new(AgentProfile::new(), q, z, vec![]);
        let _ = engine.apply(SimAction::Tick { paused: false });
        let _ = engine.apply(SimAction::Tick { paused: false });

        let backend = TestBackend::new(140, 6);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render_header(f, f.area(), &engine))
            .unwrap();

        let rendered: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(rendered.contains("1524-Tech Softphone"));
        assert!(rendered.contains("Agent HUD"));
        assert!(rendered.contains("ZABBIX NOC:"));

        engine.zabbix.clear();
        terminal
            .draw(|f| render_header(f, f.area(), &engine))
            .unwrap();
        let nominal: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(nominal.contains("All Core AS39501 Systems Nominal"));
    }

    #[test]
    fn render_header_at_100_width_shows_badges_and_kpis_unclipped() {
        let (q, z) = build_shift_queue(Rank::Tier1, 2, 42, 2);
        let mut profile = AgentProfile::new();
        profile.rank = Rank::Tier1;
        profile.shift_number = 2;
        profile.cra_195_risk = Cra195Risk::Elevated;
        let mut engine = ShiftEngine::new(profile, q, z, vec![]);
        let _ = engine.apply(SimAction::Tick { paused: false });
        engine.apply(SimAction::Answer).unwrap();

        let backend = TestBackend::new(100, 6);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render_header(f, f.area(), &engine))
            .unwrap();
        let unverified: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(unverified.contains("[UNVERIFIED]"));
        assert!(unverified.contains("Tier-1 Helpdesk Specialist"));
        assert!(unverified.contains("Shift 2"));
        assert!(unverified.contains("Nerves:100%"));
        assert!(unverified.contains("FCR:100%"));
        assert!(unverified.contains("QA:100%"));
        assert!(unverified.contains("195:Elevated"));

        engine.apply(SimAction::SelectDialogue(0)).unwrap();
        terminal
            .draw(|f| render_header(f, f.area(), &engine))
            .unwrap();
        let verified: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(verified.contains("[VERIFIED]"));
    }
}
