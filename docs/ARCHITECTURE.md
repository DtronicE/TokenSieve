# Architecture

```
crates/tokensieve-tokenizer   exact/approximate token counters (tiktoken-rs)
crates/tokensieve-core        optimization engine, constraints, retrieval (BM25), diff, bench harness — no Tauri
crates/tokensieve-document    TXT/MD/JSON/CSV/PDF loading, passage segmentation, search, question extraction
crates/tokensieve-image       inspect/crop/resize/convert, provider image-token formulas
crates/tokensieve-cli         `tokensieve` binary: optimize | count | compare | models | image | bench
src-tauri/                    desktop shell: commands/, services/storage.rs, state/
src/                          React + TypeScript UI (Vite, Tailwind)
benchmarks/cases/             15 benchmark inputs (also embedded in the app)
```

Dependency direction: `tokenizer ← core ← document ← cli / src-tauri`, `image ← cli / src-tauri`. Core never imports Tauri.

## Data flow
UI → `invoke` (`src/lib/api.ts`) → Tauri command (`src-tauri/src/commands/*`) → `spawn_blocking` → engine crate → serde JSON → UI. The UI re-implements nothing: counts, optimization, diff and extraction all come from Rust. Outside the desktop app the UI shows "run in the desktop app" errors rather than faking results.

## Commands
`list_models, count_tokens, optimize_text, read_text_file, write_text_file, load_document, doc_page, doc_full_text, doc_search, doc_extract, cancel_job, load_image, transform_image, save_image, history_*, get/save_settings, app_info, run_benchmarks`.

## Long jobs
Document loading and extraction run on blocking threads; extraction emits `job-progress` events. Cancellation (`cancel_job`) is checked between stages. **A PDF parse in progress cannot be interrupted** (pdf-extract is not cancellable); parser panics are caught and returned as errors.

## Pipeline types
`OptimizationRequest → OptimizationResult { optimized, report (CompressionReport), constraints (DetectedConstraint), protected (ProtectedSegment), removed (RemovedSegment), diff }`, with `OptimizationWarning` severities info/warning/error. See `crates/tokensieve-core/src/types.rs`.

## Extension points
New tokenizer: add a `Spec` in `tokensieve-tokenizer`. New content strategy: add a branch in `optimize()` and a module like `special.rs`. OCR: add an engine crate and a "text" mode in `tokensieve-image`/CLI (not present today).
