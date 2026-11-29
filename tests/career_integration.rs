use isp_support_mini_game::content::{build_shift_queue, load_embedded_packs};
use isp_support_mini_game::save::{CURRENT_SCHEMA_VERSION, SaveFile, load_career, save_career};
use isp_support_mini_game::sim::models::{
    ActionError, AgentProfile, Cra195Risk, CtiState, DelayedConsequenceKind, DslProfile,
    EvidenceTag, GroundTruthFault, Rank, Skill, TicketCategory,
};
use isp_support_mini_game::sim::resolution::expected_solution;
use isp_support_mini_game::sim::state_machine::AcwSubmission;
use isp_support_mini_game::sim::{ShiftEngine, SimAction};

fn resolve_active_call_with_sops(engine: &mut ShiftEngine) {
    engine.apply(SimAction::SelectDialogue(0)).unwrap();
    let truth = engine.active_call.as_ref().unwrap().truth.clone();
    match &truth {
        GroundTruthFault::GhostSessionLock => {
            engine.apply(SimAction::IbsngClearGhostLock).unwrap();
        }
        GroundTruthFault::HomeSplitterOrPosNoise => {
            engine.apply(SimAction::SelectDialogue(3)).unwrap();
        }
        GroundTruthFault::Wifi24GhzOrVpnBottleneck => {
            engine.apply(SimAction::SelectDialogue(4)).unwrap();
        }
        GroundTruthFault::FiberPatchCordLooseOrBent => {
            engine.apply(SimAction::SelectDialogue(5)).unwrap();
        }
        GroundTruthFault::Mtu1500Fragmentation => {
            engine.apply(SimAction::SelectDialogue(6)).unwrap();
        }
        GroundTruthFault::VoipSipAlgOneWayAudio => {
            engine.apply(SimAction::SelectDialogue(7)).unwrap();
        }
        GroundTruthFault::TdLteBadPlacement => {
            engine.apply(SimAction::SelectDialogue(8)).unwrap();
        }
        GroundTruthFault::UnstableCopperNoisyForFastPath => {
            engine
                .apply(SimAction::NmsSwitchProfile(DslProfile::Interleaved))
                .unwrap();
        }
        GroundTruthFault::MokhaberatMdfJumperFault => {
            engine.apply(SimAction::SelectDialogue(3)).unwrap();
            engine.apply(SimAction::NmsPortReset).unwrap();
            engine.apply(SimAction::InspectLineMetrics).unwrap();
        }
        GroundTruthFault::FiberDropCutOutside | GroundTruthFault::PtPAlignmentOrNv2Mismatch => {
            engine.apply(SimAction::InspectOpticalMetrics).unwrap();
        }
        GroundTruthFault::RegionalZabbixOutage { problem_id } => {
            let pid = problem_id.clone();
            engine.apply(SimAction::AckZabbix(pid.clone())).unwrap();
            engine.apply(SimAction::LinkZabbixIncident(pid)).unwrap();
        }
        _ => {}
    }

    let linked = engine
        .active_call
        .as_ref()
        .and_then(|c| c.linked_zabbix_id.clone());
    let (cause, disp) = expected_solution(&truth);
    engine.apply(SimAction::Hangup).unwrap();
    engine
        .apply(SimAction::SubmitAcw(AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: cause,
            disposition: disp,
            linked_zabbix_id: linked,
            note: "Verified caller and resolved per Sabanet SOP".into(),
        }))
        .unwrap();
}

