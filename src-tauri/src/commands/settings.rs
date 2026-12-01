use crate::services::storage::{self, Settings};
use crate::state::{lock, AppState};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct AppInfo {
    pub version: String,
    pub engine: String,
    pub os: String,
    pub data_dir: String,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    lock(&state.settings).clone()
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, mut settings: Settings) -> Result<(), String> {
    settings.max_file_mb = settings.max_file_mb.clamp(1, 500);
    settings.image_quality = settings.image_quality.clamp(1, 100);
    settings.context_before = settings.context_before.min(5);
    settings.context_after = settings.context_after.min(5);
    storage::save_settings(&state.data_dir, &settings)?;
    *lock(&state.settings) = settings;
    Ok(())
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        engine: format!("tokensieve-core {}", env!("CARGO_PKG_VERSION")),
        os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        data_dir: state.data_dir.display().to_string(),
    }
}
