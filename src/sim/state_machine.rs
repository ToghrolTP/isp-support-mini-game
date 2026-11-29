use crate::sim::models::{
    AccessNmsState, ActionError, ActiveCall, BreakKind, CtiState, Disposition, EvidenceTag, Rank,
    RootCauseCode, TicketCategory,
};

/// Events that drive CTI agent-state transitions during a shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtiTrigger {
    InboundRing,
    Answer,
    ToggleHold,
    Hangup,
    Transfer,
    SubmitAcw,
    TakeBreak(BreakKind),
    EndBreak,
    ShiftClockExpired,
}

/// Wrap-up ticket payload submitted when completing After-Call Work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcwSubmission {
    pub category: TicketCategory,
    pub root_cause: RootCauseCode,
    pub disposition: Disposition,
    pub linked_zabbix_id: Option<String>,
    pub note: String,
}

/// Computes the next CTI state, deferring shift end while a call or ACW is active.
pub fn transition_cti(
    current: CtiState,
    trigger: CtiTrigger,
    shift_expired: bool,
) -> Result<CtiState, ActionError> {
    match (current, trigger) {
        (CtiState::Ready, CtiTrigger::InboundRing) => Ok(CtiState::Ringing),
        (CtiState::Ringing, CtiTrigger::Answer) => Ok(CtiState::Talking),
        (CtiState::Talking, CtiTrigger::ToggleHold) => Ok(CtiState::Hold),
        (CtiState::Hold, CtiTrigger::ToggleHold) => Ok(CtiState::Talking),
        (CtiState::Talking | CtiState::Hold, CtiTrigger::Hangup | CtiTrigger::Transfer) => {
            Ok(CtiState::AcwWrapUp)
        }
        (CtiState::AcwWrapUp, CtiTrigger::SubmitAcw) => {
            if shift_expired {
                Ok(CtiState::ShiftEnded)
            } else {
                Ok(CtiState::Ready)
            }
        }
        (CtiState::Ready, CtiTrigger::TakeBreak(kind)) => Ok(CtiState::Break(kind)),
        (CtiState::Break(_), CtiTrigger::EndBreak) => {
            if shift_expired {
                Ok(CtiState::ShiftEnded)
            } else {
                Ok(CtiState::Ready)
            }
        }
        (
            CtiState::Ready | CtiState::Break(_) | CtiState::Ringing,
            CtiTrigger::ShiftClockExpired,
        ) => Ok(CtiState::ShiftEnded),
        (
            CtiState::Talking | CtiState::Hold | CtiState::AcwWrapUp,
            CtiTrigger::ShiftClockExpired,
        ) => Ok(current),
        _ => Err(ActionError::InvalidCtiTransition(current)),
    }
}

/// Ensures the agent meets or exceeds the required career rank for an action.
pub fn require_rank(actual: Rank, required: Rank) -> Result<(), ActionError> {
    if actual >= required {
        Ok(())
    } else {
        Err(ActionError::InsufficientRank(required))
    }
}

/// Enforces caller identity verification before sensitive actions, either blocking or flagging QA.
pub fn require_verified_for_sensitive(
    call: &mut ActiveCall,
    block_action: bool,
) -> Result<(), ActionError> {
    if call.identity_verified {
        return Ok(());
    }
    if block_action {
        Err(ActionError::CallerUnverified)
    } else {
        call.auth_violation_recorded = true;
        Ok(())
    }
}

