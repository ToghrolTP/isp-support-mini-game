use crate::sim::models::{
    AccessNmsState, AccessTopology, ActionError, ActiveCall, AgentStats, CallerMood, CpeModel,
    DialogueEffect, DslProfile, EvidenceTag, GroundTruthFault, OntDownCause, Rank, ZabbixProblem,
};
use crate::sim::state_machine::{require_rank, require_verified_for_sensitive};

/// Applies a live customer coaching or verification dialogue effect to the active call.
pub fn apply_coaching_effect(
    call: &mut ActiveCall,
    effect: DialogueEffect,
    stats: &AgentStats,
) -> String {
    match effect {
        DialogueEffect::VerifyIdentity => {
            call.identity_verified = true;
            call.evidence.insert(EvidenceTag::VerifiedIdentity);
            format!(
                "Identity verified: Owner {}, National ID *{}, Line {}.",
                call.subscriber.owner_name,
                call.subscriber.national_id_last4,
                call.subscriber.service_line
            )
        }
        DialogueEffect::AskLedsAndDialtone => {
            if call.truth == GroundTruthFault::DeadLandline20117 {
                call.evidence.insert(EvidenceTag::LandlineDialtoneDead);
                "Caller confirms: No landline dialtone at all, DSL LED is completely off.".into()
            } else {
                "Caller describes modem LEDs based on current line state.".into()
            }
        }
        DialogueEffect::CoachDirectMainJack => {
            call.evidence.insert(EvidenceTag::DirectMainJackAttempted);
            if stats.empathy < 2 && call.patience < 45 {
                return "Caller snapped: 'I don't have time to crawl behind the desk!' (Try calming them first)".into();
            }
            call.cpe.main_jack_tested = true;
            call.cpe.splitter_bypassed = true;
            if call.truth == GroundTruthFault::HomeSplitterOrPosNoise {
                if let AccessNmsState::Copper {
                    ds_snr_db,
                    us_snr_db,
                    crc,
                    ds_rate_kbps,
                    ..
                } = &mut call.nms
                {
                    *ds_snr_db = 15.2;
                    *us_snr_db = 14.1;
                    *crc = 0;
                    *ds_rate_kbps = (*ds_rate_kbps).max(16380);
                }
                call.remote_fix_applied = true;
                "Caller unplugged POS/cordless splitter and plugged direct into main jack — DSL SNR jumped cleanly!".into()
            } else {
                "Caller connected direct to main jack; line stats remained unchanged.".into()
            }
        }
        DialogueEffect::CoachWifiVsLanAndVpn => {
            call.cpe.wifi_24ghz_only = false;
            call.cpe.vpn_active = false;
            if call.truth == GroundTruthFault::Wifi24GhzOrVpnBottleneck {
                call.remote_fix_applied = true;
                "Caller switched off VPN and tested via Cat6 LAN — speed jumped to full plan rate!"
                    .into()
            } else {
                "Caller tested over LAN with VPN off; symptom persists.".into()
            }
        }
        DialogueEffect::CoachReseatFiberPatch => {
            call.cpe.fiber_cord_reseated = true;
            if call.truth == GroundTruthFault::FiberPatchCordLooseOrBent {
                if let AccessNmsState::Fiber {
                    run_online,
                    last_down_cause,
                    ont_rx_dbm,
                    olt_rx_dbm,
                    ..
                } = &mut call.nms
                {
                    *run_online = true;
                    *last_down_cause = OntDownCause::None;
                    *ont_rx_dbm = -19.4;
                    *olt_rx_dbm = -20.1;
                }
                if call.tr069.external_ip == "0.0.0.0" {
                    call.tr069.external_ip = "100.64.8.12".into();
                    call.tr069.last_inform_mins_ago = 0;
                }
                call.remote_fix_applied = true;
                "Caller un-kinked the SC/APC yellow patch cord and clicked it into the ONT — PON went solid green!".into()
            } else {
                "Caller reseated the optical patch cord; LOS/alarm status did not clear.".into()
            }
        }
        DialogueEffect::CoachDisableSipAlg => {
            if call.cpe.model == CpeModel::TpLinkW8961N {
                "TP-Link TD-W8961N legacy Web UI lacks a SIP ALG toggle — needs Telnet workaround or compatible router.".into()
            } else {
                call.cpe.sip_alg_enabled = false;
                if call.truth == GroundTruthFault::VoipSipAlgOneWayAudio {
                    call.remote_fix_applied = true;
                }
                "Caller unchecked SIP ALG under Advanced > NAT Forwarding > ALG and saved.".into()
            }
        }
        DialogueEffect::CoachSetMtu1492 => {
            call.cpe.mtu = 1492;
            if call.truth == GroundTruthFault::Mtu1500Fragmentation {
                call.remote_fix_applied = true;
                "Caller changed WAN PPPoE MTU from 1500 to 1492 and rebooted — blocked HTTPS sites now load!".into()
            } else {
                "Caller set MTU to 1492; issue unchanged.".into()
            }
        }
        DialogueEffect::CoachRepositionTdLte => {
            call.cpe.modem_repositioned = true;
            if call.truth == GroundTruthFault::TdLteBadPlacement {
                if let AccessNmsState::TdLte {
                    rsrp_dbm,
                    rsrq_db,
                    sinr_db,
                    ..
                } = &mut call.nms
                {
                    *rsrp_dbm = -84;
                    *rsrq_db = -9;
                    *sinr_db = 16;
                }
                call.remote_fix_applied = true;
                "Caller moved the TD-LTE CPE next to the upper window — RSRP improved to -84 dBm, SINR to 16 dB!".into()
            } else {
                "Caller moved modem near window; sector remains congested.".into()
            }
        }
        DialogueEffect::DeescalateMood => {
            call.mood = CallerMood::Calm;
            call.patience = (call.patience + 20).min(100);
            "Caller calmed down after clear empathy and acknowledgment.".into()
        }
        DialogueEffect::ExplainCgnatStaticIp => {
            if call.truth == GroundTruthFault::CgnatRemoteAccessMismatch {
                call.remote_fix_applied = true;
            }
            "Explained residential CGNAT sharing vs Static IP add-on for CCTV/remote access.".into()
        }
        DialogueEffect::Confirm24hPortRelease => {
            if call.truth == GroundTruthFault::PortReleaseSlaDelay {
                call.remote_fix_applied = true;
            }
            "Verified Port Release ticket SLA (24 business hours) and escalated urgent Mokhaberat release.".into()
        }
    }
}

