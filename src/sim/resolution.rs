use crate::sim::models::{
    AccessNmsState, ActionError, ActiveCall, AgentProfile, Cra195Risk, DelayedConsequence,
    DelayedConsequenceKind, Disposition, DslProfile, GroundTruthFault, RootCauseCode, ShiftKpis,
    Skill,
};
use crate::sim::state_machine::{AcwSubmission, validate_acw_submission};

/// Outcome summary and RPG/KPI deltas produced when grading an ACW submission.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolutionOutcome {
    pub fcr: bool,
    pub csat: f32,
    pub qa_delta: i32,
    pub xp_gained: u32,
    pub nerves_delta: i32,
    pub credibility_delta: i32,
    pub summary: String,
    pub delayed: Vec<DelayedConsequence>,
}

/// Maps each ground-truth fault to its canonical root-cause code and disposition.
pub fn expected_solution(truth: &GroundTruthFault) -> (RootCauseCode, Disposition) {
    match truth {
        GroundTruthFault::WrongPppoePassword => (
            RootCauseCode::AuthCredentialsOrLock,
            Disposition::SolvedRemotely,
        ),
        GroundTruthFault::GhostSessionLock => (
            RootCauseCode::AuthCredentialsOrLock,
            Disposition::ResolvedIbsng,
        ),
        GroundTruthFault::QuotaExhaustedWalledGarden => (
            RootCauseCode::BillingOrFupThrottle,
            Disposition::TransferSalesOrBilling,
        ),
        GroundTruthFault::HomeSplitterOrPosNoise => (
            RootCauseCode::CustomerInternalWiring,
            Disposition::SolvedRemotely,
        ),
        GroundTruthFault::DeadLandline20117 => (
            RootCauseCode::Landline20117Fault,
            Disposition::ReferLandline20117,
        ),
        GroundTruthFault::Wifi24GhzOrVpnBottleneck => (
            RootCauseCode::CustomerCpeOrWifiConfig,
            Disposition::GuidedCpeConfig,
        ),
        GroundTruthFault::FiberPatchCordLooseOrBent => (
            RootCauseCode::CustomerInternalWiring,
            Disposition::SolvedRemotely,
        ),
        GroundTruthFault::FiberCustomerPowerOutageDyingGasp => (
            RootCauseCode::CustomerPowerOutage,
            Disposition::SolvedRemotely,
        ),
        GroundTruthFault::FiberDropCutOutside => (
            RootCauseCode::ExternalFiberCut,
            Disposition::DispatchFieldTech,
        ),
        GroundTruthFault::TdLteBadPlacement => (
            RootCauseCode::TdLteCoverageOrSector,
            Disposition::GuidedCpeConfig,
        ),
        GroundTruthFault::TdLteSectorCongestion => (
            RootCauseCode::TdLteCoverageOrSector,
            Disposition::EscalateTier2,
        ),
        GroundTruthFault::Mtu1500Fragmentation => {
            (RootCauseCode::MtuOrDnsRouting, Disposition::GuidedCpeConfig)
        }
        GroundTruthFault::CgnatRemoteAccessMismatch => (
            RootCauseCode::CgnatLimitation,
            Disposition::TransferSalesOrBilling,
        ),
        GroundTruthFault::PortReleaseSlaDelay => (
            RootCauseCode::PortReleaseSla,
            Disposition::ProcessPortRelease,
        ),
        GroundTruthFault::UnstableCopperNoisyForFastPath => (
            RootCauseCode::MokhaberatLineOrMdf,
            Disposition::ResolvedProfileOrReset,
        ),
        GroundTruthFault::VoipSipAlgOneWayAudio => {
            (RootCauseCode::VoipSipOrAlg, Disposition::GuidedCpeConfig)
        }
        GroundTruthFault::VoipAuth403OrTimeout408 => {
            (RootCauseCode::VoipSipOrAlg, Disposition::EscalateTier2)
        }
        GroundTruthFault::MokhaberatMdfJumperFault => (
            RootCauseCode::MokhaberatLineOrMdf,
            Disposition::EscalateMokhaberatMdf,
        ),
        GroundTruthFault::RegionalZabbixOutage { .. } => (
            RootCauseCode::RegionalZabbixOutage,
            Disposition::LinkMasterZabbixIncident,
        ),
        GroundTruthFault::TicInternationalTransitLoss => {
            (RootCauseCode::TicUpstreamLoss, Disposition::EscalateTier2)
        }
        GroundTruthFault::PtPAlignmentOrNv2Mismatch => (
            RootCauseCode::EnterprisePtPOrBgp,
            Disposition::DispatchFieldTech,
        ),
        GroundTruthFault::BgpPeerMisconfigOrDown => (
            RootCauseCode::EnterprisePtPOrBgp,
            Disposition::EscalateTier2,
        ),
    }
}

