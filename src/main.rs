use isp_support_mini_game::content::build_shift_queue;
use isp_support_mini_game::save::{default_save_path, load_career};
use isp_support_mini_game::sim::ShiftEngine;
use isp_support_mini_game::sim::models::AgentProfile;
use isp_support_mini_game::tui::run_tui_app;
use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut seed: u64 = 20261129;
    let mut new_career = false;
    let mut save_path = default_save_path();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--new-career" => new_career = true,
            "--seed" if i + 1 < args.len() => {
                seed = args[i + 1].parse().unwrap_or(seed);
                i += 1;
            }
            "--save-path" if i + 1 < args.len() => {
                save_path = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let (profile, pending, effective_seed) = if new_career {
        (AgentProfile::new(), vec![], seed)
    } else {
        match load_career(&save_path) {
            Ok(Some(save)) => (save.profile, save.pending_consequences, save.seed),
            Ok(None) => (AgentProfile::new(), vec![], seed),
            Err(e) => {
                eprintln!("Warning: {e}; starting fresh career.");
                (AgentProfile::new(), vec![], seed)
            }
        }
    };

    let (queue, zabbix) = build_shift_queue(profile.rank, profile.shift_number, effective_seed, 6);
    let engine = ShiftEngine::new(profile, queue, zabbix, pending);
    run_tui_app(engine, save_path, effective_seed)
}
