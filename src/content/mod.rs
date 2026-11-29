pub mod generator;
pub mod scenarios;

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
    use crate::sim::models::{DialogueEffect, GroundTruthFault};

    #[test]
    fn embedded_packs_load_and_generate_deterministic_shift() {
        let packs = scenarios::load_embedded_packs().unwrap();
        assert_eq!(packs.len(), 4);
        assert_eq!(packs[0].rank, Rank::Trainee);
        assert_eq!(packs[1].rank, Rank::Tier1);
        assert_eq!(packs[2].rank, Rank::Tier2);
        assert_eq!(packs[3].rank, Rank::NocEnterprise);

        for pack in &packs {
            assert!(!pack.cases.is_empty());
            for (i, tpl) in pack.cases.iter().enumerate() {
                let call = scenarios::build_call_from_template(tpl, 5000 + i as u32);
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
        let packs = scenarios::load_embedded_packs().unwrap();
        let rank2_pack = packs
            .iter()
            .find(|p| p.rank == Rank::Tier1)
            .expect("Rank::Tier1 pack must exist");
        assert_eq!(rank2_pack.cases.len(), 7);
        let rank2_calls: Vec<ActiveCall> = rank2_pack
            .cases
            .iter()
            .enumerate()
            .map(|(i, tpl)| scenarios::build_call_from_template(tpl, 2000 + i as u32))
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
}
