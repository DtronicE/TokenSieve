use super::{blocking, err};
use crate::state::{lock, AppState};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tokensieve_core::RemovedSegment;
use tokensieve_document::{self as docs, ExtractOptions, Extraction, LoadOptions, SearchHit};

#[derive(Serialize)]
pub struct DocSummary {
    pub id: String,
    pub name: String,
    pub kind: docs::DocKind,
    pub page_count: usize,
    pub bytes: usize,
    pub warnings: Vec<String>,
    pub removed_boilerplate: Vec<RemovedSegment>,
    pub total_chars: usize,
}

fn get_doc(state: &AppState, id: &str) -> Result<Arc<docs::Document>, String> {
    lock(&state.docs).get(id).cloned().ok_or_else(|| "that document is no longer open; please open it again".to_string())
}

#[tauri::command]
pub async fn load_document(state: State<'_, AppState>, path: String) -> Result<DocSummary, String> {
    let (max_mb, strip) = {
        let s = lock(&state.settings);
        (s.max_file_mb, s.pdf_strip_boilerplate)
    };
    state.cancel.store(false, Ordering::Relaxed);
    let cancel = state.cancel.clone();
    tracing::info!(%path, "loading document");
    let doc = blocking(move || docs::load_path(std::path::Path::new(&path), &LoadOptions { max_bytes: max_mb * 1024 * 1024, strip_boilerplate: strip }, &cancel).map_err(err)).await?;
    let id = state.next_id("doc");
    let summary = DocSummary {
        id: id.clone(),
        name: doc.name.clone(),
        kind: doc.kind,
        page_count: doc.pages.len(),
        bytes: doc.bytes,
        warnings: doc.warnings.clone(),
        removed_boilerplate: doc.removed_boilerplate.clone(),
        total_chars: doc.pages.iter().map(|p| p.text.chars().count()).sum(),
    };
    let mut docs_map = lock(&state.docs);
    if docs_map.len() >= 8 {
        docs_map.clear(); // bound memory: keep only recently opened documents
    }
    docs_map.insert(id, Arc::new(doc));
    Ok(summary)
}

#[tauri::command]
pub fn doc_page(state: State<'_, AppState>, id: String, page: u32) -> Result<String, String> {
    let d = get_doc(&state, &id)?;
    d.pages.iter().find(|p| p.number == page).map(|p| p.text.clone()).ok_or_else(|| format!("page {page} does not exist"))
}

#[tauri::command]
pub fn doc_full_text(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let d = get_doc(&state, &id)?;
    Ok(d.pages.iter().map(|p| format!("[Page {}]\n{}", p.number, p.text.trim())).collect::<Vec<_>>().join("\n\n"))
}

#[tauri::command]
pub fn doc_search(state: State<'_, AppState>, id: String, query: String) -> Result<Vec<SearchHit>, String> {
    let d = get_doc(&state, &id)?;
    Ok(docs::search(&d, &query, 200))
}

#[tauri::command]
pub async fn doc_extract(app: AppHandle, state: State<'_, AppState>, id: String, options: ExtractOptions) -> Result<Extraction, String> {
    let d = get_doc(&state, &id)?;
    state.cancel.store(false, Ordering::Relaxed);
    let cancel = state.cancel.clone();
    blocking(move || {
        let progress = |p: f32| {
            let _ = app.emit("job-progress", p);
        };
        docs::extract(&d, &options, &progress, &cancel).map_err(err)
    })
    .await
}

#[tauri::command]
pub fn cancel_job(state: State<'_, AppState>) {
    state.cancel.store(true, Ordering::Relaxed);
}
