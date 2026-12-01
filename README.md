# TokenSieve

**Keep the meaning. Cut the tokens.** A local-first desktop app and CLI that shrinks prompts, documents, logs, JSON/CSV and images *before* you send them to an AI model — with a visible report of everything that changed. No account, no API key, no network.

> Status: **MVP, not production-hardened.** Engine, CLI, UI and desktop backend are built and tested on Linux. Windows/macOS builds and installers have **not** been produced or tested. See [Known limitations](#known-limitations).

![Optimizer](docs/screenshots/optimizer.png)

## What it does
- **Optimizer** — paste text or open a file; choose a model/tokenizer and a strategy (Safe / Balanced / Aggressive); see original vs optimized, a word-level diff, token counts, and a report listing every removed or rewritten segment, detected constraints and warnings.
- **Constraint-aware** — detects requirements ("must", "do not", limits, versions, paths, URLs…) and checks each survives in the output (verbatim, or reworded with a heuristic check). Code blocks, tables, URLs, paths and numbers are protected; losses are flagged as errors.
- **Documents** — PDF/TXT/MD/JSON/CSV; strips repeated headers/footers/page numbers; page selection; search; ask a question and get only the relevant passages (lexical BM25) with page references, scores, and an inspectable list of everything omitted.
- **Images** — inspect, crop (drag a region), resize (aspect ratio kept), convert PNG/JPEG/WebP, quality; per-provider image-token estimates from published formulas. **No OCR yet.**
- **History** (statistics only by default), **Settings** (dark/light/system), **Benchmarks** (runs the bundled corpus).
- **CLI** sharing the same engine.

## Honest numbers
- Token counts are **exact only for OpenAI vocabularies** (o200k, cl100k). Claude, Gemini, Llama, Qwen, DeepSeek use proxies and are labelled approximate. → [docs/TOKEN_ESTIMATION.md](docs/TOKEN_ESTIMATION.md)
- A high reduction is not evidence of preserved meaning. Meaning is **not** evaluated; constraint checks are lexical heuristics. → [docs/COMPRESSION.md](docs/COMPRESSION.md), [docs/BENCHMARKS.md](docs/BENCHMARKS.md)
- Short or already-tight inputs often shrink 0%; the engine never returns something longer than the input. On a small document, question-focused extraction can be *larger* than the source — the app warns when so.

## Install / run from source
Requirements: Rust ≥ 1.92, Node 20+, and your platform's Tauri prerequisites (Linux: `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev patchelf`; Windows: WebView2 + MSVC build tools; macOS: Xcode CLT).
```bash
npm install
npm run tauri dev          # desktop app with hot reload
npm run tauri build        # installers (see below)
cargo run --release -p tokensieve-cli -- optimize examples/verbose_prompt.txt --mode balanced
```
CLI: `optimize <file|-> [--mode safe|balanced|aggressive] [--model id] [--question "…"] [--json] [-o out]`, `count`, `compare`, `models`, `image`, `bench`. PDFs work with `--question`.

## Build installers
`npm run tauri build` produces `.deb`/`.rpm`/AppImage (Linux), `.msi`/NSIS (Windows), `.app`/`.dmg` (macOS) under `target/release/bundle/`. **Only the Linux debug binary has been run so far.** Signing: Windows needs a code-signing certificate (else SmartScreen warns); macOS needs an Apple Developer ID and notarization (else Gatekeeper blocks it). `.github/workflows/release.yml` builds all three on tag push but has **not been run**.

## Tests
```bash
cargo test                      # engine + CLI crates
cargo test -p tokensieve-app    # desktop backend (needs GUI libs)
npm test && npm run typecheck   # frontend
```
Shortcuts: Ctrl/Cmd+Enter optimize · Ctrl/Cmd+Shift+C copy · Esc closes dialogs.

## Privacy
No network requests, no telemetry; everything runs locally; history stores statistics only unless you opt in. → [docs/PRIVACY.md](docs/PRIVACY.md)

## Supported formats
Text: TXT, MD, JSON, CSV/TSV, logs, source files. Documents: PDF (text-based; scanned PDFs need OCR, which is absent). Images: PNG, JPEG, WebP, GIF, BMP.

## Known limitations
- No OCR; PDF text has no layout analysis (tables/columns may be flattened).
- Cancelling cannot interrupt a PDF parse already running.
- Constraint detection is heuristic and English-centric; may miss or mis-flag requirements.
- Conflict detection examines the first 1,500 requirement sentences only.
- Large-input speed: ~10 s for 4.5 MB in Balanced (release build); debug builds are much slower.
- Windows/macOS unverified; installers unverified; CI workflows unrun.
- Native drag-and-drop and live clipboard paths were not exercised in automated testing.

## Docs
[Architecture](docs/ARCHITECTURE.md) · [Compression](docs/COMPRESSION.md) · [Token estimation](docs/TOKEN_ESTIMATION.md) · [Privacy](docs/PRIVACY.md) · [Benchmarks](docs/BENCHMARKS.md) · [Roadmap](docs/ROADMAP.md) · [Contributing](CONTRIBUTING.md) · MIT [License](LICENSE)