/// Validates ACW wrap-up, grades FCR/CSAT/QA/XP/credibility, updates KPIs, and emits delayed consequences.
pub fn evaluate_resolution(
    call: &ActiveCall,
    acw: &AcwSubmission,
    profile: &mut AgentProfile,
    kpis: &mut ShiftKpis,
) -> Result<ResolutionOutcome, ActionError> {
    validate_acw_submission(call, acw)?;

    let (expected_cause, expected_disp) = expected_solution(&call.truth);
    let cause_ok = acw.root_cause == expected_cause;
    let disp_ok = acw.disposition == expected_disp;
    let remote_needed = matches!(
        call.truth,
        GroundTruthFault::GhostSessionLock
            | GroundTruthFault::HomeSplitterOrPosNoise
            | GroundTruthFault::Wifi24GhzOrVpnBottleneck
            | GroundTruthFault::FiberPatchCordLooseOrBent
            | GroundTruthFault::Mtu1500Fragmentation
            | GroundTruthFault::TdLteBadPlacement
            | GroundTruthFault::VoipSipAlgOneWayAudio
    );
    let remote_done = !remote_needed || call.remote_fix_applied;
    let fcr = cause_ok && disp_ok && remote_done;

    let mut qa_delta = if fcr { 2 } else { -8 };
    let mut credibility_delta = 0;
    let nerves_delta = if fcr { 2 } else { -8 };
    let mut delayed = Vec::new();

    if call.auth_violation_recorded {
        qa_delta -= 12;
        delayed.push(DelayedConsequence {
            trigger_on_shift: profile.shift_number + 1,
            kind: DelayedConsequenceKind::QaIdentityAuditFlag,
            subscriber_name: call.subscriber.owner_name.clone(),
            summary: "QA Audit flagged unverified sensitive action on prior call.".into(),
            qa_delta: -15,
            credibility_delta: 0,
            nerves_delta: -5,
        });
    }

    if let AccessNmsState::Copper {
        channel_mode: DslProfile::FastPath,
        ds_snr_db,
        ..
    } = call.nms
        && ds_snr_db < 9.0
        && acw.disposition == Disposition::ResolvedProfileOrReset
    {
        delayed.push(DelayedConsequence {
            trigger_on_shift: profile.shift_number + 2,
            kind: DelayedConsequenceKind::FastPathCallback,
            subscriber_name: call.subscriber.owner_name.clone(),
            summary:
                "Gamer called back furious after 30+ drops/day from Fast Path on 7 dB SNR line."
                    .into(),
            qa_delta: -15,
            credibility_delta: 0,
            nerves_delta: -12,
        });
    }

    if !fcr
        && matches!(
            acw.disposition,
            Disposition::EscalateMokhaberatMdf | Disposition::DispatchFieldTech
        )
    {
        credibility_delta -= 12;
        delayed.push(DelayedConsequence {
            trigger_on_shift: profile.shift_number + 1,
            kind: DelayedConsequenceKind::BouncedMokhaberatTicket,
            subscriber_name: call.subscriber.owner_name.clone(),
            summary:
                "Field/Mokhaberat bounced ticket back: fault was actually customer-side or 20117."
                    .into(),
            qa_delta: -10,
            credibility_delta: -10,
            nerves_delta: -8,
        });
    } else if fcr
        && matches!(
            acw.disposition,
            Disposition::EscalateMokhaberatMdf | Disposition::DispatchFieldTech
        )
    {
        credibility_delta += 5;
    }

    if call.truth == GroundTruthFault::PortReleaseSlaDelay && !fcr {
        profile.cra_195_risk = match profile.cra_195_risk {
            Cra195Risk::Low => Cra195Risk::Elevated,
            _ => Cra195Risk::Audit,
        };
        delayed.push(DelayedConsequence {
            trigger_on_shift: profile.shift_number + 1,
            kind: DelayedConsequenceKind::Cra195Inquiry,
            subscriber_name: call.subscriber.owner_name.clone(),
            summary: "CRA 195 complaint filed over delayed 24h Port Release.".into(),
            qa_delta: -18,
            credibility_delta: 0,
            nerves_delta: -15,
        });
    }

    let csat = if fcr {
        (3.5 + (call.patience as f32 / 100.0) * 1.5).min(5.0)
    } else {
        (1.5 + (call.patience as f32 / 100.0) * 1.5).min(3.2)
    };

    let xp_gained = if fcr {
        50 + (profile.rank as u32) * 15
    } else if cause_ok || disp_ok {
        20
    } else {
        10
    };

    profile.xp += xp_gained;
    profile.nerves = (profile.nerves + nerves_delta).clamp(0, 100);
    profile.mokhaberat_credibility =
        (profile.mokhaberat_credibility + credibility_delta).clamp(0, 100);

    kpis.calls_handled += 1;
    kpis.total_handle_secs += call.talk_secs + call.hold_secs + call.acw_secs;
    if fcr {
        kpis.fcr_count += 1;
    }
    kpis.qa_score = (kpis.qa_score + qa_delta).clamp(0, 100);
    kpis.csat_sum += csat;
    kpis.csat_count += 1;

    let summary = if fcr {
        format!("Clean FCR ({expected_disp:?}) | +{xp_gained} XP | CSAT {csat:.1}")
    } else {
        format!(
            "Missed root cause/disposition (expected {expected_cause:?} -> {expected_disp:?}) | +{xp_gained} XP | CSAT {csat:.1}"
        )
    };

    Ok(ResolutionOutcome {
        fcr,
        csat,
        qa_delta,
        xp_gained,
        nerves_delta,
        credibility_delta,
        summary,
        delayed,
    })
}

