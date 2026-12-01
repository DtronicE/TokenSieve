//! TokenSieve desktop shell. All optimization logic lives in the `tokensieve-*` crates; this
//! crate only wires them to the UI and manages local state (settings, history, open files).

mod commands;
mod services;
mod state;

use tauri::Manager;

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with_writer(std::io::stderr)
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir().map_err(|e| format!("cannot resolve app data dir: {e}"))?;
            std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
            tracing::info!(data_dir = %dir.display(), "starting TokenSieve (no network access is used)");
            app.manage(state::AppState::new(dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::text::list_models,
            commands::text::count_tokens,
            commands::text::optimize_text,
            commands::text::read_text_file,
            commands::text::write_text_file,
            commands::docs::load_document,
            commands::docs::doc_page,
            commands::docs::doc_full_text,
            commands::docs::doc_search,
            commands::docs::doc_extract,
            commands::docs::cancel_job,
            commands::images::load_image,
            commands::images::transform_image,
            commands::images::save_image,
            commands::history::history_list,
            commands::history::history_add,
            commands::history::history_delete,
            commands::history::history_clear,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::app_info,
            commands::bench::run_benchmarks,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TokenSieve");
}
