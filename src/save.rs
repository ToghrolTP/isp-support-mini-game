use crate::sim::models::{AgentProfile, DelayedConsequence};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFile {
    pub schema_version: u32,
    pub seed: u64,
    pub profile: AgentProfile,
    pub pending_consequences: Vec<DelayedConsequence>,
}

#[derive(Debug, Error)]
pub enum SaveError {
    #[error("I/O error accessing save file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Corrupt or unsupported save file (backed up to .bak): {0}")]
    CorruptOrUnsupported(String),
}

pub fn default_save_path() -> PathBuf {
    resolve_save_path(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

fn resolve_save_path(xdg_data_home: Option<OsString>, home: Option<OsString>) -> PathBuf {
    let base = xdg_data_home
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            home.filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".local").join("share"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("sabanet-1524-rpg").join("save.json")
}

pub fn save_career(path: &Path, data: &SaveFile) -> Result<(), SaveError> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| SaveError::CorruptOrUnsupported(e.to_string()))?;
    std::fs::write(path, json)?;
    Ok(())
}

pub fn load_career(path: &Path) -> Result<Option<SaveFile>, SaveError> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path)?;
    match serde_json::from_str::<SaveFile>(&raw) {
        Ok(save) if save.schema_version == CURRENT_SCHEMA_VERSION => Ok(Some(save)),
        Ok(save) => {
            backup_corrupt(path)?;
            Err(SaveError::CorruptOrUnsupported(format!(
                "Expected schema v{}, found v{}",
                CURRENT_SCHEMA_VERSION, save.schema_version
            )))
        }
        Err(e) => {
            backup_corrupt(path)?;
            Err(SaveError::CorruptOrUnsupported(e.to_string()))
        }
    }
}

fn backup_corrupt(path: &Path) -> Result<(), SaveError> {
    let mut bak = path.as_os_str().to_os_string();
    bak.push(".bak");
    let bak_path = PathBuf::from(bak);
    if path.exists() {
        std::fs::rename(path, bak_path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::models::{AgentProfile, DelayedConsequence, DelayedConsequenceKind};

    #[test]
    fn save_and_load_roundtrip_preserves_profile_and_consequences() {
        let dir = std::env::temp_dir().join("sabanet_rpg_save_test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("nested").join("career.json");

        let mut profile = AgentProfile::new();
        profile.xp = 240;
        let data = SaveFile {
            schema_version: CURRENT_SCHEMA_VERSION,
            seed: 99,
            profile,
            pending_consequences: vec![DelayedConsequence {
                trigger_on_shift: 3,
                kind: DelayedConsequenceKind::FastPathCallback,
                subscriber_name: "Peyman".into(),
                summary: "Callback pending".into(),
                qa_delta: -15,
                credibility_delta: 0,
                nerves_delta: -10,
            }],
        };

        save_career(&path, &data).unwrap();
        let loaded = load_career(&path).unwrap().unwrap();
        assert_eq!(loaded, data);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_save_creates_bak_and_returns_error() {
        let dir = std::env::temp_dir().join("sabanet_rpg_corrupt_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("career.json");
        std::fs::write(&path, "{not valid json").unwrap();

        let err = load_career(&path).unwrap_err();
        assert!(matches!(err, SaveError::CorruptOrUnsupported(_)));
        assert!(!path.exists());
        assert!(dir.join("career.json.bak").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_save_returns_none() {
        let dir = std::env::temp_dir().join("sabanet_rpg_missing_test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("career.json");

        assert_eq!(load_career(&path).unwrap(), None);
    }

    #[test]
    fn unsupported_schema_version_creates_bak_and_returns_error() {
        let dir = std::env::temp_dir().join("sabanet_rpg_version_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("career.json");

        let future = SaveFile {
            schema_version: CURRENT_SCHEMA_VERSION + 1,
            seed: 7,
            profile: AgentProfile::new(),
            pending_consequences: vec![],
        };
        save_career(&path, &future).unwrap();

        let err = load_career(&path).unwrap_err();
        assert!(matches!(err, SaveError::CorruptOrUnsupported(_)));
        assert!(!path.exists());
        assert!(dir.join("career.json.bak").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_save_path_handles_xdg_home_and_empty_strings() {
        assert_eq!(
            resolve_save_path(
                Some(OsString::from("/tmp/xdg-data")),
                Some(OsString::from("/home/user"))
            ),
            PathBuf::from("/tmp/xdg-data/sabanet-1524-rpg/save.json")
        );
        assert_eq!(
            resolve_save_path(Some(OsString::from("")), Some(OsString::from("/home/user"))),
            PathBuf::from("/home/user/.local/share/sabanet-1524-rpg/save.json")
        );
        assert_eq!(
            resolve_save_path(None, Some(OsString::from("/home/user"))),
            PathBuf::from("/home/user/.local/share/sabanet-1524-rpg/save.json")
        );
        assert_eq!(
            resolve_save_path(Some(OsString::from("")), Some(OsString::from(""))),
            PathBuf::from("./sabanet-1524-rpg/save.json")
        );
        assert_eq!(
            resolve_save_path(None, None),
            PathBuf::from("./sabanet-1524-rpg/save.json")
        );
    }

    #[test]
    fn default_save_path_ends_with_expected_suffix() {
        let path = default_save_path();
        assert!(path.ends_with(Path::new("sabanet-1524-rpg").join("save.json")));
    }
}