/// Spends one unspent skill point to raise an agent RPG stat up to the cap of 10.
pub fn spend_skill_point(profile: &mut AgentProfile, skill: Skill) -> Result<(), ActionError> {
    if profile.skill_points == 0 {
        return Err(ActionError::ActionNotApplicable(
            "No unspent skill points available".into(),
        ));
    }
    let stat = match skill {
        Skill::Tech => &mut profile.stats.tech,
        Skill::Empathy => &mut profile.stats.empathy,
        Skill::Bureaucracy => &mut profile.stats.bureaucracy,
    };
    if *stat >= 10 {
        return Err(ActionError::ActionNotApplicable(
            "Skill is already at maximum level 10".into(),
        ));
    }
    *stat += 1;
    profile.skill_points -= 1;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::*;
    use std::collections::BTreeSet;

    fn call_for_resolution(truth: GroundTruthFault) -> ActiveCall {
        ActiveCall {
            call_id: "R-1".into(),
            dnis: "1524-Tech".into(),
            caller_id: "09120001111".into(),
            caller_id_matched: true,
            identity_verified: true,
            mood: CallerMood::Calm,
            patience: 85,
            talk_secs: 90,
            hold_secs: 10,
            acw_secs: 20,
            transcript: vec![],
            available_options: vec![],
            used_options: BTreeSet::new(),
            subscriber: Subscriber {
                subscriber_id: 50,
                owner_name: "Ali".into(),
                national_id_last4: "9999".into(),
                shahkar_verified: true,
                registered_mobile: "09120001111".into(),
                service_line: "02144001122".into(),
                city_region: "Tehran".into(),
                service_tech: ServiceTech::Adsl2Plus,
                plan_name: "ADSL 16M".into(),
                status: AccountStatus::Active,
                intl_gb_left: 20.0,
                dom_gb_left: 50.0,
                days_left: 10,
                topology: AccessTopology::Copper {
                    center: "C1".into(),
                    mdf: "M1".into(),
                    cabinet: "K1".into(),
                    pair: "12".into(),
                    dslam_port: "0/0/1".into(),
                },
                prior_tickets: vec![],
                has_active_195_warning: false,
            },
            ibsng: IbsngState {
                user_id: 50,
                username: "02144001122".into(),
                group: "ADSL".into(),
                remaining_gb: 20.0,
                locked: false,
                mac_bound: None,
                static_ip: None,
                multi_login_cap: 1,
                active_session: None,
                logs: vec![],
            },
            nms: AccessNmsState::Copper {
                oper_up: true,
                standard: "G992.5".into(),
                channel_mode: DslProfile::FastPath,
                g_inp: false,
                sra: false,
                ds_rate_kbps: 16000,
                ds_max_kbps: 17000,
                us_rate_kbps: 1024,
                ds_snr_db: 7.1,
                us_snr_db: 8.0,
                ds_att_db: 38.0,
                us_att_db: 21.0,
                fec: 500,
                crc: 40,
                es: 5,
                ses: 1,
                uas: 0,
            },
            tr069: Tr069State {
                last_inform_mins_ago: 1,
                uptime_secs: 500,
                firmware: "1.0".into(),
                external_ip: "100.64.0.1".into(),
                connected_hosts: 1,
                last_ping_loss_pct: None,
                last_ping_avg_ms: None,
            },
            cpe: CpeLocalState {
                model: CpeModel::TpLinkW8961N,
                wan_mode: "PPPoE".into(),
                vpi_vci: Some((0, 35)),
                mtu: 1492,
                sip_alg_enabled: false,
                wifi_24ghz_only: false,
                vpn_active: false,
                dns_servers: ("Auto".into(), "Auto".into()),
                splitter_bypassed: false,
                main_jack_tested: false,
                fiber_cord_reseated: false,
                modem_repositioned: false,
            },
            truth,
            evidence: BTreeSet::new(),
            remote_fix_applied: false,
            linked_zabbix_id: None,
            auth_violation_recorded: false,
        }
    }

    #[test]
    fn fast_path_on_noisy_copper_line_triggers_delayed_callback() {
        let call = call_for_resolution(GroundTruthFault::UnstableCopperNoisyForFastPath);
        let mut profile = AgentProfile::new();
        let mut kpis = ShiftKpis::default();
        let acw = AcwSubmission {
            category: TicketCategory::SpeedPing,
            root_cause: RootCauseCode::MokhaberatLineOrMdf,
            disposition: Disposition::ResolvedProfileOrReset,
            linked_zabbix_id: None,
            note: "Forced Fast Path for gamer".into(),
        };
        let out = evaluate_resolution(&call, &acw, &mut profile, &mut kpis).unwrap();
        assert_eq!(out.delayed.len(), 1);
        assert_eq!(
            out.delayed[0].kind,
            DelayedConsequenceKind::FastPathCallback
        );
    }

    #[test]
    fn dead_landline_misrouted_to_field_tech_penalizes_credibility() {
        let mut call = call_for_resolution(GroundTruthFault::DeadLandline20117);
        call.evidence.insert(EvidenceTag::LineMetricsInspected);
        let mut profile = AgentProfile::new();
        let mut kpis = ShiftKpis::default();
        let acw = AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: RootCauseCode::ExternalFiberCut,
            disposition: Disposition::DispatchFieldTech,
            linked_zabbix_id: None,
            note: "Sent field tech".into(),
        };
        let out = evaluate_resolution(&call, &acw, &mut profile, &mut kpis).unwrap();
        assert!(!out.fcr);
        assert!(out.credibility_delta < 0);
        assert_eq!(profile.mokhaberat_credibility, 63);
        assert_eq!(out.delayed.len(), 1);
        assert_eq!(
            out.delayed[0].kind,
            DelayedConsequenceKind::BouncedMokhaberatTicket
        );
    }

    #[test]
    fn clean_fcr_updates_kpis_xp_csat_and_nerves() {
        let mut call = call_for_resolution(GroundTruthFault::HomeSplitterOrPosNoise);
        call.remote_fix_applied = true;
        call.patience = 100;
        let mut profile = AgentProfile::new();
        profile.rank = Rank::Tier1;
        profile.nerves = 90;
        let mut kpis = ShiftKpis::default();
        let acw = AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: RootCauseCode::CustomerInternalWiring,
            disposition: Disposition::SolvedRemotely,
            linked_zabbix_id: None,
            note: "Bypassed POS splitter to main jack".into(),
        };

        let out = evaluate_resolution(&call, &acw, &mut profile, &mut kpis).unwrap();
        assert!(out.fcr);
        assert_eq!(out.qa_delta, 2);
        assert_eq!(out.xp_gained, 80); // 50 + 2 * 15
        assert_eq!(out.nerves_delta, 2);
        assert!((out.csat - 5.0).abs() < f32::EPSILON);
        assert!(out.delayed.is_empty());

        assert_eq!(profile.xp, 80);
        assert_eq!(profile.nerves, 92);
        assert_eq!(kpis.calls_handled, 1);
        assert_eq!(kpis.total_handle_secs, 120);
        assert_eq!(kpis.fcr_count, 1);
        assert_eq!(kpis.qa_score, 100);
        assert_eq!(kpis.csat_count, 1);
    }

    #[test]
    fn remote_fix_required_faults_fail_fcr_without_remote_fix() {
        let call = call_for_resolution(GroundTruthFault::GhostSessionLock);
        let mut profile = AgentProfile::new();
        let mut kpis = ShiftKpis::default();
        let acw = AcwSubmission {
            category: TicketCategory::AuthPppoe,
            root_cause: RootCauseCode::AuthCredentialsOrLock,
            disposition: Disposition::ResolvedIbsng,
            linked_zabbix_id: None,
            note: "Cleared lock".into(),
        };
        let out = evaluate_resolution(&call, &acw, &mut profile, &mut kpis).unwrap();
        assert!(!out.fcr);
        assert_eq!(out.xp_gained, 20);
        assert_eq!(out.qa_delta, -8);
        assert_eq!(kpis.qa_score, 92);
    }

    #[test]
    fn auth_violation_and_port_release_sla_delay_trigger_delayed_consequences() {
        let mut call = call_for_resolution(GroundTruthFault::WrongPppoePassword);
        call.auth_violation_recorded = true;
        let mut profile = AgentProfile::new();
        let mut kpis = ShiftKpis::default();
        let acw = AcwSubmission {
            category: TicketCategory::AuthPppoe,
            root_cause: RootCauseCode::AuthCredentialsOrLock,
            disposition: Disposition::SolvedRemotely,
            linked_zabbix_id: None,
            note: "Reset PPPoE password".into(),
        };
        let out = evaluate_resolution(&call, &acw, &mut profile, &mut kpis).unwrap();
        assert_eq!(out.qa_delta, -10); // +2 - 12
        assert_eq!(out.delayed.len(), 1);
        assert_eq!(
            out.delayed[0].kind,
            DelayedConsequenceKind::QaIdentityAuditFlag
        );

        let port_call = call_for_resolution(GroundTruthFault::PortReleaseSlaDelay);
        let bad_acw = AcwSubmission {
            category: TicketCategory::PortRelease195,
            root_cause: RootCauseCode::BillingOrFupThrottle,
            disposition: Disposition::TransferSalesOrBilling,
            linked_zabbix_id: None,
            note: "Transferred to billing".into(),
        };
        let out2 = evaluate_resolution(&port_call, &bad_acw, &mut profile, &mut kpis).unwrap();
        assert_eq!(profile.cra_195_risk, Cra195Risk::Elevated);
        assert_eq!(out2.delayed.len(), 1);
        assert_eq!(out2.delayed[0].kind, DelayedConsequenceKind::Cra195Inquiry);
    }

    #[test]
    fn valid_mokhaberat_escalation_awards_credibility_bonus() {
        let mut call = call_for_resolution(GroundTruthFault::MokhaberatMdfJumperFault);
        call.evidence.insert(EvidenceTag::DirectMainJackAttempted);
        call.evidence.insert(EvidenceTag::PortResetAttempted);
        call.evidence.insert(EvidenceTag::LineMetricsInspected);
        let mut profile = AgentProfile::new();
        let mut kpis = ShiftKpis::default();
        let acw = AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: RootCauseCode::MokhaberatLineOrMdf,
            disposition: Disposition::EscalateMokhaberatMdf,
            linked_zabbix_id: None,
            note: "Main jack tested, DSLAM reset, SNR 6.2".into(),
        };
        let out = evaluate_resolution(&call, &acw, &mut profile, &mut kpis).unwrap();
        assert!(out.fcr);
        assert_eq!(out.credibility_delta, 5);
        assert_eq!(profile.mokhaberat_credibility, 80);
        assert!(out.delayed.is_empty());
    }

    #[test]
    fn voip_sip_alg_requires_remote_fix_and_respects_w8961n_constraint() {
        use crate::sim::diagnostics::apply_coaching_effect;

        let mut w8961n_call = call_for_resolution(GroundTruthFault::VoipSipAlgOneWayAudio);
        w8961n_call.cpe.model = CpeModel::TpLinkW8961N;
        w8961n_call.cpe.sip_alg_enabled = true;
        let stats = AgentStats::default();
        let msg =
            apply_coaching_effect(&mut w8961n_call, DialogueEffect::CoachDisableSipAlg, &stats);
        assert!(msg.contains("TD-W8961N"));
        assert!(!w8961n_call.remote_fix_applied);

        let acw = AcwSubmission {
            category: TicketCategory::VoipSip,
            root_cause: RootCauseCode::VoipSipOrAlg,
            disposition: Disposition::GuidedCpeConfig,
            linked_zabbix_id: None,
            note: "Attempted SIP ALG coaching".into(),
        };
        let mut profile = AgentProfile::new();
        let mut kpis = ShiftKpis::default();
        let out_blocked = evaluate_resolution(&w8961n_call, &acw, &mut profile, &mut kpis).unwrap();
        assert!(!out_blocked.fcr);

        let mut w9970_call = call_for_resolution(GroundTruthFault::VoipSipAlgOneWayAudio);
        w9970_call.cpe.model = CpeModel::TpLinkW9970;
        w9970_call.cpe.sip_alg_enabled = true;
        apply_coaching_effect(&mut w9970_call, DialogueEffect::CoachDisableSipAlg, &stats);
        assert!(w9970_call.remote_fix_applied);
        let out_fixed = evaluate_resolution(&w9970_call, &acw, &mut profile, &mut kpis).unwrap();
        assert!(out_fixed.fcr);
    }

    #[test]
    fn multiple_delayed_consequences_accumulate_without_overwrite() {
        let mut call = call_for_resolution(GroundTruthFault::PortReleaseSlaDelay);
        call.auth_violation_recorded = true;
        call.evidence.insert(EvidenceTag::LineMetricsInspected);
        let mut profile = AgentProfile::new();
        let mut kpis = ShiftKpis::default();
        let acw = AcwSubmission {
            category: TicketCategory::PortRelease195,
            root_cause: RootCauseCode::ExternalFiberCut,
            disposition: Disposition::DispatchFieldTech,
            linked_zabbix_id: None,
            note: "Dispatched field tech without verifying caller".into(),
        };

        let out = evaluate_resolution(&call, &acw, &mut profile, &mut kpis).unwrap();
        let kinds: Vec<DelayedConsequenceKind> = out.delayed.iter().map(|d| d.kind).collect();
        assert_eq!(kinds.len(), 3);
        assert!(kinds.contains(&DelayedConsequenceKind::QaIdentityAuditFlag));
        assert!(kinds.contains(&DelayedConsequenceKind::BouncedMokhaberatTicket));
        assert!(kinds.contains(&DelayedConsequenceKind::Cra195Inquiry));
    }

    #[test]
    fn spend_skill_point_enforces_points_and_level_cap() {
        let mut profile = AgentProfile::new();
        assert!(matches!(
            spend_skill_point(&mut profile, Skill::Tech).unwrap_err(),
            ActionError::ActionNotApplicable(_)
        ));

        profile.skill_points = 2;
        spend_skill_point(&mut profile, Skill::Bureaucracy).unwrap();
        assert_eq!(profile.stats.bureaucracy, 2);
        assert_eq!(profile.skill_points, 1);

        profile.stats.empathy = 10;
        assert!(matches!(
            spend_skill_point(&mut profile, Skill::Empathy).unwrap_err(),
            ActionError::ActionNotApplicable(_)
        ));
        assert_eq!(profile.skill_points, 1);
    }
}
