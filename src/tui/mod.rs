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
    if let Some(first) = engine.shift_notices.first() {
        ui.status_banner = first.clone();
    }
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
            KeyCode::Up => ui.manual_scroll = ui.manual_scroll.saturating_sub(1),
            KeyCode::Down => ui.manual_scroll = ui.manual_scroll.saturating_add(1),
            KeyCode::Backspace => {
                ui.manual_query.pop();
                ui.manual_scroll = 0;
            }
            KeyCode::Char(c) => {
                ui.manual_query.push(c);
                ui.manual_scroll = 0;
            }
            _ => {}
        }
        return false;
    }

    if engine.cti == CtiState::ShiftEnded {
        match key.code {
            KeyCode::Char('q') => return true,
            KeyCode::Char('1') => {
                spend_skill_in_shift_end(engine, ui, save_path, seed, Skill::Tech);
            }
            KeyCode::Char('2') => {
                spend_skill_in_shift_end(engine, ui, save_path, seed, Skill::Empathy);
            }
            KeyCode::Char('3') => {
                spend_skill_in_shift_end(engine, ui, save_path, seed, Skill::Bureaucracy);
            }
            KeyCode::Enter => {
                let save_err =
                    save_career(save_path, &next_shift_save_snapshot(engine, seed)).err();
                let (nq, nz) = build_shift_queue(
                    engine.profile.rank,
                    engine.profile.shift_number + 1,
                    seed,
                    6,
                );
                engine.start_next_shift(nq, nz);
                ui.acw_form = AcwFormState::default();
                ui.dialogue_cursor = 0;
                ui.zabbix_cursor = 0;
                ui.status_banner = match save_err {
                    Some(e) => format!("SAVE ERROR: {e}"),
                    None => {
                        let base = format!(
                            "Shift {} Started | Rank: {}",
                            engine.profile.shift_number,
                            engine.profile.rank.label()
                        );
                        if let Some(first) = engine.shift_notices.first() {
                            format!("{base} | {first}")
                        } else {
                            base
                        }
                    }
                };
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
            KeyCode::Tab => ui.focus = FocusPane::Portal,
            KeyCode::Up => ui.acw_form.field_idx = 2,
            KeyCode::Down => ui.acw_form.field_idx = 0,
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
        KeyCode::Char('?') => {
            ui.manual_open = true;
            ui.manual_scroll = 0;
        }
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
            ui.focus = match ui.focus {
                FocusPane::CallOrAcw => FocusPane::Portal,
                FocusPane::Portal => FocusPane::CallOrAcw,
            };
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
            } else if engine.cti == CtiState::AcwWrapUp && ui.focus == FocusPane::CallOrAcw {
                ui.acw_form.field_idx = (ui.acw_form.field_idx + 3) % 4;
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
            } else if engine.cti == CtiState::AcwWrapUp && ui.focus == FocusPane::CallOrAcw {
                ui.acw_form.field_idx = (ui.acw_form.field_idx + 1) % 4;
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
    ui.status_banner =
        "Shift Complete — spend skill points [1-3] or press [Enter] for next shift".into();
    persist_next_shift(engine, ui, save_path, seed);
}

fn spend_skill_in_shift_end(
    engine: &mut ShiftEngine,
    ui: &mut UiState,
    save_path: &Path,
    seed: u64,
    skill: Skill,
) {
    let res = engine.apply(SimAction::SpendSkillPoint(skill));
    let ok = res.is_ok();
    update_banner(ui, res);
    if ok {
        persist_next_shift(engine, ui, save_path, seed);
    }
}

fn next_shift_save_snapshot(engine: &ShiftEngine, seed: u64) -> SaveFile {
    let mut profile = engine.profile.clone();
    profile.shift_number += 1;
    profile.nerves = (profile.nerves + 35).min(100);
    SaveFile {
        schema_version: CURRENT_SCHEMA_VERSION,
        seed,
        profile,
        pending_consequences: engine.pending_consequences.clone(),
    }
}

fn persist_next_shift(engine: &ShiftEngine, ui: &mut UiState, save_path: &Path, seed: u64) {
    let snapshot = next_shift_save_snapshot(engine, seed);
    if let Err(e) = save_career(save_path, &snapshot) {
        ui.status_banner = format!("SAVE ERROR: {e}");
    }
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
    fn acw_work_note_accepts_chars_backspace_and_submits_on_enter_from_field_3() {
        let dir = std::env::temp_dir().join("sabanet_rpg_tui_acw_submit_test");
        let _ = std::fs::remove_dir_all(&dir);
        let save_path = dir.join("save.json");

        let mut engine = setup_answered_engine();
        engine.apply(SimAction::Hangup).unwrap();
        assert_eq!(engine.cti, CtiState::AcwWrapUp);

        let mut ui = UiState::default();
        ui.acw_form.note.clear();
        // Cycle from field 0 to field 3 (Work Note) using Down
        for _ in 0..3 {
            assert!(!handle_key_event(
                press(KeyCode::Down),
                &mut engine,
                &mut ui,
                &save_path,
                7
            ));
        }
        assert_eq!(ui.acw_form.field_idx, 3);

        // Typing 'q' and '?' appends to note instead of quitting or opening manual
        assert!(!handle_key_event(
            press(KeyCode::Char('q')),
            &mut engine,
            &mut ui,
            &save_path,
            7,
        ));
        assert!(!ui.manual_open);
        handle_key_event(
            press(KeyCode::Char('?')),
            &mut engine,
            &mut ui,
            &save_path,
            7,
        );
        assert!(!ui.manual_open);
        assert_eq!(ui.acw_form.note, "q?");

        handle_key_event(
            press(KeyCode::Backspace),
            &mut engine,
            &mut ui,
            &save_path,
            7,
        );
        assert_eq!(ui.acw_form.note, "q");

        // Down wraps back to 0..4, Up moves back to 3, then submit with Enter
        handle_key_event(press(KeyCode::Down), &mut engine, &mut ui, &save_path, 7);
        assert_eq!(ui.acw_form.field_idx, 0);
        handle_key_event(press(KeyCode::Up), &mut engine, &mut ui, &save_path, 7);
        assert_eq!(ui.acw_form.field_idx, 3);

        handle_key_event(press(KeyCode::Enter), &mut engine, &mut ui, &save_path, 7);
        assert_eq!(engine.cti, CtiState::ShiftEnded);
        assert_eq!(engine.kpis.calls_handled, 1);

        let loaded = crate::save::load_career(&save_path).unwrap().unwrap();
        assert_eq!(loaded.profile.shift_number, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cli_tab_autocompletes_enter_executes_and_esc_exits_focus() {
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

        // Execute the autocompleted command via Enter (first replace with `ping` since Trainee is rank 1)
        ui.cli_input = "ping 8.8.8.8".into();
        handle_key_event(
            press(KeyCode::Enter),
            &mut engine,
            &mut ui,
            Path::new("/tmp/unused.json"),
            7,
        );
        assert!(ui.cli_input.is_empty());
        assert_eq!(ui.cli_history, vec!["ping 8.8.8.8".to_string()]);
        assert_eq!(ui.status_banner, "CLI executed");
        assert!(
            engine
                .last_cli_output
                .iter()
                .any(|l| l.contains("PING 8.8.8.8"))
        );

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
    fn shift_ended_saves_next_shift_skill_upgrades_and_pending_consequences_on_quit() {
        use crate::sim::models::{DelayedConsequence, DelayedConsequenceKind};

        let dir = std::env::temp_dir().join("sabanet_rpg_tui_shift_end_test");
        let _ = std::fs::remove_dir_all(&dir);
        let save_path = dir.join("save.json");

        let (q, z) = build_shift_queue(Rank::Trainee, 1, 7, 1);
        let mut profile = AgentProfile::new();
        profile.nerves = 50;
        profile.skill_points = 3;
        let before_tech = profile.stats.tech;
        let before_emp = profile.stats.empathy;
        let before_bur = profile.stats.bureaucracy;

        let mut engine = ShiftEngine::new(profile, q, z, vec![]);
        let ripple = DelayedConsequence {
            trigger_on_shift: 2,
            subscriber_name: "Ali Rezaei".into(),
            kind: DelayedConsequenceKind::QaIdentityAuditFlag,
            qa_delta: -10,
            credibility_delta: 0,
            nerves_delta: -5,
            summary: "Shift 2 audit".into(),
        };
        engine.pending_consequences.push(ripple.clone());
        engine.cti = CtiState::ShiftEnded;

        let mut ui = UiState {
            zabbix_cursor: 2,
            ..Default::default()
        };

        // Spend all three skill types [1], [2], [3] then quit with [q] (no [Enter])
        for k in ['1', '2', '3'] {
            handle_key_event(press(KeyCode::Char(k)), &mut engine, &mut ui, &save_path, 7);
        }
        assert_eq!(engine.profile.stats.tech, before_tech + 1);
        assert_eq!(engine.profile.stats.empathy, before_emp + 1);
        assert_eq!(engine.profile.stats.bureaucracy, before_bur + 1);
        assert_eq!(engine.profile.skill_points, 0);

        assert!(handle_key_event(
            press(KeyCode::Char('q')),
            &mut engine,
            &mut ui,
            &save_path,
            7,
        ));

        let loaded = crate::save::load_career(&save_path).unwrap().unwrap();
        assert_eq!(loaded.profile.shift_number, 2);
        assert_eq!(loaded.profile.nerves, 85);
        assert_eq!(loaded.profile.stats.tech, before_tech + 1);
        assert_eq!(loaded.profile.stats.empathy, before_emp + 1);
        assert_eq!(loaded.profile.stats.bureaucracy, before_bur + 1);
        assert_eq!(loaded.pending_consequences, vec![ripple]);

        // Also verify [Enter] resets zabbix_cursor and starts Shift 2 cleanly
        handle_key_event(press(KeyCode::Enter), &mut engine, &mut ui, &save_path, 7);
        assert_eq!(engine.profile.shift_number, 2);
        assert_eq!(engine.cti, CtiState::Ready);
        assert_eq!(ui.zabbix_cursor, 0);
        assert!(ui.status_banner.contains("Shift 2 audit"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn acw_up_down_moves_fields_and_tab_switches_to_zabbix_portal_and_back() {
        let mut engine = setup_answered_engine();
        engine.apply(SimAction::Hangup).unwrap();
        assert_eq!(engine.cti, CtiState::AcwWrapUp);

        let mut ui = UiState::default();
        let unused = Path::new("/tmp/unused_acw_tab.json");
        assert_eq!(ui.focus, FocusPane::CallOrAcw);
        assert_eq!(ui.acw_form.field_idx, 0);

        handle_key_event(press(KeyCode::Down), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.acw_form.field_idx, 1);
        handle_key_event(press(KeyCode::Down), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.acw_form.field_idx, 2);
        handle_key_event(press(KeyCode::Up), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.acw_form.field_idx, 1);

        // Tab from ACW switches to Portal (and also works from field_idx == 3)
        handle_key_event(press(KeyCode::Char('6')), &mut engine, &mut ui, unused, 7);
        handle_key_event(press(KeyCode::Tab), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.focus, FocusPane::Portal);
        assert_eq!(ui.tab, PortalTab::Zabbix);

        // Link Zabbix incident while focused on Portal in ACW, then Tab back to ACW
        handle_key_event(press(KeyCode::Char('l')), &mut engine, &mut ui, unused, 7);
        assert!(
            engine
                .active_call
                .as_ref()
                .unwrap()
                .linked_zabbix_id
                .is_some()
        );
        handle_key_event(press(KeyCode::Tab), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.focus, FocusPane::CallOrAcw);

        // Verify Tab also escapes field_idx == 3
        handle_key_event(press(KeyCode::Up), &mut engine, &mut ui, unused, 7);
        handle_key_event(press(KeyCode::Up), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.acw_form.field_idx, 3);
        handle_key_event(press(KeyCode::Tab), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.focus, FocusPane::Portal);
    }

    #[test]
    fn manual_scroll_updates_on_up_down_and_resets_on_open_and_query_edit() {
        let mut engine = setup_answered_engine();
        let mut ui = UiState {
            manual_scroll: 5,
            ..Default::default()
        };
        let unused = Path::new("/tmp/unused_manual.json");

        // Opening '?' resets scroll to 0
        handle_key_event(press(KeyCode::Char('?')), &mut engine, &mut ui, unused, 7);
        assert!(ui.manual_open);
        assert_eq!(ui.manual_scroll, 0);

        // Down / Up update manual_scroll
        for _ in 0..4 {
            handle_key_event(press(KeyCode::Down), &mut engine, &mut ui, unused, 7);
        }
        assert_eq!(ui.manual_scroll, 4);
        handle_key_event(press(KeyCode::Up), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.manual_scroll, 3);

        // Editing query resets scroll to 0
        handle_key_event(press(KeyCode::Char('S')), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.manual_query, "S");
        assert_eq!(ui.manual_scroll, 0);

        handle_key_event(press(KeyCode::Down), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.manual_scroll, 1);
        handle_key_event(press(KeyCode::Backspace), &mut engine, &mut ui, unused, 7);
        assert_eq!(ui.manual_query, "");
        assert_eq!(ui.manual_scroll, 0);
    }
}
