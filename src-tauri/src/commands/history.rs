use super::blocking;
use crate::services::storage::{self, HistoryEntry, MAX_HISTORY};
use crate::state::{lock, AppState};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

#[tauri::command]
pub async fn history_list(state: State<'_, AppState>) -> Result<Vec<HistoryEntry>, String> {
    let dir = state.data_dir.clone();
    blocking(move || {
        let mut h = storage::load_history(&dir);
        h.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        Ok(h)
    })
    .await
}

/// Privacy is enforced here, not in the UI: text is only persisted when the user enabled it.
#[tauri::command]
pub async fn history_add(state: State<'_, AppState>, mut entry: HistoryEntry, original: String, optimized: String) -> Result<Option<HistoryEntry>, String> {
    let (enabled, store_content) = {
        let s = lock(&state.settings);
        (s.history_enabled, s.history_store_content)
    };
    if !enabled {
        return Ok(None);
    }
    entry.id = state.next_id("h");
    entry.timestamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    (entry.original_text, entry.optimized_text) = if store_content { (Some(original), Some(optimized)) } else { (None, None) };
    let dir = state.data_dir.clone();
    let e = entry.clone();
    blocking(move || {
        let mut h = storage::load_history(&dir);
        // ids restart each launch; make them unique across sessions using the timestamp
        let mut e = e;
        e.id = format!("{}-{}", e.timestamp, e.id);
        h.push(e);
        if h.len() > MAX_HISTORY {
            let excess = h.len() - MAX_HISTORY;
            h.drain(0..excess);
        }
        storage::save_history(&dir, &h)
    })
    .await?;
    entry.id = format!("{}-{}", entry.timestamp, entry.id);
    Ok(Some(entry))
}

#[tauri::command]
pub async fn history_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let dir = state.data_dir.clone();
    blocking(move || {
        let mut h = storage::load_history(&dir);
        h.retain(|e| e.id != id);
        storage::save_history(&dir, &h)
    })
    .await
}

#[tauri::command]
pub async fn history_clear(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state.data_dir.clone();
    blocking(move || storage::clear_history(&dir)).await
}