/// Sends a RADIUS Disconnect-Request for the active IBSng session (fails to clear ghost locks).
pub fn ibsng_kill_session(call: &mut ActiveCall) -> Result<String, ActionError> {
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::IbsngInspected);
    let Some(session) = &call.ibsng.active_session else {
        return Err(ActionError::ActionNotApplicable(
            "No active IBSng session to kill".into(),
        ));
    };
    if session.is_ghost_lock {
        return Ok("NAS did not respond to Disconnect-Request (stale Ghost Lock still present in IBSng DB — use Clear!).".into());
    }
    call.ibsng.active_session = None;
    Ok("Sent RADIUS Disconnect-Request to NAS; active session terminated.".into())
}

/// Clears a stale or ghost session lock directly from the IBSng database.
pub fn ibsng_clear_ghost_lock(call: &mut ActiveCall) -> Result<String, ActionError> {
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::IbsngInspected);
    let Some(session) = &call.ibsng.active_session else {
        return Err(ActionError::ActionNotApplicable(
            "No session lock in IBSng to clear".into(),
        ));
    };
    let was_ghost = session.is_ghost_lock;
    call.ibsng.active_session = None;
    if was_ghost && call.truth == GroundTruthFault::GhostSessionLock {
        call.remote_fix_applied = true;
        if call.tr069.external_ip == "0.0.0.0" {
            call.tr069.external_ip = "100.64.8.12".into();
            call.tr069.last_inform_mins_ago = 0;
        }
        Ok("Cleared Ghost Online lock from IBSng DB — subscriber CPE authenticated cleanly via PPPoE!".into())
    } else {
        Ok("Cleared IBSng session entry.".into())
    }
}

/// Removes a MAC address binding in IBSng User Info (requires Tier-2 rank or higher).
pub fn ibsng_clear_mac_bind(call: &mut ActiveCall, rank: Rank) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier2)?;
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::IbsngInspected);
    if call.ibsng.mac_bound.take().is_some() {
        Ok("Cleared Limit MAC Address binding in IBSng User Info.".into())
    } else {
        Err(ActionError::ActionNotApplicable(
            "No MAC binding configured on account".into(),
        ))
    }
}

/// Executes an access-node port or sector reset via NMS (requires Tier-1 rank or higher).
pub fn nms_port_reset(call: &mut ActiveCall, rank: Rank) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier1)?;
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::PortResetAttempted);
    match &mut call.nms {
        AccessNmsState::Copper { oper_up, .. } => {
            *oper_up = true;
            Ok(
                "Executed Huawei DSLAM port reset (`deactivate` / `activate`); line retrained."
                    .into(),
            )
        }
        AccessNmsState::Fiber { .. } => Ok("Executed OLT `ont reset` on GPON port.".into()),
        AccessNmsState::TdLte { .. } => Ok("Triggered TD-LTE sector CPE re-attach.".into()),
        AccessNmsState::PtP { .. } => Err(ActionError::ActionNotApplicable(
            "Use PtP channel/NV2 tuning for radio links".into(),
        )),
    }
}

/// Switches the copper DSLAM line profile (requires Tier-2 rank or higher).
pub fn nms_switch_profile(
    call: &mut ActiveCall,
    rank: Rank,
    profile: DslProfile,
) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier2)?;
    require_verified_for_sensitive(call, false)?;
    call.evidence.insert(EvidenceTag::LineMetricsInspected);
    match &mut call.nms {
        AccessNmsState::Copper {
            channel_mode,
            ds_snr_db,
            ds_rate_kbps,
            ..
        } => {
            if *channel_mode == profile {
                return Ok(format!("Line is already on {profile:?} profile."));
            }
            *channel_mode = profile;
            match profile {
                DslProfile::FastPath => {
                    *ds_snr_db = (*ds_snr_db - 1.5).max(3.0);
                    if call.truth == GroundTruthFault::UnstableCopperNoisyForFastPath {
                        // Feels fixed right now if SNR was borderline, handled in resolution ripple
                        call.remote_fix_applied = *ds_snr_db >= 9.0;
                    }
                    Ok(
                        "Switched line profile to Fast Path (low-latency, reduced error correction)."
                            .into(),
                    )
                }
                DslProfile::Interleaved | DslProfile::StableCap => {
                    *ds_snr_db = (*ds_snr_db + 3.2).min(18.0);
                    *ds_rate_kbps = (*ds_rate_kbps).min(12288);
                    if call.truth == GroundTruthFault::UnstableCopperNoisyForFastPath {
                        call.remote_fix_applied = true;
                    }
                    Ok(
                        "Switched line profile to Interleaved/Stable Cap — SNR margin increased."
                            .into(),
                    )
                }
                _ => Ok(format!("Applied DSLAM profile {:?}.", profile)),
            }
        }
        _ => Err(ActionError::ActionNotApplicable(
            "DSL line profiles apply only to copper ADSL/VDSL ports".into(),
        )),
    }
}

