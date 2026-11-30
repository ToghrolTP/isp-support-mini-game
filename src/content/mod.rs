pub mod generator;
pub mod scenarios;

pub use scenarios::load_embedded_packs;

use crate::sim::models::{ActiveCall, Rank, ZabbixProblem};
use rand::{SeedableRng, rngs::StdRng};

/// Builds a deterministic shift call queue and active Zabbix problem list for the given rank, shift, and seed.
pub fn build_shift_queue(
    rank: Rank,
    shift_number: u32,
    seed: u64,
    count: usize,
) -> (Vec<ActiveCall>, Vec<ZabbixProblem>) {
    let packs = scenarios::load_embedded_packs().expect("embedded TOML scenario packs must parse");
    let mut rng = StdRng::seed_from_u64(seed ^ ((shift_number as u64) << 16) ^ (rank as u64));
    generator::assemble_shift(&packs, rank, shift_number, count, &mut rng)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::{AccessNmsState, AccessTopology, DialogueEffect, GroundTruthFault};

    #[test]
    fn embedded_packs_load_and_generate_deterministic_shift() {
        let packs = load_embedded_packs().unwrap();
        assert_eq!(packs.len(), 4);
        assert_eq!(packs[0].rank, Rank::Trainee);
        assert_eq!(packs[1].rank, Rank::Tier1);
        assert_eq!(packs[2].rank, Rank::Tier2);
        assert_eq!(packs[3].rank, Rank::NocEnterprise);

        for pack in &packs {
            assert!(!pack.cases.is_empty());
            for (i, tpl) in pack.cases.iter().enumerate() {
                let call = scenarios::build_call_from_template(tpl, 5000 + i as u32).unwrap();
                assert!(!call.call_id.is_empty());
                assert!(!call.transcript.is_empty());
            }
        }

        let (q1, z1) = build_shift_queue(Rank::Trainee, 1, 42, 6);
        let (q2, z2) = build_shift_queue(Rank::Trainee, 1, 42, 6);
        assert_eq!(q1.len(), 6);
        assert_eq!(q1, q2);
        assert_eq!(z1, z2);
        assert_eq!(z1[0].id, "ZBX-INFO-01");
        assert!(q1.iter().all(|c| c.call_id.starts_with("r1_")));
    }

    #[test]
    fn generated_calls_cover_all_dialogue_effects_and_rank2_faults() {
        let packs = load_embedded_packs().unwrap();
        let rank2_pack = packs
            .iter()
            .find(|p| p.rank == Rank::Tier1)
            .expect("Rank::Tier1 pack must exist");
        assert_eq!(rank2_pack.cases.len(), 9);
        let rank2_calls: Vec<ActiveCall> = rank2_pack
            .cases
            .iter()
            .enumerate()
            .map(|(i, tpl)| scenarios::build_call_from_template(tpl, 2000 + i as u32).unwrap())
            .collect();

        assert!(
            rank2_calls
                .iter()
                .any(|c| c.truth == GroundTruthFault::Wifi24GhzOrVpnBottleneck)
        );
        assert!(
            rank2_calls
                .iter()
                .any(|c| c.truth == GroundTruthFault::TdLteBadPlacement)
        );
        assert!(
            rank2_calls
                .iter()
                .any(|c| c.truth == GroundTruthFault::CgnatRemoteAccessMismatch)
        );
        assert!(
            rank2_calls
                .iter()
                .any(|c| c.truth == GroundTruthFault::FiberDropCutOutside)
        );
        assert!(
            rank2_calls
                .iter()
                .any(|c| c.truth == GroundTruthFault::TdLteSectorCongestion)
        );

        let (queue, zabbix) = build_shift_queue(Rank::NocEnterprise, 2, 99, 12);
        assert_eq!(queue.len(), 12);
        assert_eq!(zabbix[0].id, "ZBX-PARDIS-01");
        let sample = &queue[0];
        let effects: Vec<DialogueEffect> = sample
            .available_options
            .iter()
            .map(|o| o.action_effect)
            .collect();

        let all_effects = [
            DialogueEffect::VerifyIdentity,
            DialogueEffect::AskLedsAndDialtone,
            DialogueEffect::CoachDirectMainJack,
            DialogueEffect::CoachWifiVsLanAndVpn,
            DialogueEffect::CoachReseatFiberPatch,
            DialogueEffect::CoachDisableSipAlg,
            DialogueEffect::CoachSetMtu1492,
            DialogueEffect::CoachRepositionTdLte,
            DialogueEffect::DeescalateMood,
            DialogueEffect::ExplainCgnatStaticIp,
            DialogueEffect::Confirm24hPortRelease,
        ];
        for expected in all_effects {
            assert!(
                effects.contains(&expected),
                "missing DialogueEffect::{expected:?} in available_options"
            );
        }
    }

    #[test]
    fn dedicated_fiber_and_bgp_ptp_topologies_and_validation_work_correctly() {
        let packs = load_embedded_packs().unwrap();
        let noc_pack = packs
            .iter()
            .find(|p| p.rank == Rank::NocEnterprise)
            .expect("Rank::NocEnterprise pack must exist");

        let tic_tpl = noc_pack
            .cases
            .iter()
            .find(|c| c.id == "r4_tic_intl_loss")
            .expect("r4_tic_intl_loss template must exist");
        let tic_call = scenarios::build_call_from_template(tic_tpl, 7001).unwrap();
        assert!(matches!(
            tic_call.subscriber.topology,
            AccessTopology::Fiber { .. }
        ));
        assert!(matches!(
            tic_call.nms,
            AccessNmsState::Fiber { ont_rx_dbm, .. } if (ont_rx_dbm - (-16.5)).abs() < f32::EPSILON
        ));

        let bgp_tpl = noc_pack
            .cases
            .iter()
            .find(|c| c.id == "r4_bgp_active_loop")
            .expect("r4_bgp_active_loop template must exist");
        let bgp_call = scenarios::build_call_from_template(bgp_tpl, 7002).unwrap();
        assert!(matches!(
            bgp_call.subscriber.topology,
            AccessTopology::EnterprisePtP { .. }
        ));
        assert!(matches!(
            bgp_call.nms,
            AccessNmsState::PtP { ccq_rx_pct, .. } if ccq_rx_pct >= 90
        ));

        let mut bad_truth = tic_tpl.clone();
        bad_truth.truth = "NonExistentFault".into();
        assert!(scenarios::build_call_from_template(&bad_truth, 7003).is_err());

        let mut bad_status = tic_tpl.clone();
        bad_status.status = "UnknownStatus".into();
        assert!(scenarios::build_call_from_template(&bad_status, 7004).is_err());
    }

    fn fault_key(truth: &GroundTruthFault) -> &'static str {
        match truth {
            GroundTruthFault::WrongPppoePassword => "WrongPppoePassword",
            GroundTruthFault::GhostSessionLock => "GhostSessionLock",
            GroundTruthFault::QuotaExhaustedWalledGarden => "QuotaExhaustedWalledGarden",
            GroundTruthFault::HomeSplitterOrPosNoise => "HomeSplitterOrPosNoise",
            GroundTruthFault::DeadLandline20117 => "DeadLandline20117",
            GroundTruthFault::Wifi24GhzOrVpnBottleneck => "Wifi24GhzOrVpnBottleneck",
            GroundTruthFault::FiberPatchCordLooseOrBent => "FiberPatchCordLooseOrBent",
            GroundTruthFault::FiberCustomerPowerOutageDyingGasp => {
                "FiberCustomerPowerOutageDyingGasp"
            }
            GroundTruthFault::FiberDropCutOutside => "FiberDropCutOutside",
            GroundTruthFault::TdLteBadPlacement => "TdLteBadPlacement",
            GroundTruthFault::TdLteSectorCongestion => "TdLteSectorCongestion",
            GroundTruthFault::Mtu1500Fragmentation => "Mtu1500Fragmentation",
            GroundTruthFault::CgnatRemoteAccessMismatch => "CgnatRemoteAccessMismatch",
            GroundTruthFault::PortReleaseSlaDelay => "PortReleaseSlaDelay",
            GroundTruthFault::UnstableCopperNoisyForFastPath => "UnstableCopperNoisyForFastPath",
            GroundTruthFault::VoipSipAlgOneWayAudio => "VoipSipAlgOneWayAudio",
            GroundTruthFault::VoipAuth403OrTimeout408 => "VoipAuth403OrTimeout408",
            GroundTruthFault::MokhaberatMdfJumperFault => "MokhaberatMdfJumperFault",
            GroundTruthFault::RegionalZabbixOutage { .. } => "RegionalZabbixOutage",
            GroundTruthFault::TicInternationalTransitLoss => "TicInternationalTransitLoss",
            GroundTruthFault::PtPAlignmentOrNv2Mismatch => "PtPAlignmentOrNv2Mismatch",
            GroundTruthFault::BgpPeerMisconfigOrDown => "BgpPeerMisconfigOrDown",
        }
    }

    #[test]
    fn all_22_ground_truth_faults_are_covered_and_deescalate_avoids_double_boost() {
        use crate::sim::models::{AgentProfile, OntDownCause};
        use crate::sim::{ShiftEngine, SimAction};
        use std::collections::BTreeSet;

        let packs = load_embedded_packs().unwrap();
        let mut covered = BTreeSet::new();
        let mut calls = Vec::new();
        let mut uid = 9000;
        for pack in &packs {
            for tpl in &pack.cases {
                let call = scenarios::build_call_from_template(tpl, uid).unwrap();
                uid += 1;
                covered.insert(fault_key(&call.truth));
                calls.push(call);
            }
        }
        assert_eq!(
            covered.len(),
            22,
            "Expected all 22 GroundTruthFault variants covered, got: {covered:?}"
        );

        let wrong_pw = calls
            .iter()
            .find(|c| c.truth == GroundTruthFault::WrongPppoePassword)
            .unwrap();
        assert_eq!(wrong_pw.tr069.external_ip, "0.0.0.0");

        let ptp = calls
            .iter()
            .find(|c| c.truth == GroundTruthFault::PtPAlignmentOrNv2Mismatch)
            .unwrap();
        assert!(matches!(
            &ptp.subscriber.topology,
            AccessTopology::EnterprisePtP { pop_site, .. } if pop_site == "POP-East"
        ));
        assert!(matches!(
            ptp.nms,
            AccessNmsState::PtP {
                ccq_rx_pct,
                nv2_cell_radius_km,
                ..
            } if ccq_rx_pct < 60 && nv2_cell_radius_km < 10
        ));

        let fiber_cut = calls
            .iter()
            .find(|c| c.truth == GroundTruthFault::FiberDropCutOutside)
            .unwrap();
        assert!(matches!(
            fiber_cut.nms,
            AccessNmsState::Fiber {
                last_down_cause: OntDownCause::Los,
                run_online: false,
                ..
            }
        ));

        let tdlte_cong = calls
            .iter()
            .find(|c| c.truth == GroundTruthFault::TdLteSectorCongestion)
            .unwrap();
        assert!(matches!(
            tdlte_cong.nms,
            AccessNmsState::TdLte {
                sector_load_pct,
                rsrp_dbm,
                ..
            } if sector_load_pct >= 90 && rsrp_dbm > -90
        ));

        // Verify DeescalateMood option has patience_delta == 0 and gives +20 (not +40) total
        let mut sample = calls[0].clone();
        sample.patience = 50;
        let empathy_opt = sample
            .available_options
            .iter()
            .find(|o| o.action_effect == DialogueEffect::DeescalateMood)
            .unwrap();
        assert_eq!(empathy_opt.patience_delta, 0);

        let mut profile = AgentProfile::new();
        profile.stats.empathy = 3;
        let mut engine = ShiftEngine::new(profile, vec![sample], vec![], vec![]);
        engine.apply(SimAction::Tick { paused: false }).unwrap();
        engine.apply(SimAction::Answer).unwrap();
        engine.apply(SimAction::SelectDialogue(1)).unwrap();
        assert_eq!(engine.active_call.as_ref().unwrap().patience, 70);
    }
}
