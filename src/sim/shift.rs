use crate::sim::diagnostics::{
    apply_coaching_effect, ibsng_clear_ghost_lock, ibsng_clear_mac_bind, ibsng_kill_session,
    nms_port_reset, nms_switch_profile, run_cli_command, tr069_ping_diagnostic, tr069_reboot,
};
use crate::sim::models::{
    ActionError, ActiveCall, AgentProfile, BreakKind, Cra195Risk, CtiState, DelayedConsequence,
    DialogueEffect, DslProfile, EvidenceTag, ShiftKpis, SimEvent, Skill, ZabbixProblem,
};
use crate::sim::resolution::{evaluate_resolution, spend_skill_point};
use crate::sim::state_machine::{AcwSubmission, CtiTrigger, transition_cti};
use std::collections::VecDeque;

/// Player/UI actions dispatched to the deterministic shift simulation engine.
#[derive(Debug, Clone)]
pub enum SimAction {
    Tick { paused: bool },
    Answer,
    ToggleHold,
    Hangup,
    Transfer,
    TakeBreak(BreakKind),
    EndBreak,
    SelectDialogue(usize),
    InspectLineMetrics,
    InspectOpticalMetrics,
    IbsngKillSession,
    IbsngClearGhostLock,
    IbsngClearMacBind,
    NmsPortReset,
    NmsSwitchProfile(DslProfile),
    Tr069Ping,
    Tr069Reboot,
    AckZabbix(String),
    LinkZabbixIncident(String),
    RunCli(String),
    SubmitAcw(AcwSubmission),
    SpendSkillPoint(Skill),
}

/// Core stateful simulation coordinator for a single support shift.
#[derive(Debug, Clone)]
pub struct ShiftEngine {
    pub profile: AgentProfile,
    pub kpis: ShiftKpis,
    pub cti: CtiState,
    pub shift_elapsed_secs: u64,
    pub shift_duration_secs: u64,
    pub queue: VecDeque<ActiveCall>,
    pub active_call: Option<ActiveCall>,
    pub zabbix: Vec<ZabbixProblem>,
    pub pending_consequences: Vec<DelayedConsequence>,
    pub shift_notices: Vec<String>,
    pub last_cli_output: Vec<String>,
}

impl ShiftEngine {
    /// Initializes a shift engine, applying any due delayed consequences from prior shifts.
    pub fn new(
        mut profile: AgentProfile,
        queue: Vec<ActiveCall>,
        zabbix: Vec<ZabbixProblem>,
        mut pending_consequences: Vec<DelayedConsequence>,
    ) -> Self {
        let mut notices = Vec::new();
        let mut kpis = ShiftKpis::default();
        let mut remaining = Vec::new();

        for item in pending_consequences.drain(..) {
            if item.trigger_on_shift <= profile.shift_number {
                kpis.qa_score = (kpis.qa_score + item.qa_delta).clamp(0, 100);
                profile.mokhaberat_credibility =
                    (profile.mokhaberat_credibility + item.credibility_delta).clamp(0, 100);
                profile.nerves = (profile.nerves + item.nerves_delta).clamp(0, 100);
                notices.push(format!(
                    "[Ripple: {}] {}",
                    item.subscriber_name, item.summary
                ));
            } else {
                remaining.push(item);
            }
        }

        Self {
            profile,
            kpis,
            cti: CtiState::Ready,
            shift_elapsed_secs: 0,
            shift_duration_secs: 720,
            queue: VecDeque::from(queue),
            active_call: None,
            zabbix,
            pending_consequences: remaining,
            shift_notices: notices,
            last_cli_output: vec!["Sabanet Ops Diagnostic Shell ready. Type `help`.".into()],
        }
    }

    /// Advances career state into the next shift, partially recovering agent nerves.
    pub fn start_next_shift(&mut self, queue: Vec<ActiveCall>, zabbix: Vec<ZabbixProblem>) {
        self.profile.shift_number += 1;
        self.profile.nerves = (self.profile.nerves + 35).min(100);
        let next = Self::new(
            self.profile.clone(),
            queue,
            zabbix,
            self.pending_consequences.clone(),
        );
        *self = next;
    }

    fn shift_expired(&self) -> bool {
        self.shift_elapsed_secs >= self.shift_duration_secs
            || (self.queue.is_empty() && self.active_call.is_none())
            || self.profile.nerves <= 0
    }

    fn active_call_mut(&mut self) -> Result<&mut ActiveCall, ActionError> {
        let cti = self.cti;
        self.active_call
            .as_mut()
            .ok_or(ActionError::InvalidCtiTransition(cti))
    }

    fn active_call_in_talk_or_hold(&mut self) -> Result<&mut ActiveCall, ActionError> {
        if !matches!(self.cti, CtiState::Talking | CtiState::Hold) {
            return Err(ActionError::InvalidCtiTransition(self.cti));
        }
        self.active_call_mut()
    }