/// Runs TR-069 IPPingDiagnostics toward 8.8.8.8 from the subscriber CPE.
pub fn tr069_ping_diagnostic(
    call: &mut ActiveCall,
    rank: Rank,
    zabbix: &[ZabbixProblem],
) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier1)?;
    call.evidence.insert(EvidenceTag::Tr069PingRun);
    if call.tr069.external_ip == "0.0.0.0" {
        call.tr069.last_ping_loss_pct = Some(100);
        call.tr069.last_ping_avg_ms = None;
        return Ok("TR-069 IPPingDiagnostics failed: WANPPPConnection has IP 0.0.0.0.".into());
    }
    let outage = matches!(
        call.truth,
        GroundTruthFault::TicInternationalTransitLoss
            | GroundTruthFault::RegionalZabbixOutage { .. }
    ) || zabbix
        .iter()
        .any(|z| z.matches_region.as_deref() == Some(&call.subscriber.city_region));
    if outage {
        call.tr069.last_ping_loss_pct = Some(25);
        call.tr069.last_ping_avg_ms = Some(148);
        Ok(
            "TR-069 IPPingDiagnostics (8.8.8.8): 25% loss, avg 148ms (upstream degradation)."
                .into(),
        )
    } else {
        call.tr069.last_ping_loss_pct = Some(0);
        call.tr069.last_ping_avg_ms = Some(24);
        Ok("TR-069 IPPingDiagnostics (8.8.8.8): 0% loss, avg 24ms (WAN link healthy!).".into())
    }
}

/// Sends a GenieACS TR-069 Reboot RPC to the subscriber CPE.
pub fn tr069_reboot(call: &mut ActiveCall, rank: Rank) -> Result<String, ActionError> {
    require_rank(rank, Rank::Tier1)?;
    call.tr069.last_inform_mins_ago = 0;
    call.tr069.uptime_secs = 15;
    Ok("Pushed GenieACS `Reboot` RPC to CPE; device came back online.".into())
}

/// Formats Huawei MA5600T/OLT, TD-LTE, or MikroTik PtP NMS telemetry lines for the UI pane.
pub fn format_huawei_nms(nms: &AccessNmsState, topology: &AccessTopology) -> Vec<String> {
    match (nms, topology) {
        (
            AccessNmsState::Copper {
                oper_up,
                standard,
                channel_mode,
                g_inp,
                sra,
                ds_rate_kbps,
                ds_max_kbps,
                us_rate_kbps,
                ds_snr_db,
                us_snr_db,
                ds_att_db,
                us_att_db,
                fec,
                crc,
                es,
                ses,
                uas,
            },
            AccessTopology::Copper {
                center, dslam_port, ..
            },
        ) => vec![
            format!("MA5600T({center})# display line operation {dslam_port}"),
            format!(
                "Port Oper State                 : {}",
                if *oper_up {
                    "Showtime (Up)"
                } else {
                    "Down / Handshaking"
                }
            ),
            format!("Channel mode                    : {channel_mode:?}"),
            format!("Standard in port training       : {standard}"),
            format!(
                "G.INP / SRA                     : {} / {}",
                if *g_inp { "Enable" } else { "Disable" },
                if *sra { "Enable" } else { "Disable" }
            ),
            format!("Downstream actual / max (Kbps)  : {ds_rate_kbps} / {ds_max_kbps}"),
            format!("Upstream actual rate (Kbps)     : {us_rate_kbps}"),
            format!("Downstream / Upstream SNR (dB)  : {ds_snr_db:.1} / {us_snr_db:.1}"),
            format!("Downstream / Upstream Att (dB)  : {ds_att_db:.1} / {us_att_db:.1}"),
            format!("Counters (FEC/CRC/ES/SES/UAS)   : {fec} / {crc} / {es} / {ses} / {uas}"),
        ],
        (
            AccessNmsState::Fiber {
                control_active,
                run_online,
                match_state,
                distance_m,
                last_down_cause,
                ont_rx_dbm,
                tx_dbm,
                olt_rx_dbm,
                temp_c,
                voltage_v,
                bias_ma,
            },
            AccessTopology::Fiber {
                olt_host,
                fsp,
                ont_id,
                ont_sn,
            },
        ) => vec![
            format!("{olt_host}(config-if-gpon)# display ont info {fsp} {ont_id}"),
            format!(
                "Control flag / Run state        : {} / {}",
                if *control_active {
                    "active"
                } else {
                    "deactivated"
                },
                if *run_online { "online" } else { "offline" }
            ),
            format!(
                "Match state / ONT distance(m)   : {} / {distance_m}m",
                if *match_state { "match" } else { "mismatch" }
            ),
            format!("SN                              : {ont_sn}"),
            format!("Last down cause                 : {last_down_cause:?}"),
            format!(
                "ONT Rx / Tx / OLT Rx (dBm)      : {ont_rx_dbm:.2} / {tx_dbm:.2} / {olt_rx_dbm:.2}"
            ),
            format!("Temp / Voltage / Bias           : {temp_c}C / {voltage_v:.3}V / {bias_ma}mA"),
        ],
        (
            AccessNmsState::TdLte {
                cell_id,
                band,
                rsrp_dbm,
                rsrq_db,
                sinr_db,
                sector_load_pct,
            },
            _,
        ) => vec![
            format!("TD-LTE Sector Telemetry | CELL_ID: {cell_id} | Band: {band}"),
            format!("RSRP: {rsrp_dbm} dBm | RSRQ: {rsrq_db} dB | SINR: {sinr_db} dB"),
            format!("Sector Load: {sector_load_pct}%"),
        ],
        (
            AccessNmsState::PtP {
                ch0_dbm,
                ch1_dbm,
                noise_floor_dbm,
                ccq_tx_pct,
                ccq_rx_pct,
                nv2_cell_radius_km,
                actual_distance_km,
            },
            AccessTopology::EnterprisePtP { pop_site, link_id },
        ) => vec![
            format!("MikroTik PtP [{pop_site} :: {link_id}]"),
            format!(
                "Signal Ch0/Ch1: {ch0_dbm} / {ch1_dbm} dBm | Noise Floor: {noise_floor_dbm} dBm"
            ),
            format!(
                "CCQ Tx/Rx: {ccq_tx_pct}% / {ccq_rx_pct}% | NV2 Cell Radius: {nv2_cell_radius_km}km (True: {actual_distance_km}km)"
            ),
        ],
        _ => vec!["No matching NMS view for topology.".into()],
    }
}

