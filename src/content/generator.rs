use crate::content::scenarios::{ScenarioPack, build_call_from_template};
use crate::sim::models::{ActiveCall, Rank, ZabbixProblem, ZabbixSeverity};
use rand::Rng;
use rand::seq::SliceRandom;

/// Assembles a seeded shift call queue and Zabbix alarm board from packs eligible for `rank`.
pub fn assemble_shift<R: Rng + ?Sized>(
    packs: &[ScenarioPack],
    rank: Rank,
    shift_number: u32,
    count: usize,
    rng: &mut R,
) -> (Vec<ActiveCall>, Vec<ZabbixProblem>) {
    let mut pool = Vec::new();
    for pack in packs {
        if pack.rank <= rank {
            pool.extend(pack.cases.iter().cloned());
        }
    }
    pool.shuffle(rng);

    let mut queue = Vec::with_capacity(count);
    if !pool.is_empty() {
        for idx in 0..count {
            let tpl = &pool[idx % pool.len()];
            let uid = 10_000 + shift_number * 100 + idx as u32;
            queue.push(
                build_call_from_template(tpl, uid)
                    .expect("embedded scenario template must parse cleanly"),
            );
        }
    }

    let zabbix = if rank >= Rank::NocEnterprise {
        vec![ZabbixProblem {
            id: "ZBX-PARDIS-01".into(),
            severity: ZabbixSeverity::High,
            host: "OLT-Pardis-01".into(),
            problem: "PON 0/1/2 — 14 ONTs LOS (Excavation Cut Alert)".into(),
            duration_mins: 9,
            acked: false,
            matches_region: Some("Pardis".into()),
        }]
    } else {
        vec![ZabbixProblem {
            id: "ZBX-INFO-01".into(),
            severity: ZabbixSeverity::Warning,
            host: "BRAS-Tehran-02".into(),
            problem: "Minor evening session spike (Nominal SLA)".into(),
            duration_mins: 4,
            acked: true,
            matches_region: None,
        }]
    };

    (queue, zabbix)
}