    fn active_call_in_call_or_acw(&mut self) -> Result<&mut ActiveCall, ActionError> {
        if !matches!(
            self.cti,
            CtiState::Talking | CtiState::Hold | CtiState::AcwWrapUp
        ) {
            return Err(ActionError::InvalidCtiTransition(self.cti));
        }
        self.active_call_mut()
    }

    fn finalize_shift_end(&mut self, events: &mut Vec<SimEvent>) {
        if self.profile.nerves <= 0 || self.profile.cra_195_risk == Cra195Risk::Audit {
            self.kpis.qa_score = (self.kpis.qa_score - 10).clamp(0, 100);
            let reason = match (
                self.profile.nerves <= 0,
                self.profile.cra_195_risk == Cra195Risk::Audit,
            ) {
                (true, true) => "0% nerves burnout and CRA 195 Audit",
                (true, false) => "early termination at 0% nerves",
                (false, true) => "CRA 195 Audit status",
                (false, false) => unreachable!(),
            };
            self.shift_notices
                .push(format!("Shift-end QA penalty (-10): {reason}."));
        }
        if self.kpis.calls_handled > 0 {
            if let Some(next_rank) = self.profile.eligible_promotion(&self.kpis) {
                self.profile.rank = next_rank;
                self.profile.skill_points += 2;
                events.push(SimEvent::Promoted(next_rank));
            } else {
                self.profile.skill_points += 1;
            }
        }
        events.push(SimEvent::ShiftFinished);
    }

