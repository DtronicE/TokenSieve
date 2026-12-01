use crate::services::storage::Settings;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tokensieve_document::Document;

pub struct ImageSession {
    pub name: String,
    pub original: Vec<u8>,
    pub last_output: Option<(Vec<u8>, String)>,
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub settings: Mutex<Settings>,
    pub docs: Mutex<HashMap<String, Arc<Document>>>,
    pub images: Mutex<HashMap<String, ImageSession>>,
    pub cancel: Arc<AtomicBool>,
    counter: AtomicU64,
}

/// A poisoned lock means a command panicked while holding it; the data is still usable.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        let settings = crate::services::storage::load_settings(&data_dir);
        Self { data_dir, settings: Mutex::new(settings), docs: Mutex::new(HashMap::new()), images: Mutex::new(HashMap::new()), cancel: Arc::new(AtomicBool::new(false)), counter: AtomicU64::new(1) }
    }

    pub fn next_id(&self, prefix: &str) -> String {
        format!("{prefix}-{}", self.counter.fetch_add(1, Ordering::Relaxed))
    }
}
