use crate::sim::models::{
    AccessNmsState, AccessTopology, AccountStatus, ActiveCall, CallerMood, CpeLocalState, CpeModel,
    DialogueEffect, DialogueOption, DslProfile, GroundTruthFault, IbsngLogEntry, IbsngSession,
    IbsngState, OntDownCause, Rank, ServiceTech, Skill, Subscriber, Tr069State,
};
use serde::Deserialize;
use std::collections::BTreeSet;

/// Deserialized TOML scenario pack grouped by minimum career rank.
#[derive(Debug, Clone, Deserialize)]
pub struct ScenarioPack {
    pub rank: Rank,
    pub cases: Vec<CaseTemplate>,
}

/// Authored call template loaded from an embedded Sabanet TOML pack.
#[derive(Debug, Clone, Deserialize)]
pub struct CaseTemplate {
    pub id: String,
    pub dnis: String,
    pub caller_id: String,
    pub caller_id_matched: bool,
    pub mood: CallerMood,
    pub opening_line: String,
    pub owner_name: String,
    pub national_id_last4: String,
    pub mobile: String,
    pub service_line: String,
    pub city_region: String,
    pub service_tech: ServiceTech,
    pub plan_name: String,
    pub status: String,
    pub intl_gb_left: f32,
    pub dom_gb_left: f32,
    pub days_left: u16,
    pub center: String,
    pub mdf: String,
    pub cabinet: String,
    pub pair: String,
    pub dslam_port: String,
    pub truth: String,
    pub zabbix_problem_id: Option<String>,
    pub cpe_model: CpeModel,
    pub ds_snr: f32,
    pub ds_att: f32,
    pub crc: u32,
    pub ghost_session: bool,
    pub external_ip: String,
    pub mtu: Option<u16>,
    pub sip_alg_enabled: Option<bool>,
    pub ont_rx_dbm: Option<f32>,
    pub ont_down_cause: Option<OntDownCause>,
}

fn parse_status(s: &str) -> Result<AccountStatus, String> {
    match s {
        "Active" => Ok(AccountStatus::Active),
        "FupThrottled" => Ok(AccountStatus::FupThrottled),
        "ExpiredWalledGarden" => Ok(AccountStatus::ExpiredWalledGarden),
        "PortReleasePending" => Ok(AccountStatus::PortReleasePending { hours_elapsed: 30 }),
        "RanjePending" => Ok(AccountStatus::RanjePending),
        other => Err(format!(
            "Unknown account status in scenario template: {other}"
        )),
    }
}

fn parse_truth(s: &str, zbx_id: Option<String>) -> Result<GroundTruthFault, String> {
    match s {
        "WrongPppoePassword" => Ok(GroundTruthFault::WrongPppoePassword),
        "GhostSessionLock" => Ok(GroundTruthFault::GhostSessionLock),
        "QuotaExhaustedWalledGarden" => Ok(GroundTruthFault::QuotaExhaustedWalledGarden),
        "HomeSplitterOrPosNoise" => Ok(GroundTruthFault::HomeSplitterOrPosNoise),
        "DeadLandline20117" => Ok(GroundTruthFault::DeadLandline20117),
        "Wifi24GhzOrVpnBottleneck" => Ok(GroundTruthFault::Wifi24GhzOrVpnBottleneck),
        "FiberPatchCordLooseOrBent" => Ok(GroundTruthFault::FiberPatchCordLooseOrBent),
        "FiberCustomerPowerOutageDyingGasp" => {
            Ok(GroundTruthFault::FiberCustomerPowerOutageDyingGasp)
        }
        "FiberDropCutOutside" => Ok(GroundTruthFault::FiberDropCutOutside),
        "TdLteBadPlacement" => Ok(GroundTruthFault::TdLteBadPlacement),
        "TdLteSectorCongestion" => Ok(GroundTruthFault::TdLteSectorCongestion),
        "Mtu1500Fragmentation" => Ok(GroundTruthFault::Mtu1500Fragmentation),
        "CgnatRemoteAccessMismatch" => Ok(GroundTruthFault::CgnatRemoteAccessMismatch),
        "PortReleaseSlaDelay" => Ok(GroundTruthFault::PortReleaseSlaDelay),
        "UnstableCopperNoisyForFastPath" => Ok(GroundTruthFault::UnstableCopperNoisyForFastPath),
        "VoipSipAlgOneWayAudio" => Ok(GroundTruthFault::VoipSipAlgOneWayAudio),
        "VoipAuth403OrTimeout408" => Ok(GroundTruthFault::VoipAuth403OrTimeout408),
        "MokhaberatMdfJumperFault" => Ok(GroundTruthFault::MokhaberatMdfJumperFault),
        "RegionalZabbixOutage" => Ok(GroundTruthFault::RegionalZabbixOutage {
            problem_id: zbx_id.unwrap_or_else(|| "ZBX-PARDIS-01".into()),
        }),
        "TicInternationalTransitLoss" => Ok(GroundTruthFault::TicInternationalTransitLoss),
        "PtPAlignmentOrNv2Mismatch" => Ok(GroundTruthFault::PtPAlignmentOrNv2Mismatch),
        "BgpPeerMisconfigOrDown" => Ok(GroundTruthFault::BgpPeerMisconfigOrDown),
        other => Err(format!(
            "Unknown ground truth fault in scenario template: {other}"
        )),
    }
}

