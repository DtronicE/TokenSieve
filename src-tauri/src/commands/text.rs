use super::{blocking, err};
use crate::state::{lock, AppState};
use serde::Serialize;
use tauri::State;
use tokensieve_core::tokenizer::{self, ModelInfo, TokenEstimate};
use tokensieve_core::{OptimizationRequest, OptimizationResult};

#[derive(Serialize)]
pub struct FileText {
    pub name: String,
    pub text: String,
    pub bytes: u64,
}

#[tauri::command]
pub fn list_models() -> Vec<ModelInfo> {
    tokenizer::models()
}

#[tauri::command]
pub async fn count_tokens(text: String, model_id: String) -> Result<TokenEstimate, String> {
    blocking(move || Ok(tokenizer::estimate(&model_id, &text))).await
}

#[tauri::command]
pub async fn optimize_text(state: State<'_, AppState>, mut request: OptimizationRequest) -> Result<OptimizationResult, String> {
    let max_mb = lock(&state.settings).max_file_mb;
    request.max_input_bytes = (max_mb as usize).saturating_mul(1024 * 1024);
    tracing::info!(mode = ?request.mode, model = %request.model_id, bytes = request.text.len(), "optimize");
    blocking(move || tokensieve_core::optimize(&request).map_err(err)).await
}

#[tauri::command]
pub async fn read_text_file(state: State<'_, AppState>, path: String) -> Result<FileText, String> {
    let max = lock(&state.settings).max_file_mb * 1024 * 1024;
    blocking(move || {
        let p = std::path::Path::new(&path);
        let meta = std::fs::metadata(p).map_err(|e| format!("cannot open {path}: {e}"))?;
        if !meta.is_file() {
            return Err(format!("{path} is not a file"));
        }
        if meta.len() > max {
            return Err(format!("{path} is {} bytes, above the {} MB limit set in Settings", meta.len(), max / 1024 / 1024));
        }
        let bytes = std::fs::read(p).map_err(|e| format!("cannot read {path}: {e}"))?;
        let text = String::from_utf8(bytes).map_err(|_| format!("{path} is not valid UTF-8 text (binary files are not supported here)"))?;
        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.clone());
        Ok(FileText { name, text: text.trim_start_matches('\u{feff}').to_string(), bytes: meta.len() })
    })
    .await
}

#[tauri::command]
pub async fn write_text_file(path: String, content: String) -> Result<(), String> {
    blocking(move || std::fs::write(&path, content).map_err(|e| format!("cannot write {path}: {e}"))).await
}
