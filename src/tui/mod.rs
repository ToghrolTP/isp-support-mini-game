pub mod app;
pub mod terminal;
pub mod views;

use crate::content::build_shift_queue;
use crate::save::{CURRENT_SCHEMA_VERSION, SaveFile, save_career};
use crate::sim::models::{BreakKind, CtiState, DslProfile, SimEvent, Skill};
use crate::sim::{ShiftEngine, SimAction};
use app::{AcwFormState, FocusPane, IbsngSubTab, PortalTab, UiState};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use terminal::{TerminalGuard, install_panic_hook};
use views::render_workspace;

const CLI_AUTOCOMPLETE_CMDS: &[&str] = &[
    "help",
    "clear",
    "ping 8.8.8.8",
    "nslookup sabanet.ir",
    "mtu-probe 4.2.2.4",
    "mtr --report 8.8.8.8",
    "sip-check",
    "mikrotik ppp active",
    "bgp summary",
];

/// Runs the interactive ratatui event loop until the player quits.
pub fn run_tui_app(mut engine: ShiftEngine, save_path: PathBuf, seed: u64) -> io::Result<()> {
    install_panic_hook();
    let mut guard = TerminalGuard::enter()?;
    let mut ui = UiState::default();
    let mut last_tick = Instant::now();

    loop {
        guard.terminal.draw(|f| render_workspace(f, &engine, &ui))?;

        if event::poll(Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
            && handle_key_event(key, &mut engine, &mut ui, &save_path, seed)
        {
            break;
        }

        if last_tick.elapsed() >= Duration::from_secs(1) {
            last_tick = Instant::now();
            let was_ended = engine.cti == CtiState::ShiftEnded;
            let _ = engine.apply(SimAction::Tick {
                paused: ui.manual_open,
            });
            if !was_ended && engine.cti == CtiState::ShiftEnded {
                handle_shift_ended(&engine, &mut ui, &save_path, seed);
            }
        }
    }

    Ok(())
}

/// Processes a single key event against the simulation engine and UI state.
/// Returns `true` when the application should exit.
pub fn handle_key_event(
    key: KeyEvent,
    engine: &mut ShiftEngine,
    ui: &mut UiState,
    save_path: &Path,
    seed: u64,
) -> bool {
    if key.kind != KeyEventKind::Press {
        return false;
    }

    if ui.manual_open {
        match key.code {
            KeyCode::Esc | KeyCode::Char('?') => ui.manual_open = false,
            KeyCode::Backspace => {
                ui.manual_query.pop();
            }
            KeyCode::Char(c) => ui.manual_query.push(c),
            _ => {}
        }
        return false;
    }

    if engine.cti == CtiState::ShiftEnded {
        match key.code {
            KeyCode::Char('q') => return true,
            KeyCode::Char('1') => {
                update_banner(ui, engine.apply(SimAction::SpendSkillPoint(Skill::Tech)));
            }
            KeyCode::Char('2') => {
                update_banner(ui, engine.apply(SimAction::SpendSkillPoint(Skill::Empathy)));
            }
            KeyCode::Char('3') => {
                update_banner(
                    ui,
                    engine.apply(SimAction::SpendSkillPoint(Skill::Bureaucracy)),
                );
            }
            KeyCode::Enter => {
                save_shift_snapshot(engine, save_path, seed);
                let (nq, nz) = build_shift_queue(
                    engine.profile.rank,
                    engine.profile.shift_number + 1,
                    seed,
                    6,
                );
                engine.start_next_shift(nq, nz);
                ui.acw_form = AcwFormState::default();
                ui.dialogue_cursor = 0;
                ui.status_banner = format!(
                    "Shift {} Started | Rank: {}",
                    engine.profile.shift_number,
                    engine.profile.rank.label()
                );
            }
            _ => {}
        }
        return false;
    }

    if ui.focus == FocusPane::Portal && ui.tab == PortalTab::Cli {
        match key.code {
            KeyCode::Esc => ui.focus = FocusPane::CallOrAcw,
            KeyCode::Tab => {
                if let Some(hit) = CLI_AUTOCOMPLETE_CMDS
                    .iter()
                    .find(|c| c.starts_with(&ui.cli_input))
                {
                    ui.cli_input = (*hit).to_string();
                }
            }
            KeyCode::Enter => {
                let cmd = std::mem::take(&mut ui.cli_input);
                if !cmd.trim().is_empty() {
                    ui.cli_history.push(cmd.clone());
                    ui.cli_hist_pos = None;
                    match engine.apply(SimAction::RunCli(cmd)) {
                        Ok(_) => ui.status_banner = "CLI executed".into(),
                        Err(e) => ui.status_banner = e.to_string(),
                    }
                }
            }
            KeyCode::Backspace => {
                ui.cli_input.pop();
            }
            KeyCode::Up => {
                if !ui.cli_history.is_empty() {
                    let idx = ui
                        .cli_hist_pos
                        .map(|i| i.saturating_sub(1))
                        .unwrap_or(ui.cli_history.len() - 1);
                    ui.cli_hist_pos = Some(idx);
                    ui.cli_input = ui.cli_history[idx].clone();
                }
            }
            KeyCode::Char(c) => ui.cli_input.push(c),
            _ => {}
        }
        return false;
    }

    if engine.cti == CtiState::AcwWrapUp
        && ui.focus == FocusPane::CallOrAcw
        && ui.acw_form.field_idx == 3
    {
        match key.code {
            KeyCode::Tab => ui.acw_form.field_idx = (ui.acw_form.field_idx + 1) % 4,
            KeyCode::Enter => submit_acw(engine, ui, save_path, seed),
            KeyCode::Backspace => {
                ui.acw_form.note.pop();
            }
            KeyCode::Char(c) => ui.acw_form.note.push(c),
            _ => {}
        }
        return false;
    }

    match key.code {
        KeyCode::Char('q') => return true,
        KeyCode::Char('?') => ui.manual_open = true,
        KeyCode::Char('1') => ui.tab = PortalTab::Crm,
        KeyCode::Char('2') => ui.tab = PortalTab::Ibsng,
        KeyCode::Char('3') => {
            ui.tab = PortalTab::Nms;
            let _ = engine.apply(SimAction::InspectLineMetrics);
            let _ = engine.apply(SimAction::InspectOpticalMetrics);
        }
        KeyCode::Char('4') => ui.tab = PortalTab::AcsCpe,
        KeyCode::Char('5') => {
            ui.tab = PortalTab::Cli;
            ui.focus = FocusPane::Portal;
        }
        KeyCode::Char('6') => ui.tab = PortalTab::Zabbix,
        KeyCode::Tab => {
            if engine.cti == CtiState::AcwWrapUp && ui.focus == FocusPane::CallOrAcw {
                ui.acw_form.field_idx = (ui.acw_form.field_idx + 1) % 4;
            } else {
                ui.focus = match ui.focus {
                    FocusPane::CallOrAcw => FocusPane::Portal,
                    FocusPane::Portal => FocusPane::CallOrAcw,
                };
            }
        }
        KeyCode::Char('a') => {
            let res = if ui.focus == FocusPane::Portal && ui.tab == PortalTab::Zabbix {
                engine
                    .zabbix
                    .get(ui.zabbix_cursor)
                    .map(|z| z.id.clone())
                    .ok_or_else(|| {
                        crate::sim::models::ActionError::ActionNotApplicable("No alert".into())
                    })
                    .and_then(|id| engine.apply(SimAction::AckZabbix(id)))
            } else {
                let res = engine.apply(SimAction::Answer);
                if res.is_ok() {
                    ui.dialogue_cursor = 0;
                }
                res
            };
            update_banner(ui, res);
        }
        KeyCode::Char('h') => update_banner(ui, engine.apply(SimAction::ToggleHold)),
        KeyCode::Char('x') => update_banner(ui, engine.apply(SimAction::Hangup)),
        KeyCode::Char('t') => update_banner(ui, engine.apply(SimAction::Transfer)),
        KeyCode::Char('b') => {
            let act = if matches!(engine.cti, CtiState::Break(_)) {
                SimAction::EndBreak
            } else {
                SimAction::TakeBreak(BreakKind::Tea)
            };
            let res = engine.apply(act);
            update_banner(ui, res);
            if engine.cti == CtiState::ShiftEnded {
                handle_shift_ended(engine, ui, save_path, seed);
            }
        }
        KeyCode::Char('v') => update_banner(ui, engine.apply(SimAction::SelectDialogue(0))),
        KeyCode::Up => {
            if ui.focus == FocusPane::Portal && ui.tab == PortalTab::Zabbix {
                ui.zabbix_cursor = ui.zabbix_cursor.saturating_sub(1);
            } else if let Some(c) = &engine.active_call
                && !c.available_options.is_empty()
            {
                ui.dialogue_cursor = ui.dialogue_cursor.saturating_sub(1);
            }
        }
        KeyCode::Down => {
            if ui.focus == FocusPane::Portal && ui.tab == PortalTab::Zabbix {
                if ui.zabbix_cursor + 1 < engine.zabbix.len() {
                    ui.zabbix_cursor += 1;
                }
            } else if let Some(c) = &engine.active_call
                && ui.dialogue_cursor + 1 < c.available_options.len()
            {
                ui.dialogue_cursor += 1;
            }
        }
        KeyCode::Char(' ') if engine.cti == CtiState::AcwWrapUp => match ui.acw_form.field_idx {
            0 => ui.acw_form.next_category(),
            1 => ui.acw_form.next_root_cause(),
            2 => ui.acw_form.next_disposition(),
            _ => {}
        },
        KeyCode::Enter => {
            if engine.cti == CtiState::AcwWrapUp {
                submit_acw(engine, ui, save_path, seed);
            } else if engine.cti == CtiState::Talking {
                let res = engine.apply(SimAction::SelectDialogue(ui.dialogue_cursor));
                update_banner(ui, res);
            }
        }
        KeyCode::Char('s') if ui.tab == PortalTab::Ibsng => {
            ui.ibsng_subtab = match ui.ibsng_subtab {
                IbsngSubTab::UserInfo => IbsngSubTab::OnlineUsers,
                IbsngSubTab::OnlineUsers => IbsngSubTab::ConnectionLogs,
                IbsngSubTab::ConnectionLogs => IbsngSubTab::UserInfo,
            };
        }
        KeyCode::Char('k') if ui.tab == PortalTab::Ibsng => {
            update_banner(ui, engine.apply(SimAction::IbsngKillSession));
        }
        KeyCode::Char('c') if ui.tab == PortalTab::Ibsng => {
            update_banner(ui, engine.apply(SimAction::IbsngClearGhostLock));
        }
        KeyCode::Char('m') if ui.tab == PortalTab::Ibsng => {
            update_banner(ui, engine.apply(SimAction::IbsngClearMacBind));
        }
        KeyCode::Char('r') if ui.tab == PortalTab::Nms => {
            update_banner(ui, engine.apply(SimAction::NmsPortReset));
        }
        KeyCode::Char('f') if ui.tab == PortalTab::Nms => {
            update_banner(
                ui,
                engine.apply(SimAction::NmsSwitchProfile(DslProfile::FastPath)),
            );
        }
        KeyCode::Char('i') if ui.tab == PortalTab::Nms => {
            update_banner(
                ui,
                engine.apply(SimAction::NmsSwitchProfile(DslProfile::Interleaved)),
            );
        }
        KeyCode::Char('l') if ui.tab == PortalTab::Nms => {
            update_banner(ui, engine.apply(SimAction::InspectLineMetrics));
        }
        KeyCode::Char('p') if ui.tab == PortalTab::AcsCpe => {
            update_banner(ui, engine.apply(SimAction::Tr069Ping));
        }
        KeyCode::Char('r') if ui.tab == PortalTab::AcsCpe => {
            update_banner(ui, engine.apply(SimAction::Tr069Reboot));
        }
        KeyCode::Char('l') if ui.tab == PortalTab::Zabbix => {
            if let Some(id) = engine.zabbix.get(ui.zabbix_cursor).map(|z| z.id.clone()) {
                update_banner(ui, engine.apply(SimAction::LinkZabbixIncident(id)));
            }
        }
        _ => {}
    }

    false
}

fn submit_acw(engine: &mut ShiftEngine, ui: &mut UiState, save_path: &Path, seed: u64) {
    let linked = engine
        .active_call
        .as_ref()
        .and_then(|c| c.linked_zabbix_id.clone());
    let sub = ui.acw_form.to_submission(linked);
    let res = engine.apply(SimAction::SubmitAcw(sub));
    let ok = res.is_ok();
    update_banner(ui, res);
    if ok {
        ui.acw_form = AcwFormState::default();
        ui.dialogue_cursor = 0;
    }
    if engine.cti == CtiState::ShiftEnded {
        handle_shift_ended(engine, ui, save_path, seed);
    }
}

fn handle_shift_ended(engine: &ShiftEngine, ui: &mut UiState, save_path: &Path, seed: u64) {
    save_shift_snapshot(engine, save_path, seed);
    ui.status_banner =
        "Shift Complete — spend skill points [1-3] or press [Enter] for next shift".into();
}

fn save_shift_snapshot(engine: &ShiftEngine, save_path: &Path, seed: u64) {
    let _ = save_career(
        save_path,
        &SaveFile {
            schema_version: CURRENT_SCHEMA_VERSION,
            seed,
            profile: engine.profile.clone(),
            pending_consequences: engine.pending_consequences.clone(),
        },
    );
}

fn update_banner(ui: &mut UiState, res: Result<Vec<SimEvent>, crate::sim::models::ActionError>) {
    match res {
        Ok(evs) => {
            if let Some(last) = evs.last() {
                ui.status_banner = format!("{last:?}");
            }
        }
        Err(err) => {
            ui.status_banner = format!("ALERT: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::{AgentProfile, EvidenceTag, Rank};
    use crossterm::event::KeyModifiers;

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn setup_answered_engine() -> ShiftEngine {
        let (q, z) = build_shift_queue(Rank::Trainee, 1, 7, 1);
        let mut engine = ShiftEngine::new(AgentProfile::new(), q, z, vec![]);
        let _ = engine.apply(SimAction::Tick { paused: false });
        engine.apply(SimAction::Answer).unwrap();
        engine
    }

    #[test]
    fn acw_work_note_accepts_chars_and_backspace_before_global_hotkeys() {
        let mut engine = setup_answered_engine();
        engine.apply(SimAction::Hangup).unwrap();
        assert_eq!(engine.cti, CtiState::AcwWrapUp);

        let mut ui = UiState::default();
        ui.acw_form.note.clear();
        // Cycle from field 0 to field 3 (Work Note)
        assert!(!handle_key_event(
            press(KeyCode::Tab),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7
        ));
        assert!(!handle_key_event(
            press(KeyCode::Tab),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7
        ));
        assert!(!handle_key_event(
            press(KeyCode::Tab),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7
        ));
        assert_eq!(ui.acw_form.field_idx, 3);

        // Typing 'q' and '?' appends to note instead of quitting or opening manual
        let quit = handle_key_event(
            press(KeyCode::Char('q')),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7,
        );
        assert!(!quit);
        assert!(!ui.manual_open);
        handle_key_event(
            press(KeyCode::Char('?')),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7,
        );
        assert!(!ui.manual_open);
        assert_eq!(ui.acw_form.note, "q?");

        handle_key_event(
            press(KeyCode::Backspace),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7,
        );
        assert_eq!(ui.acw_form.note, "q");

        // Tab wraps back to 0..4
        handle_key_event(
            press(KeyCode::Tab),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7,
        );
        assert_eq!(ui.acw_form.field_idx, 0);
    }

    #[test]
    fn cli_tab_autocompletes_and_esc_exits_focus() {
        let mut engine = setup_answered_engine();
        let mut ui = UiState::default();

        handle_key_event(
            press(KeyCode::Char('5')),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7,
        );
        assert_eq!(ui.tab, PortalTab::Cli);
        assert_eq!(ui.focus, FocusPane::Portal);

        for c in ['m', 't', 'r'] {
            handle_key_event(
                press(KeyCode::Char(c)),
                &mut engine,
                &mut ui,
                Path::new("/tmp/unused.json"),
                7,
            );
        }
        handle_key_event(
            press(KeyCode::Tab),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7,
        );
        assert_eq!(ui.cli_input, "mtr --report 8.8.8.8");

        handle_key_event(
            press(KeyCode::Esc),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7,
        );
        assert_eq!(ui.focus, FocusPane::CallOrAcw);
    }

    #[test]
    fn pressing_3_records_line_and_optical_inspection() {
        let mut engine = setup_answered_engine();
        let mut ui = UiState::default();

        handle_key_event(
            press(KeyCode::Char('3')),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7,
        );
        assert_eq!(ui.tab, PortalTab::Nms);
        let call = engine.active_call.as_ref().unwrap();
        assert!(call.evidence.contains(&EvidenceTag::LineMetricsInspected));
        assert!(call.evidence.contains(&EvidenceTag::OpticalMetricsChecked));
    }

    #[test]
    fn shift_ended_supports_skill_spend_next_shift_and_quit() {
        let dir = std::env::temp_dir().join("sabanet_rpg_tui_shift_end_test");
        let _ = std::fs::remove_dir_all(&dir);
        let save_path = dir.join("save.json");

        let (q, z) = build_shift_queue(Rank::Trainee, 1, 7, 1);
        let mut profile = AgentProfile::new();
        profile.skill_points = 1;
        let before_tech = profile.stats.tech;
        let mut engine = ShiftEngine::new(profile, q, z, vec![]);
        engine.cti = CtiState::ShiftEnded;
        let mut ui = UiState::default();

        handle_key_event(
            press(KeyCode::Char('1')),
            &mut engine,
            &mut ui,
            &save_path,
            7,
        );
        assert_eq!(engine.profile.stats.tech, before_tech + 1);
        assert_eq!(engine.profile.skill_points, 0);

        handle_key_event(press(KeyCode::Enter), &mut engine, &mut ui, &save_path, 7);
        assert_eq!(engine.profile.shift_number, 2);
        assert_eq!(engine.cti, CtiState::Ready);
        assert!(save_path.exists());

        engine.cti = CtiState::ShiftEnded;
        assert!(handle_key_event(
            press(KeyCode::Char('q')),
            &mut engine,
            &mut ui,
            &save_path,
            7,
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
