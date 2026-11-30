use isp_support_mini_game::content::build_shift_queue;
use isp_support_mini_game::sim::models::{AgentProfile, CtiState, Rank, TicketCategory};
use isp_support_mini_game::sim::resolution::expected_solution;
use isp_support_mini_game::sim::state_machine::AcwSubmission;
use isp_support_mini_game::sim::{ShiftEngine, SimAction};
use isp_support_mini_game::tui::app::{PortalTab, UiState};
use isp_support_mini_game::tui::views::render_workspace;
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

fn assert_no_rtl_chars(text: &str, context: &str) {
    for ch in text.chars() {
        let cp = ch as u32;
        let is_rtl = matches!(
            cp,
            0x0590..=0x05FF
                | 0x0600..=0x06FF
                | 0x0750..=0x077F
                | 0x08A0..=0x08FF
                | 0xFB50..=0xFDFF
                | 0xFE70..=0xFEFF
        );
        assert!(
            !is_rtl,
            "Unexpected RTL/non-English character {ch:?} (U+{cp:04X}) in {context}"
        );
    }
}

#[test]
fn renders_all_six_portal_tabs_acw_and_manual_at_100x30_without_panic() {
    let (queue, zabbix) = build_shift_queue(Rank::NocEnterprise, 9, 123, 1);
    let mut profile = AgentProfile::new();
    profile.rank = Rank::NocEnterprise;
    let mut engine = ShiftEngine::new(profile, queue, zabbix, vec![]);
    engine
        .shift_notices
        .push("QA Audit flagged unverified call.".into());

    let backend = TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut ui = UiState::default();

    // Ready state renders shift_notices and full Agent HUD metrics at 100x30
    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();
    let ready_text = buffer_text(&terminal);
    assert!(ready_text.contains("Shift Notices:"));
    assert!(ready_text.contains("QA Audit flagged unverified call."));
    assert!(ready_text.contains("Nerves:"));
    assert!(ready_text.contains("FCR:"));
    assert!(ready_text.contains("QA:"));
    assert!(ready_text.contains("195:"));
    assert_no_rtl_chars(&ready_text, "Ready shift notices");

    engine.apply(SimAction::Tick { paused: false }).unwrap();
    engine.apply(SimAction::Answer).unwrap();

    let expected_tab_titles = [
        (PortalTab::Crm, "CRM / ecare.sabanet.ir"),
        (PortalTab::Ibsng, "IBSng AAA Admin"),
        (PortalTab::Nms, "Huawei Access NMS"),
        (PortalTab::AcsCpe, "TR-069 / ACS & CPE Mirror"),
        (PortalTab::Cli, "Diagnostics Terminal (AS39501)"),
        (PortalTab::Zabbix, "Zabbix NOC Problems"),
    ];

    for (tab, expected_title) in expected_tab_titles {
        ui.tab = tab;
        terminal
            .draw(|f| render_workspace(f, &engine, &ui))
            .unwrap();
        let text = buffer_text(&terminal);
        assert!(
            text.contains(expected_title),
            "Missing title `{expected_title}` when rendering {tab:?}"
        );
        assert!(text.contains("[UNVERIFIED]"));
        assert!(text.contains("Nerves:"));
        assert!(text.contains("FCR:"));
        assert!(text.contains("QA:"));
        assert!(text.contains("195:"));
        assert_no_rtl_chars(&text, &format!("tab {tab:?}"));
    }

    // Dialogue option index 10 scrolls cleanly into view when dialogue_cursor = 10
    ui.dialogue_cursor = 0;
    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();
    assert!(!buffer_text(&terminal).contains("Confirm 24h Port Release"));
    ui.dialogue_cursor = 10;
    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();
    let scrolled_dialogue = buffer_text(&terminal);
    assert!(scrolled_dialogue.contains("Confirm 24h Port Release"));
    assert_no_rtl_chars(&scrolled_dialogue, "Scrolled dialogue");

    // Verifying caller flips header badge to [VERIFIED] unclipped
    engine.apply(SimAction::SelectDialogue(0)).unwrap();
    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();
    assert!(buffer_text(&terminal).contains("[VERIFIED]"));

    // Field Manual search + vertical scroll to bottom entries
    ui.manual_open = true;
    ui.manual_query = String::new();
    ui.manual_scroll = 0;
    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();
    assert!(!buffer_text(&terminal).contains("Port Release & 195"));

    ui.manual_scroll = 8;
    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();
    let scrolled_manual = buffer_text(&terminal);
    assert!(scrolled_manual.contains("Port Release & 195"));
    assert_no_rtl_chars(&scrolled_manual, "Scrolled Field Manual");

    ui.manual_query = "SNR".into();
    ui.manual_scroll = 0;
    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();
    let manual_text = buffer_text(&terminal);
    assert!(manual_text.contains("Field Manual"));
    assert!(manual_text.contains("ADSL SNR & Attenuation"));
    assert_no_rtl_chars(&manual_text, "Field Manual");
    ui.manual_open = false;

    let truth = engine.active_call.as_ref().unwrap().truth.clone();
    let linked = Some(engine.zabbix[0].id.clone());
    engine.apply(SimAction::Hangup).unwrap();
    assert_eq!(engine.cti, CtiState::AcwWrapUp);
    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();
    let acw_text = buffer_text(&terminal);
    assert!(acw_text.contains("ACW Wrap-Up"));
    assert!(acw_text.contains("Up/Down=Field"));
    assert!(acw_text.contains("Tab=Portal"));
    assert_no_rtl_chars(&acw_text, "ACW Wrap-Up");

    let (cause, disp) = expected_solution(&truth);
    engine
        .apply(SimAction::SubmitAcw(AcwSubmission {
            category: TicketCategory::OutageNoc,
            root_cause: cause,
            disposition: disp,
            linked_zabbix_id: linked,
            note: "Resolved during TUI snapshot test".into(),
        }))
        .unwrap();
    assert_eq!(engine.cti, CtiState::ShiftEnded);

    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();
    let shift_end_text = buffer_text(&terminal);
    assert!(shift_end_text.contains("SHIFT 1 COMPLETE"));
    assert!(shift_end_text.contains("Spend Skill Points"));
    assert_no_rtl_chars(&shift_end_text, "ShiftEnded");
}

#[test]
fn renders_resize_warning_guard_at_80x24() {
    let (queue, zabbix) = build_shift_queue(Rank::Trainee, 1, 777, 2);
    let engine = ShiftEngine::new(AgentProfile::new(), queue, zabbix, vec![]);
    let ui = UiState::default();

    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render_workspace(f, &engine, &ui))
        .unwrap();

    let text = buffer_text(&terminal);
    assert!(text.contains("Resize Required"));
    assert!(text.contains("Terminal too small (80x24)"));
    assert!(text.contains("100x30"));
    assert_no_rtl_chars(&text, "80x24 resize warning");
}
