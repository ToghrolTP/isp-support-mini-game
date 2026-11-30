use crate::sim::ShiftEngine;
use crate::sim::models::{CtiState, Skill};
use crate::tui::app::{FocusPane, UiState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, List, ListItem, ListState, Paragraph, Wrap},
};

/// Renders the left-hand call dialogue, ACW wrap-up form, break notice, or shift summary pane.
pub fn render_call_acw(f: &mut Frame, area: Rect, engine: &ShiftEngine, ui: &UiState) {
    let border_style = if ui.focus == FocusPane::CallOrAcw {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    if engine.cti == CtiState::AcwWrapUp {
        let lines = vec![
            Line::from(Span::styled(
                "ACW Wrap-Up Disposition (Up/Down=Field, Space=Cycle, Tab=Portal, Enter=Submit)",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(format!(
                "{} Category    : {:?}",
                if ui.acw_form.field_idx == 0 { ">" } else { " " },
                ui.acw_form.current_category()
            )),
            Line::from(format!(
                "{} Root Cause  : {:?}",
                if ui.acw_form.field_idx == 1 { ">" } else { " " },
                ui.acw_form.current_cause()
            )),
            Line::from(format!(
                "{} Disposition : {:?}",
                if ui.acw_form.field_idx == 2 { ">" } else { " " },
                ui.acw_form.current_disposition()
            )),
            Line::from(format!(
                "{} Work Note   : {}",
                if ui.acw_form.field_idx == 3 { ">" } else { " " },
                ui.acw_form.note
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Press [Enter] to Submit ACW & return Ready",
                Style::default().fg(Color::Green),
            )),
        ];
        f.render_widget(
            Paragraph::new(lines).wrap(Wrap { trim: false }).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(border_style)
                    .title("ACW Wrap-Up"),
            ),
            area,
        );
        return;
    }

    let Some(call) = &engine.active_call else {
        let msg = match engine.cti {
            CtiState::Break(_) => "On Break — press [b] to return Ready.".into(),
            CtiState::ShiftEnded => {
                let mut text = format!(
                    "SHIFT {} COMPLETE\n\nRank: {}\nXP: {} | Unspent Skill Points: {}\nStats -> Tech:{}  Empathy:{}  Bureaucracy:{}\nKPIs  -> Calls:{}  FCR:{}%  QA:{}%  Avg CSAT:{:.1}\n\nSpend Skill Points: [1] +Tech  [2] +Empathy  [3] +Bureaucracy\nPress [Enter] to start next shift (saved automatically).",
                    engine.profile.shift_number,
                    engine.profile.rank.label(),
                    engine.profile.xp,
                    engine.profile.skill_points,
                    engine.profile.stats.tech,
                    engine.profile.stats.empathy,
                    engine.profile.stats.bureaucracy,
                    engine.kpis.calls_handled,
                    engine.kpis.fcr_percent(),
                    engine.kpis.qa_score,
                    engine.kpis.avg_csat()
                );
                if !engine.shift_notices.is_empty() {
                    text.push_str("\n\nShift Notices:");
                    for notice in &engine.shift_notices {
                        text.push_str(&format!("\n- {notice}"));
                    }
                }
                text
            }
            _ => {
                let mut text = String::from("Waiting for inbound 1524 call...");
                if !engine.shift_notices.is_empty() {
                    text.push_str("\n\nShift Notices:");
                    for notice in &engine.shift_notices {
                        text.push_str(&format!("\n- {notice}"));
                    }
                }
                text
            }
        };
        f.render_widget(
            Paragraph::new(msg).wrap(Wrap { trim: false }).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(border_style)
                    .title("Call & Dialogue"),
            ),
            area,
        );
        return;
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(6),
            Constraint::Length(10),
        ])
        .split(area);

    let patience_gauge = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title(format!(
            "{} | Mood: {:?} | Patience",
            call.subscriber.owner_name, call.mood
        )))
        .gauge_style(Style::default().fg(if call.patience > 40 {
            Color::Green
        } else {
            Color::Red
        }))
        .percent(call.patience.clamp(0, 100) as u16);
    f.render_widget(patience_gauge, chunks[0]);

    let transcript_lines: Vec<Line> = call
        .transcript
        .iter()
        .rev()
        .take(12)
        .rev()
        .map(|s| Line::from(s.as_str()))
        .collect();
    f.render_widget(
        Paragraph::new(transcript_lines)
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(border_style)
                    .title("Transcript"),
            ),
        chunks[1],
    );

    if engine.cti == CtiState::Ringing {
        f.render_widget(
            Paragraph::new("Incoming 1524 call! Press [a] to Answer.")
                .style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
                .block(Block::default().borders(Borders::ALL).title("Actions")),
            chunks[2],
        );
    } else {
        let items: Vec<ListItem> = call
            .available_options
            .iter()
            .enumerate()
            .map(|(i, opt)| {
                let marker = if i == ui.dialogue_cursor { ">" } else { " " };
                let locked = opt.required_skill.is_some_and(|(sk, req)| {
                    let cur = match sk {
                        Skill::Tech => engine.profile.stats.tech,
                        Skill::Empathy => engine.profile.stats.empathy,
                        Skill::Bureaucracy => engine.profile.stats.bureaucracy,
                    };
                    cur < req
                });
                let style = if locked {
                    Style::default().fg(Color::DarkGray)
                } else if i == ui.dialogue_cursor {
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                ListItem::new(format!("{marker} {}", opt.label)).style(style)
            })
            .collect();
        let mut list_state = ListState::default();
        if !items.is_empty() {
            list_state.select(Some(ui.dialogue_cursor.min(items.len() - 1)));
        }
        let list = List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border_style)
                .title("Dialogue / Coaching ([Up/Down] + [Enter])"),
        );
        f.render_stateful_widget(list, chunks[2], &mut list_state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::build_shift_queue;
    use crate::sim::SimAction;
    use crate::sim::models::{AgentProfile, Rank};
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
    fn render_call_acw_covers_talking_acw_and_shift_ended() {
        let (q, z) = build_shift_queue(Rank::Trainee, 1, 42, 2);
        let mut engine = ShiftEngine::new(AgentProfile::new(), q, z, vec![]);
        let mut ui = UiState::default();

        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|f| render_call_acw(f, f.area(), &engine, &ui))
            .unwrap();
        assert!(buffer_text(&terminal).contains("Waiting for inbound 1524 call"));

        // Ringing state
        let _ = engine.apply(SimAction::Tick { paused: false });
        let _ = engine.apply(SimAction::Tick { paused: false });
        terminal
            .draw(|f| render_call_acw(f, f.area(), &engine, &ui))
            .unwrap();
        assert!(buffer_text(&terminal).contains("Press [a] to Answer"));

        // Answer -> Talking
        engine.apply(SimAction::Answer).unwrap();

        terminal
            .draw(|f| render_call_acw(f, f.area(), &engine, &ui))
            .unwrap();
        let talking = buffer_text(&terminal);
        assert!(talking.contains("Transcript"));
        assert!(talking.contains("Dialogue / Coaching"));

        // Hangup -> AcwWrapUp
        engine.apply(SimAction::Hangup).unwrap();
        ui.acw_form.field_idx = 3;
        terminal
            .draw(|f| render_call_acw(f, f.area(), &engine, &ui))
            .unwrap();
        let acw = buffer_text(&terminal);
        assert!(acw.contains("ACW Wrap-Up"));
        assert!(acw.contains("> Work Note"));

        // ShiftEnded summary
        engine.cti = CtiState::ShiftEnded;
        engine.active_call = None;
        terminal
            .draw(|f| render_call_acw(f, f.area(), &engine, &ui))
            .unwrap();
        let ended = buffer_text(&terminal);
        assert!(ended.contains("SHIFT 1 COMPLETE"));
        assert!(ended.contains("[1] +Tech  [2] +Empathy  [3] +Bureaucracy"));
    }
}