/// Instantiates a playable `ActiveCall` from an authored `CaseTemplate` and unique subscriber ID.
pub fn build_call_from_template(tpl: &CaseTemplate, uid: u32) -> Result<ActiveCall, String> {
    let truth = parse_truth(&tpl.truth, tpl.zabbix_problem_id.clone())?;
    let status = parse_status(&tpl.status)?;
    let topology = match tpl.service_tech {
        ServiceTech::SabaFiber => AccessTopology::Fiber {
            olt_host: tpl.center.clone(),
            fsp: tpl.mdf.clone(),
            ont_id: tpl.cabinet.parse().unwrap_or(1),
            ont_sn: tpl.pair.clone(),
        },
        ServiceTech::DedicatedSla if tpl.ont_rx_dbm.is_some() || tpl.ont_down_cause.is_some() => {
            AccessTopology::Fiber {
                olt_host: tpl.center.clone(),
                fsp: tpl.mdf.clone(),
                ont_id: tpl.cabinet.parse().unwrap_or(1),
                ont_sn: tpl.pair.clone(),
            }
        }
        ServiceTech::TdLte => AccessTopology::TdLte {
            cell_id: tpl.center.clone(),
            sector: tpl.cabinet.clone(),
            band: "B40 (2300MHz)".into(),
        },
        ServiceTech::DedicatedSla if tpl.center.starts_with("POP") => {
            AccessTopology::EnterprisePtP {
                pop_site: tpl.center.clone(),
                link_id: tpl.mdf.clone(),
            }
        }
        _ => AccessTopology::Copper {
            center: tpl.center.clone(),
            mdf: tpl.mdf.clone(),
            cabinet: tpl.cabinet.clone(),
            pair: tpl.pair.clone(),
            dslam_port: tpl.dslam_port.clone(),
        },
    };

    let nms = match &topology {
        AccessTopology::Fiber { .. } => {
            let rx = tpl.ont_rx_dbm.unwrap_or(-19.5);
            let cause = tpl.ont_down_cause.unwrap_or(OntDownCause::None);
            AccessNmsState::Fiber {
                control_active: true,
                run_online: cause == OntDownCause::None,
                match_state: true,
                distance_m: 1180,
                last_down_cause: cause,
                ont_rx_dbm: rx,
                tx_dbm: 2.1,
                olt_rx_dbm: rx - 1.1,
                temp_c: 48,
                voltage_v: 3.28,
                bias_ma: 12,
            }
        }
        AccessTopology::TdLte { cell_id, band, .. } => {
            if truth == GroundTruthFault::TdLteSectorCongestion {
                AccessNmsState::TdLte {
                    cell_id: cell_id.clone(),
                    band: band.clone(),
                    rsrp_dbm: -82,
                    rsrq_db: -11,
                    sinr_db: 14,
                    sector_load_pct: 96,
                }
            } else {
                AccessNmsState::TdLte {
                    cell_id: cell_id.clone(),
                    band: band.clone(),
                    rsrp_dbm: -107,
                    rsrq_db: -16,
                    sinr_db: -1,
                    sector_load_pct: 62,
                }
            }
        }
        AccessTopology::EnterprisePtP { .. } => {
            if truth == GroundTruthFault::PtPAlignmentOrNv2Mismatch {
                AccessNmsState::PtP {
                    ch0_dbm: -56,
                    ch1_dbm: -74,
                    noise_floor_dbm: -99,
                    ccq_tx_pct: 95,
                    ccq_rx_pct: 44,
                    nv2_cell_radius_km: 5,
                    actual_distance_km: 14,
                }
            } else {
                AccessNmsState::PtP {
                    ch0_dbm: -56,
                    ch1_dbm: -57,
                    noise_floor_dbm: -102,
                    ccq_tx_pct: 98,
                    ccq_rx_pct: 98,
                    nv2_cell_radius_km: 15,
                    actual_distance_km: 14,
                }
            }
        }
        AccessTopology::Copper { .. } => AccessNmsState::Copper {
            oper_up: truth != GroundTruthFault::DeadLandline20117,
            standard: if tpl.service_tech == ServiceTech::Vdsl2 {
                "VDSL2 Profile 17a".into()
            } else {
                "G992.5-Annex A".into()
            },
            channel_mode: DslProfile::Interleaved,
            g_inp: true,
            sra: true,
            ds_rate_kbps: if tpl.service_tech == ServiceTech::Vdsl2 {
                48000
            } else {
                14200
            },
            ds_max_kbps: if tpl.service_tech == ServiceTech::Vdsl2 {
                55000
            } else {
                18400
            },
            us_rate_kbps: 1024,
            ds_snr_db: tpl.ds_snr,
            us_snr_db: (tpl.ds_snr + 1.4).max(0.0),
            ds_att_db: tpl.ds_att,
            us_att_db: tpl.ds_att * 0.6,
            fec: tpl.crc * 12,
            crc: tpl.crc,
            es: tpl.crc / 10,
            ses: tpl.crc / 60,
            uas: if truth == GroundTruthFault::DeadLandline20117 {
                120
            } else {
                0
            },
        },
    };

    let active_session = if tpl.ghost_session {
        Some(IbsngSession {
            session_id: format!("SES-{uid}"),
            username: tpl.service_line.clone(),
            remote_ip: "100.64.8.12".into(),
            nas_ip: "172.16.4.12".into(),
            login_time: "07:40:12".into(),
            duration_secs: 4200,
            is_ghost_lock: true,
            in_mb: 110,
            out_mb: 640,
        })
    } else if tpl.external_ip != "0.0.0.0" {
        Some(IbsngSession {
            session_id: format!("SES-{uid}"),
            username: tpl.service_line.clone(),
            remote_ip: tpl.external_ip.clone(),
            nas_ip: "172.16.4.12".into(),
            login_time: "10:15:00".into(),
            duration_secs: 1800,
            is_ghost_lock: false,
            in_mb: 80,
            out_mb: 450,
        })
    } else {
        None
    };

    let reject_reason = match truth {
        GroundTruthFault::GhostSessionLock => "Simultaneous",
        GroundTruthFault::QuotaExhaustedWalledGarden => "Credit finished",
        GroundTruthFault::WrongPppoePassword => "Wrong password",
        _ => "User-Request",
    };

    let options = vec![
        DialogueOption {
            id: "verify".into(),
            label: "Verify Identity (Owner Name + National ID last 4)".into(),
            required_skill: None,
            action_effect: DialogueEffect::VerifyIdentity,
            customer_reply: format!(
                "I'm {}, National ID ends in {}, line {}.",
                tpl.owner_name, tpl.national_id_last4, tpl.service_line
            ),
            patience_delta: -2,
        },
        DialogueOption {
            id: "empathy".into(),
            label: "[E2] Acknowledge frustration & calm caller".into(),
            required_skill: Some((Skill::Empathy, 2)),
            action_effect: DialogueEffect::DeescalateMood,
            customer_reply: "Alright, sorry for yelling—please just help fix it.".into(),
            patience_delta: 0,
        },
        DialogueOption {
            id: "leds".into(),
            label: "Ask modem LEDs & landline dialtone".into(),
            required_skill: None,
            action_effect: DialogueEffect::AskLedsAndDialtone,
            customer_reply: match &truth {
                GroundTruthFault::DeadLandline20117 => {
                    "Picked up the handset—totally silent, zero dialtone, DSL LED is off.".into()
                }
                GroundTruthFault::FiberCustomerPowerOutageDyingGasp => {
                    "Oh wait... the ONT power brick fell out behind the shelf!".into()
                }
                GroundTruthFault::FiberPatchCordLooseOrBent
                | GroundTruthFault::FiberDropCutOutside
                | GroundTruthFault::RegionalZabbixOutage { .. } => {
                    "Power is on, but the red LOS light is blinking on the SabaFiber ONT!".into()
                }
                _ if tpl.service_tech == ServiceTech::TdLte => {
                    "Power and LTE mode lights are on, but the signal bars on the TD-LTE modem are red and weak.".into()
                }
                _ => "Power and DSL/PON lights are on; landline has normal dialtone.".into(),
            },
            patience_delta: -3,
        },
        DialogueOption {
            id: "mainjack".into(),
            label: "Coach Direct Main-Jack Test (unplug splitter / POS / cordless)".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachDirectMainJack,
            customer_reply: "Okay, unplugged the card reader and splitter and plugged direct."
                .into(),
            patience_delta: -5,
        },
        DialogueOption {
            id: "wifi_vpn".into(),
            label: "Coach Cat6 LAN test & disable VPN / 2.4GHz Wi-Fi".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachWifiVsLanAndVpn,
            customer_reply: "Disconnected the VPN and plugged my laptop straight into the router with a LAN cable.".into(),
            patience_delta: -4,
        },
        DialogueOption {
            id: "fiber_patch".into(),
            label: "Coach SC/APC fiber patch reseat & bend check".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachReseatFiberPatch,
            customer_reply: "Checked behind the TV—the yellow cable was kinked sharp; straightened and clicked it in.".into(),
            patience_delta: -4,
        },
        DialogueOption {
            id: "mtu".into(),
            label: "Coach WAN PPPoE MTU 1492 in router GUI".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachSetMtu1492,
            customer_reply: "Changed MTU from 1500 to 1492 and hit Save!".into(),
            patience_delta: -4,
        },
        DialogueOption {
            id: "sip_alg".into(),
            label: "Coach disable SIP ALG under NAT Forwarding > ALG".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachDisableSipAlg,
            customer_reply: "Opened Advanced > NAT Forwarding > ALG and unchecked SIP ALG.".into(),
            patience_delta: -4,
        },
        DialogueOption {
            id: "tdlte_reposition".into(),
            label: "Coach moving TD-LTE modem near an upper exterior window".into(),
            required_skill: None,
            action_effect: DialogueEffect::CoachRepositionTdLte,
            customer_reply: "Moved the TD-LTE modem out of the hallway onto the upper-floor window sill.".into(),
            patience_delta: -4,
        },
        DialogueOption {
            id: "cgnat_static_ip".into(),
            label: "Explain residential CGNAT vs Static IP add-on for remote access".into(),
            required_skill: None,
            action_effect: DialogueEffect::ExplainCgnatStaticIp,
            customer_reply: "Got it, the 100.64.x.x address is shared CGNAT—let's transfer to Sales for a Static IP.".into(),
            patience_delta: 2,
        },
        DialogueOption {
            id: "port_release".into(),
            label: "[B2] Confirm 24h Port Release SLA & expedite MDF".into(),
            required_skill: Some((Skill::Bureaucracy, 2)),
            action_effect: DialogueEffect::Confirm24hPortRelease,
            customer_reply: "Thank you—knowing the expedited tracking code stops me from filing 195.".into(),
            patience_delta: 12,
        },
    ];

    Ok(ActiveCall {
        call_id: format!("{}-{uid}", tpl.id),
        dnis: tpl.dnis.clone(),
        caller_id: tpl.caller_id.clone(),
        caller_id_matched: tpl.caller_id_matched,
        identity_verified: false,
        mood: tpl.mood,
        patience: 80,
        talk_secs: 0,
        hold_secs: 0,
        acw_secs: 0,
        transcript: vec![tpl.opening_line.clone()],
        available_options: options,
        used_options: BTreeSet::new(),
        subscriber: Subscriber {
            subscriber_id: uid,
            owner_name: tpl.owner_name.clone(),
            national_id_last4: tpl.national_id_last4.clone(),
            shahkar_verified: true,
            registered_mobile: tpl.mobile.clone(),
            service_line: tpl.service_line.clone(),
            city_region: tpl.city_region.clone(),
            service_tech: tpl.service_tech,
            plan_name: tpl.plan_name.clone(),
            status,
            intl_gb_left: tpl.intl_gb_left,
            dom_gb_left: tpl.dom_gb_left,
            days_left: tpl.days_left,
            topology,
            prior_tickets: vec!["PrevShift: Caller called earlier; no line test logged.".into()],
            has_active_195_warning: tpl.status == "PortReleasePending",
        },
        ibsng: IbsngState {
            user_id: uid,
            username: tpl.service_line.clone(),
            group: tpl.plan_name.clone(),
            remaining_gb: tpl.intl_gb_left,
            locked: false,
            mac_bound: None,
            static_ip: if tpl.external_ip.starts_with("185.") {
                Some(tpl.external_ip.clone())
            } else {
                None
            },
            multi_login_cap: 1,
            active_session,
            logs: vec![IbsngLogEntry {
                time: "23:10:04".into(),
                nas_ip: "172.16.4.12".into(),
                success: tpl.external_ip != "0.0.0.0",
                reason: reject_reason.into(),
                terminate_cause: Some("Lost-Carrier".into()),
            }],
        },
        nms,
        tr069: Tr069State {
            last_inform_mins_ago: if tpl.external_ip == "0.0.0.0" { 180 } else { 2 },
            uptime_secs: 4200,
            firmware: "V2.1.4-Saba".into(),
            external_ip: tpl.external_ip.clone(),
            connected_hosts: 5,
            last_ping_loss_pct: None,
            last_ping_avg_ms: None,
        },
        cpe: CpeLocalState {
            model: tpl.cpe_model,
            wan_mode: "PPPoE".into(),
            vpi_vci: matches!(tpl.service_tech, ServiceTech::Adsl2Plus).then_some((0, 35)),
            mtu: tpl.mtu.unwrap_or(1492),
            sip_alg_enabled: tpl.sip_alg_enabled.unwrap_or(false),
            wifi_24ghz_only: truth == GroundTruthFault::Wifi24GhzOrVpnBottleneck,
            vpn_active: truth == GroundTruthFault::Wifi24GhzOrVpnBottleneck,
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
    })
}

/// Loads and parses all 4 embedded Sabanet TOML scenario packs at compile time.
pub fn load_embedded_packs() -> Result<Vec<ScenarioPack>, String> {
    let raw_files = [
        include_str!("../../assets/scenarios/rank1_trainee.toml"),
        include_str!("../../assets/scenarios/rank2_tier1.toml"),
        include_str!("../../assets/scenarios/rank3_tier2.toml"),
        include_str!("../../assets/scenarios/rank4_noc.toml"),
    ];
    let mut packs = Vec::with_capacity(raw_files.len());
    for raw in raw_files {
        let pack: ScenarioPack = toml::from_str(raw).map_err(|e| e.to_string())?;
        for tpl in &pack.cases {
            parse_truth(&tpl.truth, tpl.zabbix_problem_id.clone())?;
            parse_status(&tpl.status)?;
        }
        packs.push(pack);
    }
    Ok(packs)
}