    /// Applies one player or timer action and returns the resulting simulation events.
    pub fn apply(&mut self, action: SimAction) -> Result<Vec<SimEvent>, ActionError> {
        let mut events = Vec::new();
        match action {
            SimAction::Tick { paused } => {
                if paused || self.cti == CtiState::ShiftEnded {
                    return Ok(events);
                }
                self.shift_elapsed_secs += 1;
                if self.shift_elapsed_secs.is_multiple_of(60) {
                    for z in &mut self.zabbix {
                        z.duration_mins += 1;
                    }
                }
                if let Some(call) = &mut self.active_call {
                    match self.cti {
                        CtiState::Talking => {
                            call.talk_secs += 1;
                            if call.talk_secs.is_multiple_of(8) && call.patience > 0 {
                                let drain = if self.profile.stats.empathy >= 4 {
                                    1
                                } else {
                                    2
                                };
                                call.patience = (call.patience - drain).max(0);
                            }
                        }
                        CtiState::Hold => {
                            call.hold_secs += 1;
                        }
                        CtiState::AcwWrapUp => {
                            call.acw_secs += 1;
                        }
                        _ => {}
                    }
                } else if self.cti == CtiState::Ready {
                    if self.shift_expired() {
                        self.cti = transition_cti(self.cti, CtiTrigger::ShiftClockExpired, true)?;
                        self.finalize_shift_end(&mut events);
                    } else if let Some(next_call) = self.queue.pop_front() {
                        let cid = next_call.call_id.clone();
                        self.active_call = Some(next_call);
                        self.cti = transition_cti(self.cti, CtiTrigger::InboundRing, false)?;
                        events.push(SimEvent::CallRinging(cid));
                    }
                }
                if self.shift_elapsed_secs >= self.shift_duration_secs
                    && matches!(self.cti, CtiState::Ready | CtiState::Break(_))
                {
                    self.cti = transition_cti(self.cti, CtiTrigger::ShiftClockExpired, true)?;
                    self.finalize_shift_end(&mut events);
                }
            }
            SimAction::Answer => {
                self.cti = transition_cti(self.cti, CtiTrigger::Answer, self.shift_expired())?;
                if let Some(c) = &self.active_call {
                    events.push(SimEvent::CallAnswered(c.call_id.clone()));
                }
            }
            SimAction::ToggleHold => {
                self.cti = transition_cti(self.cti, CtiTrigger::ToggleHold, self.shift_expired())?;
            }
            SimAction::Hangup => {
                self.cti = transition_cti(self.cti, CtiTrigger::Hangup, self.shift_expired())?;
            }
            SimAction::Transfer => {
                self.cti = transition_cti(self.cti, CtiTrigger::Transfer, self.shift_expired())?;
            }
            SimAction::TakeBreak(kind) => {
                self.cti =
                    transition_cti(self.cti, CtiTrigger::TakeBreak(kind), self.shift_expired())?;
                if kind == BreakKind::Tea {
                    self.profile.nerves = (self.profile.nerves + 25).min(100);
                    self.shift_elapsed_secs += 300;
                    for z in &mut self.zabbix {
                        z.duration_mins += 5;
                    }
                }
            }
            SimAction::EndBreak => {
                self.cti = transition_cti(self.cti, CtiTrigger::EndBreak, self.shift_expired())?;
                if self.cti == CtiState::ShiftEnded {
                    self.finalize_shift_end(&mut events);
                }
            }
            SimAction::SelectDialogue(idx) => {
                if self.cti != CtiState::Talking {
                    return Err(ActionError::InvalidCtiTransition(self.cti));
                }
                let call = self.active_call_mut()?;
                let opt = call.available_options.get(idx).cloned().ok_or_else(|| {
                    ActionError::ActionNotApplicable("Invalid dialogue index".into())
                })?;
                if call.used_options.contains(&opt.id) {
                    return Err(ActionError::ActionNotApplicable(
                        "Dialogue option already used on this call".into(),
                    ));
                }
                if let Some((skill, min_lvl)) = opt.required_skill {
                    let actual = match skill {
                        Skill::Tech => self.profile.stats.tech,
                        Skill::Empathy => self.profile.stats.empathy,
                        Skill::Bureaucracy => self.profile.stats.bureaucracy,
                    };
                    if actual < min_lvl {
                        return Err(ActionError::ActionNotApplicable(format!(
                            "Requires {skill:?} level {min_lvl}"
                        )));
                    }
                }
                let stats = self.profile.stats.clone();
                let call = self.active_call_mut()?;
                call.used_options.insert(opt.id.clone());
                call.transcript.push(format!("Agent: {}", opt.label));
                let effect_msg = apply_coaching_effect(call, opt.action_effect, &stats);
                call.transcript
                    .push(format!("Caller: {}", opt.customer_reply));
                call.transcript.push(format!("[System] {effect_msg}"));
                call.patience = (call.patience + opt.patience_delta).clamp(0, 100);
                if opt.action_effect == DialogueEffect::VerifyIdentity {
                    events.push(SimEvent::IdentityVerified);
                } else {
                    events.push(SimEvent::DialogueLine(effect_msg));
                }
            }
            SimAction::InspectLineMetrics => {
                let call = self.active_call_in_call_or_acw()?;
                call.evidence.insert(EvidenceTag::LineMetricsInspected);
            }
            SimAction::InspectOpticalMetrics => {
                let call = self.active_call_in_call_or_acw()?;
                call.evidence.insert(EvidenceTag::OpticalMetricsChecked);
            }
            SimAction::IbsngKillSession => {
                let call = self.active_call_in_talk_or_hold()?;
                let msg = ibsng_kill_session(call)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::IbsngClearGhostLock => {
                let call = self.active_call_in_talk_or_hold()?;
                let msg = ibsng_clear_ghost_lock(call)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::IbsngClearMacBind => {
                let rank = self.profile.rank;
                let call = self.active_call_in_talk_or_hold()?;
                let msg = ibsng_clear_mac_bind(call, rank)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::NmsPortReset => {
                let rank = self.profile.rank;
                let call = self.active_call_in_talk_or_hold()?;
                let msg = nms_port_reset(call, rank)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::NmsSwitchProfile(profile) => {
                let rank = self.profile.rank;
                let call = self.active_call_in_talk_or_hold()?;
                let msg = nms_switch_profile(call, rank, profile)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::Tr069Ping => {
                if !matches!(self.cti, CtiState::Talking | CtiState::Hold) {
                    return Err(ActionError::InvalidCtiTransition(self.cti));
                }
                let rank = self.profile.rank;
                let cti = self.cti;
                let call = self
                    .active_call
                    .as_mut()
                    .ok_or(ActionError::InvalidCtiTransition(cti))?;
                let msg = tr069_ping_diagnostic(call, rank, &self.zabbix)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::Tr069Reboot => {
                let rank = self.profile.rank;
                let call = self.active_call_in_talk_or_hold()?;
                let msg = tr069_reboot(call, rank)?;
                events.push(SimEvent::TelemetryUpdated(msg));
            }
            SimAction::AckZabbix(id) => {
                if let Some(p) = self.zabbix.iter_mut().find(|p| p.id == id) {
                    p.acked = true;
                    if let Some(c) = &mut self.active_call {
                        c.evidence.insert(EvidenceTag::ZabbixOutageChecked);
                    }
                    events.push(SimEvent::ZabbixAlert(format!("Acknowledged {id}")));
                }
            }
            SimAction::LinkZabbixIncident(id) => {
                if !matches!(
                    self.cti,
                    CtiState::Talking | CtiState::Hold | CtiState::AcwWrapUp
                ) {
                    return Err(ActionError::InvalidCtiTransition(self.cti));
                }
                if !self.zabbix.iter().any(|z| z.id == id) {
                    return Err(ActionError::ActionNotApplicable(format!(
                        "Unknown Zabbix problem ID: {id}"
                    )));
                }
                let call = self.active_call_in_call_or_acw()?;
                call.linked_zabbix_id = Some(id.clone());
                call.evidence.insert(EvidenceTag::ZabbixOutageChecked);
                events.push(SimEvent::ZabbixAlert(format!("Linked ticket to {id}")));
            }
            SimAction::RunCli(raw) => {
                let trimmed = raw.trim();
                if trimmed == "clear" {
                    self.last_cli_output.clear();
                    return Ok(events);
                }
                let out = run_cli_command(
                    self.profile.rank,
                    self.profile.stats.tech,
                    self.active_call.as_ref(),
                    &self.zabbix,
                    trimmed,
                )?;
                if let Some(c) = &mut self.active_call {
                    if trimmed.starts_with("mtr") {
                        c.evidence.insert(EvidenceTag::MtrRun);
                    } else if trimmed.starts_with("sip") || trimmed.starts_with("asterisk") {
                        c.evidence.insert(EvidenceTag::SipChecked);
                    }
                }
                self.last_cli_output
                    .push(format!("ops@sabanet:~$ {trimmed}"));
                self.last_cli_output.extend(out.clone());
                events.push(SimEvent::CliOutput(out.join("\n")));
            }
            SimAction::SubmitAcw(acw) => {
                if self.cti != CtiState::AcwWrapUp {
                    return Err(ActionError::InvalidCtiTransition(self.cti));
                }
                let call = self
                    .active_call
                    .as_ref()
                    .ok_or(ActionError::InvalidCtiTransition(self.cti))?;
                let outcome = evaluate_resolution(call, &acw, &mut self.profile, &mut self.kpis)?;
                self.pending_consequences.extend(outcome.delayed);
                self.active_call = None;
                let expired = self.shift_expired();
                self.cti = transition_cti(self.cti, CtiTrigger::SubmitAcw, expired)?;
                events.push(SimEvent::CallResolved {
                    summary: outcome.summary,
                    xp_gained: outcome.xp_gained,
                    qa_delta: outcome.qa_delta,
                    csat: outcome.csat,
                });
                if self.cti == CtiState::ShiftEnded {
                    self.finalize_shift_end(&mut events);
                }
            }
            SimAction::SpendSkillPoint(skill) => {
                spend_skill_point(&mut self.profile, skill)?;
            }
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::*;
    use std::collections::BTreeSet;

    fn make_simple_call(id: &str) -> ActiveCall {
        ActiveCall {
            call_id: id.into(),
            dnis: "1524-Tech".into(),
            caller_id: "09121234567".into(),
            caller_id_matched: true,
            identity_verified: false,
            mood: CallerMood::Angry,
            patience: 70,
            talk_secs: 0,
            hold_secs: 0,
            acw_secs: 0,
            transcript: vec!["Caller: Internet died!".into()],
            available_options: vec![
                DialogueOption {
                    id: "verify".into(),
                    label: "[Verify] Confirm owner & national ID".into(),
                    required_skill: None,
                    action_effect: DialogueEffect::VerifyIdentity,
                    customer_reply: "Yes, I'm Reza Karimi, ending in 4821.".into(),
                    patience_delta: 0,
                },
                DialogueOption {
                    id: "calm".into(),
                    label: "[Empathy>=3] Reassure caller".into(),
                    required_skill: Some((Skill::Empathy, 3)),
                    action_effect: DialogueEffect::DeescalateMood,
                    customer_reply: "Alright, thanks for taking care of it.".into(),
                    patience_delta: 5,
                },
            ],
            used_options: BTreeSet::new(),
            subscriber: Subscriber {
                subscriber_id: 10,
                owner_name: "Reza Karimi".into(),
                national_id_last4: "4821".into(),
                shahkar_verified: true,
                registered_mobile: "09121234567".into(),
                service_line: "02188001122".into(),
                city_region: "Tehran".into(),
                service_tech: ServiceTech::Adsl2Plus,
                plan_name: "ADSL 16M".into(),
                status: AccountStatus::Active,
                intl_gb_left: 10.0,
                dom_gb_left: 50.0,
                days_left: 5,
                topology: AccessTopology::Copper {
                    center: "C1".into(),
                    mdf: "M1".into(),
                    cabinet: "K1".into(),
                    pair: "1".into(),
                    dslam_port: "0/1/0".into(),
                },
                prior_tickets: vec![],
                has_active_195_warning: false,
            },
            ibsng: IbsngState {
                user_id: 10,
                username: "02188001122".into(),
                group: "ADSL".into(),
                remaining_gb: 10.0,
                locked: false,
                mac_bound: None,
                static_ip: None,
                multi_login_cap: 1,
                active_session: Some(IbsngSession {
                    session_id: "S1".into(),
                    username: "02188001122".into(),
                    remote_ip: "100.64.1.2".into(),
                    nas_ip: "172.16.4.1".into(),
                    login_time: "08:00:00".into(),
                    duration_secs: 300,
                    is_ghost_lock: true,
                    in_mb: 10,
                    out_mb: 20,
                }),
                logs: vec![],
            },
            nms: AccessNmsState::Copper {
                oper_up: true,
                standard: "G992.5".into(),
                channel_mode: DslProfile::Interleaved,
                g_inp: true,
                sra: true,
                ds_rate_kbps: 16380,
                ds_max_kbps: 20000,
                us_rate_kbps: 1024,
                ds_snr_db: 14.0,
                us_snr_db: 12.0,
                ds_att_db: 22.0,
                us_att_db: 12.0,
                fec: 10,
                crc: 0,
                es: 0,
                ses: 0,
                uas: 0,
            },
            tr069: Tr069State {
                last_inform_mins_ago: 1,
                uptime_secs: 100,
                firmware: "1.0".into(),
                external_ip: "0.0.0.0".into(),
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
            truth: GroundTruthFault::GhostSessionLock,
            evidence: BTreeSet::new(),
            remote_fix_applied: false,
            linked_zabbix_id: None,
            auth_violation_recorded: false,
        }
    }

    #[test]
    fn engine_runs_full_call_cycle_from_ring_to_resolution() {
        let mut engine = ShiftEngine::new(
            AgentProfile::new(),
            vec![make_simple_call("CALL-1")],
            vec![],
            vec![],
        );
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        assert_eq!(engine.cti, CtiState::Ringing);
        engine.apply(SimAction::Answer).unwrap();
        engine.apply(SimAction::SelectDialogue(0)).unwrap();
        engine.apply(SimAction::IbsngClearGhostLock).unwrap();
        engine.apply(SimAction::Hangup).unwrap();
        let evs = engine
            .apply(SimAction::SubmitAcw(AcwSubmission {
                category: TicketCategory::AuthPppoe,
                root_cause: RootCauseCode::AuthCredentialsOrLock,
                disposition: Disposition::ResolvedIbsng,
                linked_zabbix_id: None,
                note: "Cleared stale ghost session in IBSng".into(),
            }))
            .unwrap();
        assert!(
            evs.iter()
                .any(|e| matches!(e, SimEvent::CallResolved { .. }))
        );
        assert_eq!(engine.kpis.fcr_count, 1);
        assert_eq!(engine.cti, CtiState::ShiftEnded);
        assert_eq!(engine.profile.skill_points, 1);
    }

    #[test]
    fn dialogue_skill_checks_and_talk_patience_drain() {
        let mut profile = AgentProfile::new();
        profile.stats.empathy = 2;
        let mut engine =
            ShiftEngine::new(profile, vec![make_simple_call("CALL-1")], vec![], vec![]);
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();

        let err = engine.apply(SimAction::SelectDialogue(1)).unwrap_err();
        assert!(matches!(err, ActionError::ActionNotApplicable(_)));

        for _ in 0..8 {
            engine.apply(SimAction::Tick { paused: false }).unwrap();
        }
        assert_eq!(engine.active_call.as_ref().unwrap().talk_secs, 8);
        assert_eq!(engine.active_call.as_ref().unwrap().patience, 68);

        engine.profile.stats.empathy = 4;
        let evs = engine.apply(SimAction::SelectDialogue(1)).unwrap();
        assert!(evs.iter().any(|e| matches!(e, SimEvent::DialogueLine(_))));
        let call = engine.active_call.as_ref().unwrap();
        assert!(call.used_options.contains("calm"));
        assert_eq!(call.mood, CallerMood::Calm);
        assert_eq!(call.patience, 93);

        for _ in 0..8 {
            engine.apply(SimAction::Tick { paused: false }).unwrap();
        }
        assert_eq!(engine.active_call.as_ref().unwrap().patience, 92);
    }

    #[test]
    fn run_cli_trims_whitespace_for_evidence_tags_and_clear() {
        let mut profile = AgentProfile::new();
        profile.rank = Rank::Tier2;
        let mut engine =
            ShiftEngine::new(profile, vec![make_simple_call("CALL-1")], vec![], vec![]);
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();

        let evs = engine
            .apply(SimAction::RunCli("  mtr --report 8.8.8.8  ".into()))
            .unwrap();
        assert!(evs.iter().any(|e| matches!(e, SimEvent::CliOutput(_))));
        assert!(
            engine
                .active_call
                .as_ref()
                .unwrap()
                .evidence
                .contains(&EvidenceTag::MtrRun)
        );

        engine
            .apply(SimAction::RunCli("   sip-check   ".into()))
            .unwrap();
        assert!(
            engine
                .active_call
                .as_ref()
                .unwrap()
                .evidence
                .contains(&EvidenceTag::SipChecked)
        );

        engine.apply(SimAction::RunCli("  clear  ".into())).unwrap();
        assert!(engine.last_cli_output.is_empty());
    }

    #[test]
    fn tick_and_shift_ended_guard_never_resends_shift_clock_expired() {
        let mut engine = ShiftEngine::new(AgentProfile::new(), vec![], vec![], vec![]);
        let evs = engine.apply(SimAction::Tick { paused: false }).unwrap();
        assert_eq!(engine.cti, CtiState::ShiftEnded);
        assert_eq!(evs, vec![SimEvent::ShiftFinished]);
        assert_eq!(engine.profile.skill_points, 0);

        let evs2 = engine.apply(SimAction::Tick { paused: false }).unwrap();
        assert!(evs2.is_empty());
        assert_eq!(engine.cti, CtiState::ShiftEnded);

        let err = engine.apply(SimAction::Hangup).unwrap_err();
        assert_eq!(err, ActionError::InvalidCtiTransition(CtiState::ShiftEnded));
    }

    #[test]
    fn zabbix_ack_link_tea_break_and_clock_expiration() {
        let problem = ZabbixProblem {
            id: "ZBX-404".into(),
            severity: ZabbixSeverity::High,
            host: "bras-teh01".into(),
            problem: "BGP Flap".into(),
            duration_mins: 5,
            acked: false,
            matches_region: Some("Tehran".into()),
        };
        let mut profile = AgentProfile::new();
        profile.nerves = 50;
        let mut engine = ShiftEngine::new(
            profile,
            vec![make_simple_call("CALL-1"), make_simple_call("CALL-2")],
            vec![problem],
            vec![],
        );

        engine.shift_elapsed_secs = 450;
        engine.apply(SimAction::TakeBreak(BreakKind::Tea)).unwrap();
        assert_eq!(engine.cti, CtiState::Break(BreakKind::Tea));
        assert_eq!(engine.profile.nerves, 75);
        assert_eq!(engine.shift_elapsed_secs, 750);
        assert_eq!(engine.zabbix[0].duration_mins, 10);

        let evs = engine.apply(SimAction::EndBreak).unwrap();
        assert_eq!(engine.cti, CtiState::ShiftEnded);
        assert_eq!(evs, vec![SimEvent::ShiftFinished]);

        let mut engine2 = ShiftEngine::new(
            AgentProfile::new(),
            vec![make_simple_call("CALL-1")],
            vec![ZabbixProblem {
                id: "ZBX-100".into(),
                severity: ZabbixSeverity::Disaster,
                host: "olt-teh01".into(),
                problem: "PON LOS".into(),
                duration_mins: 1,
                acked: false,
                matches_region: Some("Tehran".into()),
            }],
            vec![],
        );
        engine2.apply(SimAction::Tick { paused: false }).unwrap();
        engine2.apply(SimAction::Answer).unwrap();
        let ack_evs = engine2
            .apply(SimAction::AckZabbix("ZBX-100".into()))
            .unwrap();
        assert!(
            ack_evs
                .iter()
                .any(|e| matches!(e, SimEvent::ZabbixAlert(_)))
        );
        assert!(engine2.zabbix[0].acked);

        engine2
            .apply(SimAction::LinkZabbixIncident("ZBX-100".into()))
            .unwrap();
        let call = engine2.active_call.as_ref().unwrap();
        assert_eq!(call.linked_zabbix_id.as_deref(), Some("ZBX-100"));
        assert!(call.evidence.contains(&EvidenceTag::ZabbixOutageChecked));
    }

    #[test]
    fn delayed_consequences_apply_on_target_shift_and_promotion_grants_rank() {
        let mut profile = AgentProfile::new();
        profile.xp = 140;
        let delayed = vec![
            DelayedConsequence {
                trigger_on_shift: 1,
                kind: DelayedConsequenceKind::QaIdentityAuditFlag,
                subscriber_name: "Ali".into(),
                summary: "Audit flag".into(),
                qa_delta: -10,
                credibility_delta: -5,
                nerves_delta: -10,
            },
            DelayedConsequence {
                trigger_on_shift: 2,
                kind: DelayedConsequenceKind::FastPathCallback,
                subscriber_name: "Sara".into(),
                summary: "FastPath callback".into(),
                qa_delta: -15,
                credibility_delta: 0,
                nerves_delta: -10,
            },
        ];
        let mut engine =
            ShiftEngine::new(profile, vec![make_simple_call("CALL-1")], vec![], delayed);
        assert_eq!(engine.kpis.qa_score, 90);
        assert_eq!(engine.profile.mokhaberat_credibility, 70);
        assert_eq!(engine.profile.nerves, 90);
        assert_eq!(engine.shift_notices.len(), 1);
        assert_eq!(engine.pending_consequences.len(), 1);

        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();
        engine.apply(SimAction::SelectDialogue(0)).unwrap();
        engine.apply(SimAction::IbsngClearGhostLock).unwrap();
        engine.apply(SimAction::Hangup).unwrap();
        let evs = engine
            .apply(SimAction::SubmitAcw(AcwSubmission {
                category: TicketCategory::AuthPppoe,
                root_cause: RootCauseCode::AuthCredentialsOrLock,
                disposition: Disposition::ResolvedIbsng,
                linked_zabbix_id: None,
                note: "Cleared lock".into(),
            }))
            .unwrap();
        assert!(
            evs.iter()
                .any(|e| matches!(e, SimEvent::Promoted(Rank::Tier1)))
        );
        assert_eq!(engine.profile.rank, Rank::Tier1);
        assert_eq!(engine.profile.skill_points, 2);

        engine
            .apply(SimAction::SpendSkillPoint(Skill::Tech))
            .unwrap();
        assert_eq!(engine.profile.stats.tech, 3);
        assert_eq!(engine.profile.skill_points, 1);

        engine.start_next_shift(vec![], vec![]);
        assert_eq!(engine.profile.shift_number, 2);
        assert_eq!(engine.kpis.qa_score, 85);
        assert!(engine.pending_consequences.is_empty());
        assert_eq!(engine.shift_notices.len(), 1);
    }

    #[test]
    fn tick_tracks_hold_acw_paused_zabbix_duration_and_defers_clock_expiry() {
        let mut engine = ShiftEngine::new(
            AgentProfile::new(),
            vec![make_simple_call("CALL-1")],
            vec![ZabbixProblem {
                id: "ZBX-1".into(),
                severity: ZabbixSeverity::Warning,
                host: "core1".into(),
                problem: "Latency".into(),
                duration_mins: 0,
                acked: false,
                matches_region: None,
            }],
            vec![],
        );

        let paused_evs = engine.apply(SimAction::Tick { paused: true }).unwrap();
        assert!(paused_evs.is_empty());
        assert_eq!(engine.shift_elapsed_secs, 0);
        assert_eq!(engine.cti, CtiState::Ready);

        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();
        engine.apply(SimAction::InspectLineMetrics).unwrap();
        engine.apply(SimAction::InspectOpticalMetrics).unwrap();
        engine.apply(SimAction::ToggleHold).unwrap();
        assert_eq!(engine.cti, CtiState::Hold);

        engine.shift_elapsed_secs = 59;
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        assert_eq!(engine.zabbix[0].duration_mins, 1);
        assert_eq!(engine.active_call.as_ref().unwrap().hold_secs, 1);

        engine.shift_elapsed_secs = 719;
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        assert_eq!(engine.cti, CtiState::Hold);

        engine.apply(SimAction::Transfer).unwrap();
        assert_eq!(engine.cti, CtiState::AcwWrapUp);
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        assert_eq!(engine.active_call.as_ref().unwrap().acw_secs, 1);

        let call = engine.active_call.as_ref().unwrap();
        assert!(call.evidence.contains(&EvidenceTag::LineMetricsInspected));
        assert!(call.evidence.contains(&EvidenceTag::OpticalMetricsChecked));

        let evs = engine
            .apply(SimAction::SubmitAcw(AcwSubmission {
                category: TicketCategory::AuthPppoe,
                root_cause: RootCauseCode::AuthCredentialsOrLock,
                disposition: Disposition::ResolvedIbsng,
                linked_zabbix_id: None,
                note: "Escalated after hold".into(),
            }))
            .unwrap();
        assert_eq!(engine.cti, CtiState::ShiftEnded);
        assert!(evs.iter().any(|e| matches!(e, SimEvent::ShiftFinished)));
    }

    #[test]
    fn rejects_duplicate_dialogue_selection() {
        let mut profile = AgentProfile::new();
        profile.stats.empathy = 4;
        let mut engine =
            ShiftEngine::new(profile, vec![make_simple_call("CALL-1")], vec![], vec![]);
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();

        engine.apply(SimAction::SelectDialogue(1)).unwrap();
        let err = engine.apply(SimAction::SelectDialogue(1)).unwrap_err();
        assert_eq!(
            err,
            ActionError::ActionNotApplicable("Dialogue option already used on this call".into())
        );
    }

    #[test]
    fn rejects_portal_and_inspection_actions_while_ringing_and_allows_link_in_acw() {
        let mut profile = AgentProfile::new();
        profile.rank = Rank::Tier2;
        let zbx = ZabbixProblem {
            id: "ZBX-55".into(),
            severity: ZabbixSeverity::High,
            host: "bras-teh01".into(),
            problem: "PPP Auth Timeout".into(),
            duration_mins: 2,
            acked: false,
            matches_region: Some("Tehran".into()),
        };
        let mut engine =
            ShiftEngine::new(profile, vec![make_simple_call("CALL-1")], vec![zbx], vec![]);
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        assert_eq!(engine.cti, CtiState::Ringing);

        assert_eq!(
            engine.apply(SimAction::IbsngClearGhostLock).unwrap_err(),
            ActionError::InvalidCtiTransition(CtiState::Ringing)
        );
        assert_eq!(
            engine.apply(SimAction::NmsPortReset).unwrap_err(),
            ActionError::InvalidCtiTransition(CtiState::Ringing)
        );
        assert_eq!(
            engine.apply(SimAction::Tr069Ping).unwrap_err(),
            ActionError::InvalidCtiTransition(CtiState::Ringing)
        );
        assert_eq!(
            engine.apply(SimAction::InspectLineMetrics).unwrap_err(),
            ActionError::InvalidCtiTransition(CtiState::Ringing)
        );
        assert_eq!(
            engine
                .apply(SimAction::LinkZabbixIncident("ZBX-55".into()))
                .unwrap_err(),
            ActionError::InvalidCtiTransition(CtiState::Ringing)
        );

        engine.apply(SimAction::Answer).unwrap();
        engine.apply(SimAction::Hangup).unwrap();
        assert_eq!(engine.cti, CtiState::AcwWrapUp);

        assert_eq!(
            engine.apply(SimAction::IbsngClearGhostLock).unwrap_err(),
            ActionError::InvalidCtiTransition(CtiState::AcwWrapUp)
        );
        engine
            .apply(SimAction::LinkZabbixIncident("ZBX-55".into()))
            .unwrap();
        assert_eq!(
            engine
                .active_call
                .as_ref()
                .unwrap()
                .linked_zabbix_id
                .as_deref(),
            Some("ZBX-55")
        );
    }

    #[test]
    fn rejects_unknown_zabbix_problem_id_on_link() {
        let zbx = ZabbixProblem {
            id: "ZBX-100".into(),
            severity: ZabbixSeverity::High,
            host: "olt-teh01".into(),
            problem: "OLT Flap".into(),
            duration_mins: 3,
            acked: false,
            matches_region: Some("Tehran".into()),
        };
        let mut engine = ShiftEngine::new(
            AgentProfile::new(),
            vec![make_simple_call("CALL-1")],
            vec![zbx],
            vec![],
        );
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();

        let err = engine
            .apply(SimAction::LinkZabbixIncident("ZBX-999".into()))
            .unwrap_err();
        assert_eq!(
            err,
            ActionError::ActionNotApplicable("Unknown Zabbix problem ID: ZBX-999".into())
        );
        assert!(
            engine
                .active_call
                .as_ref()
                .unwrap()
                .linked_zabbix_id
                .is_none()
        );
    }

    #[test]
    fn nerves_zero_ends_shift_before_popping_next_call_and_penalizes_qa() {
        let mut profile = AgentProfile::new();
        profile.nerves = 0;
        let mut engine = ShiftEngine::new(
            profile,
            vec![make_simple_call("CALL-1"), make_simple_call("CALL-2")],
            vec![],
            vec![],
        );

        let evs = engine.apply(SimAction::Tick { paused: false }).unwrap();
        assert_eq!(engine.cti, CtiState::ShiftEnded);
        assert!(engine.active_call.is_none());
        assert_eq!(engine.queue.len(), 2);
        assert_eq!(engine.kpis.qa_score, 90);
        assert!(
            engine
                .shift_notices
                .iter()
                .any(|n| n.contains("Shift-end QA penalty (-10)"))
        );
        assert_eq!(evs, vec![SimEvent::ShiftFinished]);
    }

    #[test]
    fn cra_195_audit_penalizes_shift_end_qa_and_blocks_marginal_promotion() {
        let mut profile = AgentProfile::new();
        profile.xp = 200;
        profile.cra_195_risk = Cra195Risk::Audit;
        // Start with QA 78 so after +2 FCR (80) and -10 Audit penalty (70), wait: Trainee gate is 70;
        // set QA to 72 -> +2 FCR = 74 -> -10 Audit penalty = 64 (< 70 gate), preventing promotion.
        let mut call = make_simple_call("CALL-1");
        call.identity_verified = true;
        call.remote_fix_applied = true;
        let mut engine = ShiftEngine::new(profile, vec![call], vec![], vec![]);
        engine.kpis.qa_score = 72;
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();
        engine.apply(SimAction::Hangup).unwrap();
        let evs = engine
            .apply(SimAction::SubmitAcw(AcwSubmission {
                category: TicketCategory::AuthPppoe,
                root_cause: RootCauseCode::AuthCredentialsOrLock,
                disposition: Disposition::ResolvedIbsng,
                linked_zabbix_id: None,
                note: "Resolved ghost lock".into(),
            }))
            .unwrap();
        assert_eq!(engine.cti, CtiState::ShiftEnded);
        assert_eq!(engine.kpis.qa_score, 64);
        assert_eq!(engine.profile.rank, Rank::Trainee);
        assert!(!evs.iter().any(|e| matches!(e, SimEvent::Promoted(_))));
        assert!(
            engine
                .shift_notices
                .iter()
                .any(|n| n.contains("CRA 195 Audit"))
        );
    }

    #[test]
    fn submit_acw_extends_multiple_delayed_consequences() {
        let mut call = make_simple_call("CALL-PORT");
        call.truth = GroundTruthFault::PortReleaseSlaDelay;
        call.auth_violation_recorded = true;
        call.evidence.insert(EvidenceTag::LineMetricsInspected);
        let mut engine = ShiftEngine::new(AgentProfile::new(), vec![call], vec![], vec![]);
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();
        engine.apply(SimAction::Hangup).unwrap();
        engine
            .apply(SimAction::SubmitAcw(AcwSubmission {
                category: TicketCategory::PortRelease195,
                root_cause: RootCauseCode::ExternalFiberCut,
                disposition: Disposition::DispatchFieldTech,
                linked_zabbix_id: None,
                note: "Wrong dispatch without verify".into(),
            }))
            .unwrap();
        assert_eq!(engine.pending_consequences.len(), 3);
    }
}