/// Evaluates deterministic diagnostic CLI commands gated by agent rank and active fault state.
pub fn run_cli_command(
    rank: Rank,
    tech_stat: u8,
    call: Option<&ActiveCall>,
    zabbix: &[ZabbixProblem],
    raw_cmd: &str,
) -> Result<Vec<String>, ActionError> {
    let parts: Vec<&str> = raw_cmd.split_whitespace().collect();
    let Some((&cmd, args)) = parts.split_first() else {
        return Ok(vec![]);
    };

    match cmd {
        "help" => Ok(vec![
            "Available: help, clear, ping <host>, nslookup <domain>".into(),
            "Rank 2+: mtu-probe <host> | Rank 3+: mtr --report <host>, sip-check, mikrotik ... | Rank 4: bgp summary".into(),
        ]),
        "ping" => {
            let target = args.first().copied().unwrap_or("8.8.8.8");
            let offline = call.is_some_and(|c| {
                matches!(
                    c.truth,
                    GroundTruthFault::WrongPppoePassword
                        | GroundTruthFault::DeadLandline20117
                        | GroundTruthFault::FiberDropCutOutside
                        | GroundTruthFault::FiberCustomerPowerOutageDyingGasp
                ) || (matches!(
                    c.truth,
                    GroundTruthFault::GhostSessionLock
                        | GroundTruthFault::FiberPatchCordLooseOrBent
                ) && !c.remote_fix_applied)
            });
            let tic_loss = call
                .is_some_and(|c| c.truth == GroundTruthFault::TicInternationalTransitLoss)
                && !target.ends_with(".ir");
            let regional_outage = call
                .is_some_and(|c| matches!(c.truth, GroundTruthFault::RegionalZabbixOutage { .. }));
            if offline {
                Ok(vec![format!(
                    "PING {target}: 100% packet loss (CPE unreachable)"
                )])
            } else if tic_loss {
                Ok(vec![format!(
                    "PING {target}: 56 data bytes — 25% packet loss, avg 172.4 ms (TIC intl degradation)"
                )])
            } else if regional_outage {
                Ok(vec![format!(
                    "PING {target}: 56 data bytes — 25% packet loss, avg 148.0 ms (regional upstream outage)"
                )])
            } else {
                Ok(vec![format!(
                    "PING {target}: 0% packet loss, avg 23.1 ms"
                )])
            }
        }
        "nslookup" => {
            let domain = args.first().copied().unwrap_or("sabanet.ir");
            Ok(vec![
                "Server:  dns1.sabanet.ir (AS39501)".into(),
                format!("Name:    {domain}"),
                "Address: 185.143.232.10".into(),
            ])
        }
        "mtu-probe" => {
            require_rank(rank, Rank::Tier1)?;
            let target = args.first().copied().unwrap_or("4.2.2.4");
            let mtu_fail = call.is_some_and(|c| {
                c.truth == GroundTruthFault::Mtu1500Fragmentation && c.cpe.mtu > 1492
            });
            if mtu_fail {
                Ok(vec![
                    format!("Pinging {target} with 1472 bytes of data (DF=1):"),
                    "Packet needs to be fragmented but DF set.".into(),
                    "Tip: Lower PPPoE MTU from 1500 to 1492 (or 1480).".into(),
                ])
            } else {
                Ok(vec![format!(
                    "Pinging {target} with 1464 bytes of data (DF=1): Reply in 21ms — MTU 1492 clean."
                )])
            }
        }
        "mtr" => {
            require_rank(rank, Rank::Tier2)?;
            let target = args
                .iter()
                .copied()
                .find(|a| !a.starts_with('-'))
                .unwrap_or("8.8.8.8");
            let real_tic_loss = call.is_some_and(|c| {
                c.truth == GroundTruthFault::TicInternationalTransitLoss && !target.ends_with(".ir")
            }) || zabbix.iter().any(|z| z.host.contains("TIC"));
            let final_loss = if real_tic_loss { "24.0%" } else { "0.0%" };
            let final_avg = if real_tic_loss { "168.4" } else { "23.0" };
            let mut out = vec![
                "HOST: ops-node.sabanet.ir    Loss%   Snt   Last   Avg   Best   Wrst   StDev".into(),
                "  1.|-- 192.168.1.1          0.0%   100    0.8   0.9    0.6    2.1     0.2".into(),
                "  2.|-- bras-teh01.saba      0.0%   100    6.5   7.1    5.8   14.2     1.1".into(),
                "  3.|-- core-ix.as39501     35.0%   100   14.2  15.0   12.1   28.4     2.0".into(),
                format!(
                    "  4.|-- tic-transit.ir       {final_loss:>5}  100   45.6  52.1   40.2  202.1    29.1"
                ),
                format!(
                    "  5.|-- {target:<20} {final_loss:>5}  100   22.4 {final_avg:>5}   21.5  188.1    14.8"
                ),
            ];
            if tech_stat >= 4 && !real_tic_loss {
                out.push("[Tech>=4 Hint] Hop 3 35% loss is core ICMP rate-limiting (Hop 5 is 0.0% — link is clean).".into());
            }
            Ok(out)
        }
        "sip-check" | "asterisk" => {
            require_rank(rank, Rank::Tier2)?;
            let Some(c) = call else {
                return Ok(vec!["No active subscriber context.".into()]);
            };
            if c.truth == GroundTruthFault::VoipSipAlgOneWayAudio && c.cpe.sip_alg_enabled {
                Ok(vec![
                    "asterisk -rx 'sip show peers': Sabafon/Sabatel Registered, RTP media mismatch (SIP ALG rewriting private Contact header -> One-Way Audio)".into(),
                ])
            } else if c.truth == GroundTruthFault::VoipAuth403OrTimeout408 {
                Ok(vec![
                    "asterisk -rx 'sip show peers': UNREACHABLE / 408 Request Timeout (UDP 5060 blocked or Fail2ban jail triggered)".into(),
                ])
            } else {
                Ok(vec![
                    "SIP Trunk / Sabafon Peer: OK (32 ms), RTP symmetric.".into(),
                ])
            }
        }
        "mikrotik" => {
            require_rank(rank, Rank::Tier2)?;
            if raw_cmd.contains("ppp") {
                if let Some(c) = call
                    && let Some(s) = &c.ibsng.active_session
                {
                    return Ok(vec![format!(
                        "/ppp active print: name={} service=pppoe address={} uptime={}s (ghost_lock={})",
                        s.username, s.remote_ip, s.duration_secs, s.is_ghost_lock
                    )]);
                }
                Ok(vec![
                    "/ppp active print: 0 matching active sessions on BRAS.".into(),
                ])
            } else {
                Ok(vec![
                    "/log print where message~\"radius\": radius authentication check completed"
                        .into(),
                ])
            }
        }
        "bgp" => {
            require_rank(rank, Rank::NocEnterprise)?;
            let bgp_bad =
                call.is_some_and(|c| c.truth == GroundTruthFault::BgpPeerMisconfigOrDown);
            if bgp_bad {
                Ok(vec![
                    "display bgp peer (AS39501): Neighbor 198.51.100.2 AS65010 State=Active (TCP 179 handshake failing)".into(),
                ])
            } else {
                Ok(vec![
                    "display bgp peer (AS39501): Neighbor 185.143.232.1 AS12880 State=Established PfxRcd=4120".into(),
                ])
            }
        }
        _ => Err(ActionError::UnknownCommand(raw_cmd.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::*;
    use std::collections::BTreeSet;

    fn test_call_with_fault(truth: GroundTruthFault) -> ActiveCall {
        ActiveCall {
            call_id: "C-10".into(),
            dnis: "1524-Tech".into(),
            caller_id: "02188112233".into(),
            caller_id_matched: true,
            identity_verified: true,
            mood: CallerMood::Calm,
            patience: 80,
            talk_secs: 20,
            hold_secs: 0,
            acw_secs: 0,
            transcript: vec![],
            available_options: vec![],
            used_options: BTreeSet::new(),
            subscriber: Subscriber {
                subscriber_id: 22,
                owner_name: "Sara Ahmadi".into(),
                national_id_last4: "1234".into(),
                shahkar_verified: true,
                registered_mobile: "09121112233".into(),
                service_line: "02188112233".into(),
                city_region: "Pardis".into(),
                service_tech: ServiceTech::Adsl2Plus,
                plan_name: "ADSL2+ 16M".into(),
                status: AccountStatus::Active,
                intl_gb_left: 50.0,
                dom_gb_left: 80.0,
                days_left: 20,
                topology: AccessTopology::Copper {
                    center: "Pardis-01".into(),
                    mdf: "MDF-1".into(),
                    cabinet: "K-3".into(),
                    pair: "44".into(),
                    dslam_port: "0/2/1".into(),
                },
                prior_tickets: vec![],
                has_active_195_warning: false,
            },
            ibsng: IbsngState {
                user_id: 22,
                username: "02188112233".into(),
                group: "ADSL_16M".into(),
                remaining_gb: 50.0,
                locked: false,
                mac_bound: None,
                static_ip: None,
                multi_login_cap: 1,
                active_session: Some(IbsngSession {
                    session_id: "S-9".into(),
                    username: "02188112233".into(),
                    remote_ip: "100.64.1.9".into(),
                    nas_ip: "172.16.4.12".into(),
                    login_time: "09:10:00".into(),
                    duration_secs: 5000,
                    is_ghost_lock: true,
                    in_mb: 120,
                    out_mb: 880,
                }),
                logs: vec![],
            },
            nms: AccessNmsState::Copper {
                oper_up: true,
                standard: "G992.5-Annex A".into(),
                channel_mode: DslProfile::Interleaved,
                g_inp: true,
                sra: true,
                ds_rate_kbps: 8192,
                ds_max_kbps: 14000,
                us_rate_kbps: 1024,
                ds_snr_db: 5.5,
                us_snr_db: 7.0,
                ds_att_db: 26.0,
                us_att_db: 14.0,
                fec: 2400,
                crc: 310,
                es: 45,
                ses: 9,
                uas: 0,
            },
            tr069: Tr069State {
                last_inform_mins_ago: 2,
                uptime_secs: 1200,
                firmware: "1.0".into(),
                external_ip: "100.64.1.9".into(),
                connected_hosts: 2,
                last_ping_loss_pct: None,
                last_ping_avg_ms: None,
            },
            cpe: CpeLocalState {
                model: CpeModel::TpLinkW9970,
                wan_mode: "PPPoE".into(),
                vpi_vci: Some((0, 35)),
                mtu: 1500,
                sip_alg_enabled: true,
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
    fn direct_main_jack_improves_snr_when_home_splitter_is_faulty() {
        let mut call = test_call_with_fault(GroundTruthFault::HomeSplitterOrPosNoise);
        let stats = AgentStats {
            tech: 3,
            empathy: 4,
            bureaucracy: 2,
        };
        let _msg = apply_coaching_effect(&mut call, DialogueEffect::CoachDirectMainJack, &stats);
        assert!(call.cpe.main_jack_tested);
        assert!(
            call.evidence
                .contains(&EvidenceTag::DirectMainJackAttempted)
        );
        if let AccessNmsState::Copper { ds_snr_db, crc, .. } = call.nms {
            assert!(ds_snr_db >= 14.0);
            assert_eq!(crc, 0);
        } else {
            panic!("expected copper NMS");
        }
    }

    #[test]
    fn mtr_distinguishes_intermediate_icmp_rate_limit_from_real_tic_loss() {
        let healthy = test_call_with_fault(GroundTruthFault::Wifi24GhzOrVpnBottleneck);
        let lines =
            run_cli_command(Rank::Tier2, 4, Some(&healthy), &[], "mtr --report 8.8.8.8").unwrap();
        let joined = lines.join("\n");
        assert!(joined.contains("35.0%"));
        assert!(joined.contains("8.8.8.8") && joined.contains("0.0%"));

        let tic = test_call_with_fault(GroundTruthFault::TicInternationalTransitLoss);
        let tic_lines =
            run_cli_command(Rank::Tier2, 4, Some(&tic), &[], "mtr --report 8.8.8.8").unwrap();
        let tic_joined = tic_lines.join("\n");
        assert!(tic_joined.contains("8.8.8.8") && tic_joined.contains("24.0%"));
    }

    #[test]
    fn mtu_probe_flags_df_fragmentation_at_1500_when_mismatch_active() {
        let call = test_call_with_fault(GroundTruthFault::Mtu1500Fragmentation);
        let lines = run_cli_command(Rank::Tier1, 3, Some(&call), &[], "mtu-probe 4.2.2.4").unwrap();
        assert!(lines.join("\n").contains("Packet needs to be fragmented"));
    }

    #[test]
    fn ibsng_actions_handle_ghost_lock_kill_vs_clear_and_mac_bind() {
        let mut call = test_call_with_fault(GroundTruthFault::GhostSessionLock);
        let kill_msg = ibsng_kill_session(&mut call).unwrap();
        assert!(kill_msg.contains("Ghost Lock"));
        assert!(call.ibsng.active_session.is_some());
        assert!(!call.remote_fix_applied);

        let clear_msg = ibsng_clear_ghost_lock(&mut call).unwrap();
        assert!(clear_msg.contains("Cleared Ghost Online lock"));
        assert!(call.ibsng.active_session.is_none());
        assert!(call.remote_fix_applied);

        assert!(matches!(
            ibsng_clear_mac_bind(&mut call, Rank::Tier1).unwrap_err(),
            ActionError::InsufficientRank(Rank::Tier2)
        ));
        assert!(matches!(
            ibsng_clear_mac_bind(&mut call, Rank::Tier2).unwrap_err(),
            ActionError::ActionNotApplicable(_)
        ));
        call.ibsng.mac_bound = Some("AA:BB:CC:DD:EE:FF".into());
        assert!(ibsng_clear_mac_bind(&mut call, Rank::Tier2).is_ok());
        assert!(call.ibsng.mac_bound.is_none());
    }

    #[test]
    fn unverified_caller_records_auth_violation_on_sensitive_actions() {
        let mut call = test_call_with_fault(GroundTruthFault::GhostSessionLock);
        call.identity_verified = false;
        assert!(!call.auth_violation_recorded);
        ibsng_clear_ghost_lock(&mut call).unwrap();
        assert!(call.auth_violation_recorded);
    }

    #[test]
    fn nms_profile_switch_and_port_reset_update_copper_and_reject_ptp() {
        let mut call = test_call_with_fault(GroundTruthFault::UnstableCopperNoisyForFastPath);
        assert!(nms_port_reset(&mut call, Rank::Tier1).is_ok());
        assert!(call.evidence.contains(&EvidenceTag::PortResetAttempted));

        // Repeat switch to current profile is idempotent and does not mutate SNR/rate
        let noop_msg = nms_switch_profile(&mut call, Rank::Tier2, DslProfile::Interleaved).unwrap();
        assert_eq!(noop_msg, "Line is already on Interleaved profile.");
        if let AccessNmsState::Copper {
            ds_snr_db,
            ds_rate_kbps,
            ..
        } = call.nms
        {
            assert!((ds_snr_db - 5.5).abs() < f32::EPSILON);
            assert_eq!(ds_rate_kbps, 8192);
        }

        // Switching to FastPath lowers SNR, switching back to Interleaved applies fix
        nms_switch_profile(&mut call, Rank::Tier2, DslProfile::FastPath).unwrap();
        assert!(!call.remote_fix_applied);
        nms_switch_profile(&mut call, Rank::Tier2, DslProfile::Interleaved).unwrap();
        assert!(call.remote_fix_applied);
        assert!(call.evidence.contains(&EvidenceTag::LineMetricsInspected));

        // Repeatedly toggling FastPath <-> Interleaved clamps SNR at 18.0 dB
        for _ in 0..10 {
            nms_switch_profile(&mut call, Rank::Tier2, DslProfile::FastPath).unwrap();
            nms_switch_profile(&mut call, Rank::Tier2, DslProfile::Interleaved).unwrap();
        }
        if let AccessNmsState::Copper { ds_snr_db, .. } = call.nms {
            assert!(ds_snr_db <= 18.0 + f32::EPSILON);
        }

        call.nms = AccessNmsState::PtP {
            ch0_dbm: -55,
            ch1_dbm: -56,
            noise_floor_dbm: -92,
            ccq_tx_pct: 94,
            ccq_rx_pct: 91,
            nv2_cell_radius_km: 10,
            actual_distance_km: 14,
        };
        assert!(matches!(
            nms_port_reset(&mut call, Rank::Tier1).unwrap_err(),
            ActionError::ActionNotApplicable(_)
        ));
    }

    #[test]
    fn ping_and_tr069_reflect_offline_outages_and_post_fix_recovery() {
        for fault in [
            GroundTruthFault::WrongPppoePassword,
            GroundTruthFault::DeadLandline20117,
            GroundTruthFault::FiberDropCutOutside,
            GroundTruthFault::FiberCustomerPowerOutageDyingGasp,
        ] {
            let call = test_call_with_fault(fault);
            let out = run_cli_command(Rank::Trainee, 1, Some(&call), &[], "ping 8.8.8.8").unwrap();
            assert!(out[0].contains("100% packet loss (CPE unreachable)"));
        }

        // GhostSessionLock starts with 0.0.0.0 and 100% loss, then recovers on ibsng_clear_ghost_lock
        let mut ghost_call = test_call_with_fault(GroundTruthFault::GhostSessionLock);
        ghost_call.tr069.external_ip = "0.0.0.0".into();
        ghost_call.tr069.last_inform_mins_ago = 180;
        let pre_ghost_ping =
            run_cli_command(Rank::Trainee, 1, Some(&ghost_call), &[], "ping 8.8.8.8").unwrap();
        assert!(pre_ghost_ping[0].contains("100% packet loss"));
        ibsng_clear_ghost_lock(&mut ghost_call).unwrap();
        assert_eq!(ghost_call.tr069.external_ip, "100.64.8.12");
        assert_eq!(ghost_call.tr069.last_inform_mins_ago, 0);
        let post_ghost_ping =
            run_cli_command(Rank::Trainee, 1, Some(&ghost_call), &[], "ping 8.8.8.8").unwrap();
        assert!(post_ghost_ping[0].contains("0% packet loss"));
        let tr_ping = tr069_ping_diagnostic(&mut ghost_call, Rank::Tier1, &[]).unwrap();
        assert!(tr_ping.contains("0% loss"));

        // FiberPatchCordLooseOrBent recovers TR-069 IP and ping after CoachReseatFiberPatch
        let mut fiber_call = test_call_with_fault(GroundTruthFault::FiberPatchCordLooseOrBent);
        fiber_call.tr069.external_ip = "0.0.0.0".into();
        fiber_call.tr069.last_inform_mins_ago = 180;
        fiber_call.nms = AccessNmsState::Fiber {
            control_active: true,
            run_online: false,
            match_state: true,
            distance_m: 340,
            last_down_cause: OntDownCause::Losi,
            ont_rx_dbm: -32.4,
            tx_dbm: 2.1,
            olt_rx_dbm: -33.0,
            temp_c: 42,
            voltage_v: 3.3,
            bias_ma: 14,
        };
        let pre_fiber_ping =
            run_cli_command(Rank::Trainee, 1, Some(&fiber_call), &[], "ping 8.8.8.8").unwrap();
        assert!(pre_fiber_ping[0].contains("100% packet loss"));
        apply_coaching_effect(
            &mut fiber_call,
            DialogueEffect::CoachReseatFiberPatch,
            &AgentStats::default(),
        );
        assert_eq!(fiber_call.tr069.external_ip, "100.64.8.12");
        assert_eq!(fiber_call.tr069.last_inform_mins_ago, 0);
        let post_fiber_ping =
            run_cli_command(Rank::Trainee, 1, Some(&fiber_call), &[], "ping 8.8.8.8").unwrap();
        assert!(post_fiber_ping[0].contains("0% packet loss"));

        // RegionalZabbixOutage and TicInternationalTransitLoss report upstream packet loss
        let reg_call = test_call_with_fault(GroundTruthFault::RegionalZabbixOutage {
            problem_id: "ZBX-PARDIS-01".into(),
        });
        let reg_ping =
            run_cli_command(Rank::Trainee, 1, Some(&reg_call), &[], "ping sabanet.ir").unwrap();
        assert!(reg_ping[0].contains("25% packet loss"));

        let tic_call = test_call_with_fault(GroundTruthFault::TicInternationalTransitLoss);
        let tic_ir =
            run_cli_command(Rank::Trainee, 1, Some(&tic_call), &[], "ping sabanet.ir").unwrap();
        assert!(tic_ir[0].contains("0% packet loss"));
        let tic_intl =
            run_cli_command(Rank::Trainee, 1, Some(&tic_call), &[], "ping 8.8.8.8").unwrap();
        assert!(tic_intl[0].contains("25% packet loss"));
    }

    #[test]
    fn mtr_defaults_to_8_8_8_8_when_only_flags_passed() {
        let healthy = test_call_with_fault(GroundTruthFault::Wifi24GhzOrVpnBottleneck);
        let lines = run_cli_command(Rank::Tier2, 4, Some(&healthy), &[], "mtr --report").unwrap();
        let last_hop = &lines[5];
        assert!(last_hop.contains("8.8.8.8"));
        assert!(!last_hop.contains("--report"));
    }

    #[test]
    fn tr069_diagnostics_and_huawei_nms_formatting_cover_variants() {
        let mut call = test_call_with_fault(GroundTruthFault::FiberPatchCordLooseOrBent);
        call.nms = AccessNmsState::Fiber {
            control_active: true,
            run_online: false,
            match_state: true,
            distance_m: 340,
            last_down_cause: OntDownCause::Los,
            ont_rx_dbm: -33.5,
            tx_dbm: 2.1,
            olt_rx_dbm: -34.0,
            temp_c: 42,
            voltage_v: 3.312,
            bias_ma: 17,
        };
        call.subscriber.topology = AccessTopology::Fiber {
            olt_host: "OLT-PAR-01".into(),
            fsp: "0/1/2".into(),
            ont_id: 4,
            ont_sn: "48575443AABBCCDD".into(),
        };
        let fiber_lines = format_huawei_nms(&call.nms, &call.subscriber.topology);
        assert!(fiber_lines[0].contains("OLT-PAR-01"));

        let stats = AgentStats::default();
        apply_coaching_effect(&mut call, DialogueEffect::CoachReseatFiberPatch, &stats);
        assert!(call.remote_fix_applied);
        assert!(call.cpe.fiber_cord_reseated);

        let zabbix = vec![ZabbixProblem {
            id: "Z-1".into(),
            severity: ZabbixSeverity::High,
            host: "POP-Pardis".into(),
            problem: "Uplink Down".into(),
            duration_mins: 12,
            acked: false,
            matches_region: Some("Pardis".into()),
        }];
        let ping_out = tr069_ping_diagnostic(&mut call, Rank::Tier1, &zabbix).unwrap();
        assert!(ping_out.contains("25% loss"));
        assert_eq!(call.tr069.last_ping_loss_pct, Some(25));

        tr069_reboot(&mut call, Rank::Tier1).unwrap();
        assert_eq!(call.tr069.uptime_secs, 15);
        assert_eq!(call.tr069.last_inform_mins_ago, 0);
    }

    #[test]
    fn cli_gates_ranks_and_supports_all_diagnostic_commands() {
        let call = test_call_with_fault(GroundTruthFault::BgpPeerMisconfigOrDown);
        assert_eq!(
            run_cli_command(Rank::Tier2, 4, Some(&call), &[], "bgp summary").unwrap_err(),
            ActionError::InsufficientRank(Rank::NocEnterprise)
        );
        let bgp = run_cli_command(Rank::NocEnterprise, 5, Some(&call), &[], "bgp summary").unwrap();
        assert!(bgp[0].contains("State=Active"));

        let mk = run_cli_command(Rank::Tier2, 3, Some(&call), &[], "mikrotik ppp active").unwrap();
        assert!(mk[0].contains("ghost_lock=true"));

        assert!(matches!(
            run_cli_command(Rank::Trainee, 1, Some(&call), &[], "rm -rf /").unwrap_err(),
            ActionError::UnknownCommand(_)
        ));
    }
}
