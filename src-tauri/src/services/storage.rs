//! Local persistence: settings.json and history.json inside the OS app-data directory.
//! Nothing is written elsewhere, and nothing is ever sent over a network.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub default_mode: String,
    pub default_model: String,
    pub auto_copy: bool,
    pub history_enabled: bool,
    pub history_store_content: bool,
    pub max_file_mb: u64,
    pub pdf_strip_boilerplate: bool,
    pub context_before: usize,
    pub context_after: usize,
    pub image_quality: u8,
    pub image_format: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            default_mode: "balanced".into(),
            default_model: tokensieve_core::tokenizer::DEFAULT_MODEL.into(),
            auto_copy: false,
            history_enabled: true,
            history_store_content: false, // privacy first: statistics only
            max_file_mb: 50,
            pdf_strip_boilerplate: true,
            context_before: 1,
            context_after: 1,
            image_quality: 85,
            image_format: "same_as_input".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub timestamp: u64,
    pub source: String,
    pub mode: String,
    pub model_id: String,
    pub content_type: String,
    pub original_tokens: usize,
    pub optimized_tokens: usize,
    pub reduction_percent: f64,
    pub accuracy: String,
    pub constraints_total: usize,
    pub constraints_preserved: usize,
    pub warnings: usize,
    #[serde(default)]
    pub original_text: Option<String>,
    #[serde(default)]
    pub optimized_text: Option<String>,
}

pub const MAX_HISTORY: usize = 500;

fn settings_path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}
fn history_path(dir: &Path) -> PathBuf {
    dir.join("history.json")
}

/// Write atomically (temp file + rename) so a crash never leaves a half-written file.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    f.write_all(bytes).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    f.sync_all().ok();
    fs::rename(&tmp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}

pub fn load_settings(dir: &Path) -> Settings {
    match fs::read_to_string(settings_path(dir)) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
            tracing::warn!(error = %e, "settings.json is invalid; using defaults");
            Settings::default()
        }),
        Err(_) => Settings::default(),
    }
}

pub fn save_settings(dir: &Path, s: &Settings) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?;
    write_atomic(&settings_path(dir), &json)
}

pub fn load_history(dir: &Path) -> Vec<HistoryEntry> {
    match fs::read_to_string(history_path(dir)) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
            tracing::warn!(error = %e, "history.json is invalid; starting empty");
            Vec::new()
        }),
        Err(_) => Vec::new(),
    }
}

pub fn save_history(dir: &Path, h: &[HistoryEntry]) -> Result<(), String> {
    let json = serde_json::to_vec(h).map_err(|e| e.to_string())?;
    write_atomic(&history_path(dir), &json)
}

/// Permanently remove the history file.
pub fn clear_history(dir: &Path) -> Result<(), String> {
    match fs::remove_file(history_path(dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("cannot delete history: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tokensieve-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn defaults_are_private() {
        let s = Settings::default();
        assert!(!s.history_store_content && !s.auto_copy);
    }

    #[test]
    fn settings_roundtrip_and_corrupt_file_falls_back() {
        let d = tmp("settings");
        let s = Settings { theme: "light".into(), ..Settings::default() };
        save_settings(&d, &s).unwrap();
        assert_eq!(load_settings(&d).theme, "light");
        fs::write(settings_path(&d), "{not json").unwrap();
        assert_eq!(load_settings(&d).theme, "dark");
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn history_clear_deletes_the_file() {
        let d = tmp("history");
        save_history(&d, &[]).unwrap();
        assert!(history_path(&d).exists());
        clear_history(&d).unwrap();
        assert!(!history_path(&d).exists());
        clear_history(&d).unwrap(); // idempotent
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn partial_settings_file_gets_defaults_for_missing_keys() {
        let d = tmp("partial");
        fs::write(settings_path(&d), r#"{"theme":"system"}"#).unwrap();
        let s = load_settings(&d);
        assert_eq!(s.theme, "system");
        assert_eq!(s.max_file_mb, 50);
        fs::remove_dir_all(&d).ok();
    }
}