#[test]
fn multi_shift_career_resolves_cases_promotes_and_roundtrips_save() {
    let profile = AgentProfile::new();
    let (queue, zabbix) = build_shift_queue(profile.rank, 1, 777, 4);
    let mut engine = ShiftEngine::new(profile, queue, zabbix, vec![]);

    for _ in 0..4 {
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();
        resolve_active_call_with_sops(&mut engine);
    }

    assert_eq!(engine.cti, CtiState::ShiftEnded);
    assert_eq!(engine.kpis.fcr_count, 4);
    assert!(engine.profile.xp >= 200);
    assert_eq!(engine.profile.rank, Rank::Tier1);
    assert_eq!(engine.profile.cra_195_risk, Cra195Risk::Low);

    let tmp = std::env::temp_dir().join("sabanet_it_save.json");
    let _ = std::fs::remove_file(&tmp);
    let save = SaveFile {
        schema_version: CURRENT_SCHEMA_VERSION,
        seed: 777,
        profile: engine.profile.clone(),
        pending_consequences: engine.pending_consequences.clone(),
    };
    save_career(&tmp, &save).unwrap();
    let restored = load_career(&tmp).unwrap().unwrap();
    assert_eq!(restored.profile.rank, Rank::Tier1);
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn multi_shift_delayed_consequence_ripple_escalation_gates_and_rank4_zabbix_linking() {
    let packs = load_embedded_packs().unwrap();
    let tier2_pack = packs.iter().find(|p| p.rank == Rank::Tier2).unwrap();
    let noc_pack = packs
        .iter()
        .find(|p| p.rank == Rank::NocEnterprise)
        .unwrap();

    // Build specific Tier2 calls: Gamer Fast Path (triggers 2-shift delayed callback) and Mokhaberat MDF.
    let gamer_tpl = tier2_pack
        .cases
        .iter()
        .find(|c| c.id == "r3_gamer_fast_path")
        .unwrap();
    let mdf_tpl = tier2_pack
        .cases
        .iter()
        .find(|c| c.id == "r3_mokhaberat_mdf")
        .unwrap();

    let gamer_call =
        isp_support_mini_game::content::scenarios::build_call_from_template(gamer_tpl, 8001)
            .unwrap();
    let mdf_call =
        isp_support_mini_game::content::scenarios::build_call_from_template(mdf_tpl, 8002).unwrap();

    let mut profile = AgentProfile::new();
    profile.rank = Rank::Tier2;
    profile.shift_number = 1;
    profile.xp = 500;

    let mut engine = ShiftEngine::new(profile, vec![gamer_call, mdf_call], vec![], vec![]);

    // Call 1: Gamer requests FastPath on 7.4 dB SNR line -> agent gives in, scheduling a Shift 3 callback ripple.
    engine.apply(SimAction::Tick { paused: false }).unwrap();
    engine.apply(SimAction::Answer).unwrap();
    engine.apply(SimAction::SelectDialogue(0)).unwrap();
    engine
        .apply(SimAction::NmsSwitchProfile(DslProfile::FastPath))
        .unwrap();
    let (cause, disp) = expected_solution(&GroundTruthFault::UnstableCopperNoisyForFastPath);
    engine.apply(SimAction::Hangup).unwrap();
    engine
        .apply(SimAction::SubmitAcw(AcwSubmission {
            category: TicketCategory::SpeedPing,
            root_cause: cause,
            disposition: disp,
            linked_zabbix_id: None,
            note: "Switched to Fast Path at caller insistence".into(),
        }))
        .unwrap();
    assert_eq!(engine.pending_consequences.len(), 1);
    assert_eq!(
        engine.pending_consequences[0].kind,
        DelayedConsequenceKind::FastPathCallback
    );
    assert_eq!(engine.pending_consequences[0].trigger_on_shift, 3);

    // Call 2: Mokhaberat MDF escalation must fail without DirectMainJack, PortReset, and LineMetrics.
    engine.apply(SimAction::Tick { paused: false }).unwrap();
    engine.apply(SimAction::Answer).unwrap();
    engine.apply(SimAction::SelectDialogue(0)).unwrap();
    engine.apply(SimAction::Hangup).unwrap();
    let (mdf_cause, mdf_disp) = expected_solution(&GroundTruthFault::MokhaberatMdfJumperFault);
    let missing_err = engine
        .apply(SimAction::SubmitAcw(AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: mdf_cause,
            disposition: mdf_disp,
            linked_zabbix_id: None,
            note: "Premature MDF escalation".into(),
        }))
        .unwrap_err();
    assert!(matches!(
        missing_err,
        ActionError::MissingEscalationEvidence(_)
    ));

    // Record required evidence in ACW/talking via InspectLineMetrics, plus set remaining evidence tags via talking-equivalent or direct call setup.
    // Re-run a clean MDF call with full SOP prerequisites in talking state for FCR + credibility boost.
    let mdf_clean =
        isp_support_mini_game::content::scenarios::build_call_from_template(mdf_tpl, 8003).unwrap();
    engine.queue.push_back(mdf_clean);
    engine.apply(SimAction::InspectLineMetrics).unwrap();
    engine
        .apply(SimAction::SubmitAcw(AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: isp_support_mini_game::sim::models::RootCauseCode::CustomerInternalWiring,
            disposition: isp_support_mini_game::sim::models::Disposition::SolvedRemotely,
            linked_zabbix_id: None,
            note: "Checked line metrics before closing".into(),
        }))
        .unwrap();

    engine.apply(SimAction::Tick { paused: false }).unwrap();
    engine.apply(SimAction::Answer).unwrap();
    engine.apply(SimAction::SelectDialogue(0)).unwrap();
    engine.apply(SimAction::SelectDialogue(3)).unwrap(); // DirectMainJackAttempted
    engine.apply(SimAction::NmsPortReset).unwrap(); // PortResetAttempted
    engine.apply(SimAction::InspectLineMetrics).unwrap(); // LineMetricsInspected
    let mdf_ev = &engine.active_call.as_ref().unwrap().evidence;
    assert!(mdf_ev.contains(&EvidenceTag::DirectMainJackAttempted));
    assert!(mdf_ev.contains(&EvidenceTag::PortResetAttempted));
    assert!(mdf_ev.contains(&EvidenceTag::LineMetricsInspected));
    let cred_before = engine.profile.mokhaberat_credibility;
    engine.apply(SimAction::Hangup).unwrap();
    engine
        .apply(SimAction::SubmitAcw(AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: mdf_cause,
            disposition: mdf_disp,
            linked_zabbix_id: None,
            note: "Verified Main-Jack, Port Reset, and SNR/Attenuation before MDF escalation"
                .into(),
        }))
        .unwrap();
    assert_eq!(engine.cti, CtiState::ShiftEnded);
    assert_eq!(engine.profile.mokhaberat_credibility, cred_before + 5);
    assert!(engine.profile.skill_points >= 1);
    engine
        .apply(SimAction::SpendSkillPoint(Skill::Tech))
        .unwrap();

    // Shift 2: consequence is scheduled for Shift 3, so Shift 2 carries it forward untouched.
    let (q2, z2) = build_shift_queue(Rank::Tier2, 2, 101, 1);
    engine.start_next_shift(q2, z2);
    assert_eq!(engine.profile.shift_number, 2);
    assert!(engine.shift_notices.is_empty());
    assert_eq!(engine.pending_consequences.len(), 1);

    // Shift 3: FastPathCallback ripple fires on shift start, reducing QA and nerves with notice.
    let (q3, z3) = build_shift_queue(Rank::Tier2, 3, 102, 1);
    let nerves_before_s3 = engine.profile.nerves;
    engine.start_next_shift(q3, z3);
    assert_eq!(engine.profile.shift_number, 3);
    assert!(engine.pending_consequences.is_empty());
    assert_eq!(engine.kpis.qa_score, 85);
    assert_eq!(
        engine.profile.nerves,
        ((nerves_before_s3 + 35).min(100) - 12).clamp(0, 100)
    );
    assert_eq!(engine.shift_notices.len(), 1);
    assert!(engine.shift_notices[0].contains("Peyman Alavi"));

    // Rank 4 NOC Zabbix outage linking integration check.
    let outage_tpl = noc_pack
        .cases
        .iter()
        .find(|c| c.id == "r4_pardis_excavation_outage")
        .unwrap();
    let outage_call =
        isp_support_mini_game::content::scenarios::build_call_from_template(outage_tpl, 9001)
            .unwrap();
    let (_, noc_zabbix) = build_shift_queue(Rank::NocEnterprise, 4, 202, 1);
    let mut noc_profile = engine.profile.clone();
    noc_profile.rank = Rank::NocEnterprise;
    let mut noc_engine = ShiftEngine::new(noc_profile, vec![outage_call], noc_zabbix, vec![]);

    noc_engine.apply(SimAction::Tick { paused: false }).unwrap();
    noc_engine.apply(SimAction::Answer).unwrap();
    noc_engine.apply(SimAction::SelectDialogue(0)).unwrap();

    let zbx_id = noc_engine.zabbix[0].id.clone();
    assert_eq!(zbx_id, "ZBX-PARDIS-01");
    noc_engine
        .apply(SimAction::AckZabbix(zbx_id.clone()))
        .unwrap();
    assert!(noc_engine.zabbix[0].acked);
    noc_engine
        .apply(SimAction::LinkZabbixIncident(zbx_id.clone()))
        .unwrap();
    assert!(
        noc_engine
            .active_call
            .as_ref()
            .unwrap()
            .evidence
            .contains(&EvidenceTag::ZabbixOutageChecked)
    );

    let (noc_cause, noc_disp) = expected_solution(&GroundTruthFault::RegionalZabbixOutage {
        problem_id: zbx_id.clone(),
    });
    noc_engine.apply(SimAction::Hangup).unwrap();
    noc_engine
        .apply(SimAction::SubmitAcw(AcwSubmission {
            category: TicketCategory::OutageNoc,
            root_cause: noc_cause,
            disposition: noc_disp,
            linked_zabbix_id: Some(zbx_id),
            note: "Correlated Pardis LOS callers to master OLT excavation alert".into(),
        }))
        .unwrap();
    assert_eq!(noc_engine.kpis.fcr_count, 1);
    assert_eq!(noc_engine.cti, CtiState::ShiftEnded);
}