/// Validates work notes, access-line applicability, and required evidence before ACW submission.
pub fn validate_acw_submission(call: &ActiveCall, acw: &AcwSubmission) -> Result<(), ActionError> {
    if acw.note.trim().is_empty() {
        return Err(ActionError::InvalidAcwSubmission(
            "Work note cannot be empty".into(),
        ));
    }

    match acw.disposition {
        Disposition::EscalateMokhaberatMdf => {
            if !matches!(call.nms, AccessNmsState::Copper { .. }) {
                return Err(ActionError::ActionNotApplicable(
                    "Mokhaberat MDF escalation only applies to copper DSL lines".into(),
                ));
            }
            let missing: Vec<&str> = [
                (
                    EvidenceTag::DirectMainJackAttempted,
                    "Direct Main-Jack Test",
                ),
                (EvidenceTag::PortResetAttempted, "DSLAM Port Reset"),
                (EvidenceTag::LineMetricsInspected, "SNR/Attenuation Metrics"),
            ]
            .into_iter()
            .filter_map(|(tag, label)| (!call.evidence.contains(&tag)).then_some(label))
            .collect();
            if !missing.is_empty() {
                return Err(ActionError::MissingEscalationEvidence(missing.join(", ")));
            }
        }
        Disposition::DispatchFieldTech => {
            let has_evidence = call.evidence.contains(&EvidenceTag::OpticalMetricsChecked)
                || call.evidence.contains(&EvidenceTag::LineMetricsInspected);
            if !has_evidence {
                return Err(ActionError::MissingEscalationEvidence(
                    "Optical/Physical telemetry must be inspected before Field Dispatch".into(),
                ));
            }
        }
        Disposition::LinkMasterZabbixIncident
            if acw.linked_zabbix_id.is_none() && call.linked_zabbix_id.is_none() =>
        {
            return Err(ActionError::MissingEscalationEvidence(
                "Select an active Zabbix problem before linking incident".into(),
            ));
        }
        _ => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::*;
    use std::collections::BTreeSet;

    fn sample_call() -> ActiveCall {
        ActiveCall {
            call_id: "CALL-1".into(),
            dnis: "1524-Tech".into(),
            caller_id: "09120001122".into(),
            caller_id_matched: false,
            identity_verified: false,
            mood: CallerMood::Impatient,
            patience: 75,
            talk_secs: 45,
            hold_secs: 0,
            acw_secs: 10,
            transcript: vec![],
            available_options: vec![],
            used_options: BTreeSet::new(),
            subscriber: Subscriber {
                subscriber_id: 1001,
                owner_name: "Reza Karimi".into(),
                national_id_last4: "4821".into(),
                shahkar_verified: true,
                registered_mobile: "09129998877".into(),
                service_line: "02188442211".into(),
                city_region: "Tehran-Sohrevardi".into(),
                service_tech: ServiceTech::Adsl2Plus,
                plan_name: "ADSL2+ 16Mbps 150GB".into(),
                status: AccountStatus::Active,
                intl_gb_left: 42.5,
                dom_gb_left: 90.0,
                days_left: 14,
                topology: AccessTopology::Copper {
                    center: "Shahid Beheshti".into(),
                    mdf: "MDF-02".into(),
                    cabinet: "K-14".into(),
                    pair: "118".into(),
                    dslam_port: "0/1/4".into(),
                },
                prior_tickets: vec![],
                has_active_195_warning: false,
            },
            ibsng: IbsngState {
                user_id: 1001,
                username: "02188442211".into(),
                group: "ADSL_16M".into(),
                remaining_gb: 42.5,
                locked: false,
                mac_bound: None,
                static_ip: None,
                multi_login_cap: 1,
                active_session: None,
                logs: vec![],
            },
            nms: AccessNmsState::Copper {
                oper_up: true,
                standard: "G992.5-Annex A".into(),
                channel_mode: DslProfile::Interleaved,
                g_inp: true,
                sra: true,
                ds_rate_kbps: 12288,
                ds_max_kbps: 16400,
                us_rate_kbps: 1024,
                ds_snr_db: 6.2,
                us_snr_db: 8.5,
                ds_att_db: 32.0,
                us_att_db: 18.0,
                fec: 1400,
                crc: 95,
                es: 18,
                ses: 4,
                uas: 0,
            },
            tr069: Tr069State {
                last_inform_mins_ago: 3,
                uptime_secs: 600,
                firmware: "1.0.4".into(),
                external_ip: "100.64.5.12".into(),
                connected_hosts: 4,
                last_ping_loss_pct: None,
                last_ping_avg_ms: None,
            },
            cpe: CpeLocalState {
                model: CpeModel::TpLinkW8961N,
                wan_mode: "PPPoE".into(),
                vpi_vci: Some((0, 35)),
                mtu: 1492,
                sip_alg_enabled: true,
                wifi_24ghz_only: true,
                vpn_active: false,
                dns_servers: ("Auto".into(), "Auto".into()),
                splitter_bypassed: false,
                main_jack_tested: false,
                fiber_cord_reseated: false,
                modem_repositioned: false,
            },
            truth: GroundTruthFault::MokhaberatMdfJumperFault,
            evidence: BTreeSet::new(),
            remote_fix_applied: false,
            linked_zabbix_id: None,
            auth_violation_recorded: false,
        }
    }

    #[test]
    fn cti_defers_shift_end_until_active_call_completes_acw() {
        let s = transition_cti(CtiState::Talking, CtiTrigger::ShiftClockExpired, true).unwrap();
        assert_eq!(s, CtiState::Talking);
        let s = transition_cti(s, CtiTrigger::Hangup, true).unwrap();
        assert_eq!(s, CtiState::AcwWrapUp);
        let s = transition_cti(s, CtiTrigger::SubmitAcw, true).unwrap();
        assert_eq!(s, CtiState::ShiftEnded);
    }

    #[test]
    fn mokhaberat_escalation_rejects_missing_main_jack_and_port_reset() {
        let mut call = sample_call();
        let acw = AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: RootCauseCode::MokhaberatLineOrMdf,
            disposition: Disposition::EscalateMokhaberatMdf,
            linked_zabbix_id: None,
            note: "Line drops".into(),
        };
        let err = validate_acw_submission(&call, &acw).unwrap_err();
        assert!(matches!(err, ActionError::MissingEscalationEvidence(_)));

        call.evidence.insert(EvidenceTag::DirectMainJackAttempted);
        call.evidence.insert(EvidenceTag::PortResetAttempted);
        call.evidence.insert(EvidenceTag::LineMetricsInspected);
        assert!(validate_acw_submission(&call, &acw).is_ok());
    }

    #[test]
    fn cti_full_lifecycle_break_and_invalid_transitions() {
        let s = transition_cti(CtiState::Ready, CtiTrigger::InboundRing, false).unwrap();
        assert_eq!(s, CtiState::Ringing);
        let s = transition_cti(s, CtiTrigger::Answer, false).unwrap();
        assert_eq!(s, CtiState::Talking);
        let s = transition_cti(s, CtiTrigger::ToggleHold, false).unwrap();
        assert_eq!(s, CtiState::Hold);
        let s = transition_cti(s, CtiTrigger::ToggleHold, false).unwrap();
        assert_eq!(s, CtiState::Talking);
        let s = transition_cti(s, CtiTrigger::Transfer, false).unwrap();
        assert_eq!(s, CtiState::AcwWrapUp);
        let s = transition_cti(s, CtiTrigger::SubmitAcw, false).unwrap();
        assert_eq!(s, CtiState::Ready);

        let s = transition_cti(s, CtiTrigger::TakeBreak(BreakKind::Tea), false).unwrap();
        assert_eq!(s, CtiState::Break(BreakKind::Tea));
        assert_eq!(
            transition_cti(s, CtiTrigger::EndBreak, false).unwrap(),
            CtiState::Ready
        );
        assert_eq!(
            transition_cti(s, CtiTrigger::EndBreak, true).unwrap(),
            CtiState::ShiftEnded
        );

        assert_eq!(
            transition_cti(CtiState::Ready, CtiTrigger::ShiftClockExpired, true).unwrap(),
            CtiState::ShiftEnded
        );
        assert_eq!(
            transition_cti(
                CtiState::Break(BreakKind::Restroom),
                CtiTrigger::ShiftClockExpired,
                true
            )
            .unwrap(),
            CtiState::ShiftEnded
        );
        assert_eq!(
            transition_cti(CtiState::Ringing, CtiTrigger::ShiftClockExpired, true).unwrap(),
            CtiState::ShiftEnded
        );

        let err = transition_cti(CtiState::Ready, CtiTrigger::Hangup, false).unwrap_err();
        assert_eq!(err, ActionError::InvalidCtiTransition(CtiState::Ready));
        let err = transition_cti(CtiState::ShiftEnded, CtiTrigger::InboundRing, true).unwrap_err();
        assert_eq!(err, ActionError::InvalidCtiTransition(CtiState::ShiftEnded));
    }

    #[test]
    fn rank_and_caller_verification_gates() {
        assert!(require_rank(Rank::Tier2, Rank::Tier1).is_ok());
        assert!(require_rank(Rank::Tier1, Rank::Tier1).is_ok());
        assert_eq!(
            require_rank(Rank::Trainee, Rank::Tier1).unwrap_err(),
            ActionError::InsufficientRank(Rank::Tier1)
        );

        let mut call = sample_call();
        assert_eq!(
            require_verified_for_sensitive(&mut call, true).unwrap_err(),
            ActionError::CallerUnverified
        );
        assert!(!call.auth_violation_recorded);

        assert!(require_verified_for_sensitive(&mut call, false).is_ok());
        assert!(call.auth_violation_recorded);

        let mut verified_call = sample_call();
        verified_call.identity_verified = true;
        assert!(require_verified_for_sensitive(&mut verified_call, true).is_ok());
        assert!(!verified_call.auth_violation_recorded);
    }

    #[test]
    fn acw_validation_enforces_notes_copper_dispatch_and_zabbix() {
        let mut call = sample_call();
        let blank_note = AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: RootCauseCode::MokhaberatLineOrMdf,
            disposition: Disposition::SolvedRemotely,
            linked_zabbix_id: None,
            note: "   ".into(),
        };
        assert!(matches!(
            validate_acw_submission(&call, &blank_note).unwrap_err(),
            ActionError::InvalidAcwSubmission(_)
        ));

        let field_dispatch = AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: RootCauseCode::ExternalFiberCut,
            disposition: Disposition::DispatchFieldTech,
            linked_zabbix_id: None,
            note: "LOS red on ONT".into(),
        };
        assert!(matches!(
            validate_acw_submission(&call, &field_dispatch).unwrap_err(),
            ActionError::MissingEscalationEvidence(_)
        ));
        call.evidence.insert(EvidenceTag::OpticalMetricsChecked);
        assert!(validate_acw_submission(&call, &field_dispatch).is_ok());

        let mdf_on_fiber = AcwSubmission {
            category: TicketCategory::PhysicalLine,
            root_cause: RootCauseCode::MokhaberatLineOrMdf,
            disposition: Disposition::EscalateMokhaberatMdf,
            linked_zabbix_id: None,
            note: "Not copper".into(),
        };
        call.nms = AccessNmsState::Fiber {
            control_active: true,
            run_online: false,
            match_state: true,
            distance_m: 1200,
            last_down_cause: OntDownCause::Los,
            ont_rx_dbm: -38.0,
            tx_dbm: 2.1,
            olt_rx_dbm: -35.0,
            temp_c: 44,
            voltage_v: 3.3,
            bias_ma: 18,
        };
        assert!(matches!(
            validate_acw_submission(&call, &mdf_on_fiber).unwrap_err(),
            ActionError::ActionNotApplicable(_)
        ));

        let mut zabbix_link = AcwSubmission {
            category: TicketCategory::OutageNoc,
            root_cause: RootCauseCode::RegionalZabbixOutage,
            disposition: Disposition::LinkMasterZabbixIncident,
            linked_zabbix_id: None,
            note: "Area outage".into(),
        };
        assert!(matches!(
            validate_acw_submission(&call, &zabbix_link).unwrap_err(),
            ActionError::MissingEscalationEvidence(_)
        ));
        zabbix_link.linked_zabbix_id = Some("ZBX-401".into());
        assert!(validate_acw_submission(&call, &zabbix_link).is_ok());
    }
}
