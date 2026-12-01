pub mod bench;
pub mod docs;
pub mod history;
pub mod images;
pub mod settings;
pub mod text;

/// Commands return `Result<T, String>` so the UI can show the message verbatim.
pub fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub async fn blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| format!("background task failed: {e}"))?
}
