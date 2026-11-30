use isp_support_mini_game::content::build_shift_queue;
use isp_support_mini_game::save::{default_save_path, load_career};
use isp_support_mini_game::sim::ShiftEngine;
use isp_support_mini_game::sim::models::AgentProfile;
use isp_support_mini_game::tui::run_tui_app;
use std::path::{Path, PathBuf};

fn build_startup_engine(save_path: &Path, seed: u64, new_career: bool) -> (ShiftEngine, u64) {
    let mut startup_notices = Vec::new();
    let (profile, pending, effective_seed) = if new_career {
        (AgentProfile::new(), vec![], seed)
    } else {
        match load_career(save_path) {
            Ok(Some(save)) => (save.profile, save.pending_consequences, save.seed),
            Ok(None) => (AgentProfile::new(), vec![], seed),
            Err(e) => {
                startup_notices.push(format!("Save load warning: {e}; started fresh career."));
                (AgentProfile::new(), vec![], seed)
            }
        }
    };

    let (queue, zabbix) = build_shift_queue(profile.rank, profile.shift_number, effective_seed, 6);
    let mut engine = ShiftEngine::new(profile, queue, zabbix, pending);
    engine.shift_notices.extend(startup_notices);
    (engine, effective_seed)
}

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

    let (engine, effective_seed) = build_startup_engine(&save_path, seed, new_career);
    run_tui_app(engine, save_path, effective_seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_save_records_warning_into_shift_notices() {
        let dir = std::env::temp_dir().join("sabanet_rpg_main_corrupt_notice");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let save_path = dir.join("save.json");
        std::fs::write(&save_path, "{corrupt json").unwrap();

        let (engine, eff_seed) = build_startup_engine(&save_path, 42, false);
        assert_eq!(eff_seed, 42);
        assert!(
            engine
                .shift_notices
                .iter()
                .any(|n| n.contains("Save load warning:"))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
