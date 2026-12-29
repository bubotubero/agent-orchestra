//! Persistent daemon configuration (`~/.agent-orchestra/config.toml`).

use orchestra_dsp::LayerMixerLevels;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonConfig {
    #[serde(default = "default_soundpack_id")]
    pub soundpack_id: String,
    #[serde(default = "default_root_midi")]
    pub root_midi: i32,
    #[serde(default = "default_true")]
    pub mist_enabled: bool,
    #[serde(default)]
    pub levels: LayerMixerLevels,
}

fn default_soundpack_id() -> String {
    "chamber-orchestra".to_string()
}

fn default_root_midi() -> i32 {
    60
}

fn default_true() -> bool {
    true
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            soundpack_id: default_soundpack_id(),
            root_midi: default_root_midi(),
            mist_enabled: true,
            levels: LayerMixerLevels::default(),
        }
    }
}

pub fn default_data_dir() -> Option<PathBuf> {
    if let Ok(dir) = env::var("ORCHESTRA_DATA_DIR")
        && !dir.trim().is_empty()
    {
        return Some(PathBuf::from(dir));
    }
    env::var("HOME")
        .or_else(|_| env::var("USERPROFILE"))
        .ok()
        .map(|h| PathBuf::from(h).join(".agent-orchestra"))
}

pub fn config_path() -> Option<PathBuf> {
    default_data_dir().map(|d| d.join("config.toml"))
}

pub fn load_config() -> DaemonConfig {
    let Some(path) = config_path() else {
        return DaemonConfig::default();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return DaemonConfig::default();
    };
    toml::from_str(&raw).unwrap_or_default()
}

pub fn save_config(cfg: &DaemonConfig) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(serialized) = toml::to_string_pretty(cfg) {
        let _ = fs::write(path, serialized);
    }
}
