# Privacy

- **No network use.** The app makes no HTTP requests. The webview CSP is `default-src 'self'` with `connect-src ipc:` only; no remote scripts, fonts or images. Tauri capabilities grant only core IPC/events and native open/save dialogs (no shell, filesystem plugin or HTTP plugin).
- **No telemetry, accounts or API keys.** Tokenizer vocabularies are bundled.
- **What is stored** (OS app-data directory, e.g. `~/.local/share/dev.tokensieve.app`, `%APPDATA%\dev.tokensieve.app`):
  - `settings.json` — your preferences.
  - `history.json` — by default **statistics only** (token counts, mode, model, timestamps, source *name*). Source/optimized **text is stored only if you enable "Also store the text"**; this is enforced in the Rust backend, not just the UI. Stored text is **not encrypted**. History is capped at 500 entries; "Clear all" deletes the file; history can be disabled.
- **In memory only:** opened documents (up to 8) and images (up to 4) are held in memory until replaced or the app closes. No temp files are written by the app.
- **Clipboard:** read only when you press Paste; written only when you press Copy (or enable auto-copy).
- **Files:** the backend reads/writes the paths the UI passes to it (chosen via native dialogs or drag-and-drop). The strict CSP and absence of remote content limit what could invoke these commands; they are not sandboxed to a directory.
- Dependencies are not audited here; see the licence list in Settings and run `cargo tree` / `npm ls`.
