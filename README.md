# TokenSieve

**Keep the meaning. Cut the tokens.**

TokenSieve is a local-first desktop application and CLI that reduces the token size of prompts, documents, logs, JSON/CSV files, and images before you send them to an AI model — while showing you exactly what changed.

![TokenSieve Optimizer](docs/screenshots/optimizer.png)

No account. No API key. No cloud processing. Your content stays on your machine.

**Status: Early MVP — Windows v0.1.0 released.** The engine, CLI, UI, and desktop backend have been built and tested. Windows x64 installers are available. Linux and macOS release builds still need verification.

## Download TokenSieve

**Latest release: [TokenSieve v0.1.0](https://github.com/DtronicE/TokenSieve/releases/tag/v0.1.0)**

Windows users can download either installer:

| Installer | Description |
|---|---|
| [Windows Setup (.exe)](https://github.com/DtronicE/TokenSieve/releases/download/v0.1.0/TokenSieve_0.1.0_x64-setup.exe) | Standard Windows installer |
| [Windows Installer (.msi)](https://github.com/DtronicE/TokenSieve/releases/download/v0.1.0/TokenSieve_0.1.0_x64_en-US.msi) | Windows Installer package |

Windows x64 installation has been tested successfully.

> This is an early MVP. Review optimization results before using them in critical workflows.

## What it does

- **Optimizer** — Paste text or open a file; choose a model/tokenizer and optimization strategy (Safe, Balanced, or Aggressive). Compare original and optimized text, inspect word-level differences, token counts, and a report of removed or rewritten content.
- **Constraint-aware optimization** — Detects requirements such as "must", "do not", limits, versions, paths, and URLs. Checks whether detected constraints survive optimization. Code blocks, tables, URLs, paths, and numbers are protected where possible.
- **Documents** — Supports PDF, TXT, MD, JSON, and CSV. Removes repeated headers, footers, and page numbers. Supports page selection, search, and question-focused passage extraction using lexical BM25, with page references and an omission report.
- **Images** — Inspect, crop, resize, and convert PNG, JPEG, and WebP images. Includes per-provider image-token estimates based on published formulas. No OCR yet.
- **History** — Review optimization statistics.
- **Settings** — Dark, light, and system themes.
- **Benchmarks** — Run the bundled benchmark corpus.
- **CLI** — Use the same optimization engine from your terminal.

## Honest numbers and limitations

TokenSieve aims to reduce input size without silently hiding what it changes.

However:

- Token counts are exact only for OpenAI vocabularies (`o200k_base` and `cl100k_base`). Claude, Gemini, Llama, Qwen, and DeepSeek use approximate proxies.
- A high reduction percentage does not prove that meaning has been preserved. Meaning is not independently evaluated.
- Constraint checks are heuristic and may miss or misclassify requirements.
- Short or already concise inputs may produce 0% reduction.
- The engine does not return optimized text longer than its input. Question-focused extraction can be larger than the original document; the application warns when this happens.

More technical details:
- [Token estimation](docs/TOKEN_ESTIMATION.md)
- [Compression methodology](docs/COMPRESSION.md)
- [Benchmark results](docs/BENCHMARKS.md)

## Install and run from source

### Requirements

- Rust 1.92 or later
- Node.js 20 or later
- Platform-specific Tauri prerequisites:
  - Linux: `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev patchelf`
  - Windows: WebView2 and MSVC Build Tools
  - macOS: Xcode Command Line Tools

### Run the desktop application

```bash
npm install
npm run tauri dev
```

### Build installers

```bash
npm run tauri build
```

Installers are generated under:

```text
target/release/bundle/
```

### Run the CLI

```bash
cargo run --release -p tokensieve-cli -- optimize examples/verbose_prompt.txt --mode balanced
```

CLI commands include:

- `optimize` — Optimize a file or standard input.
- `count` — Count tokens.
- `compare` — Compare optimization strategies.
- `models` — List supported models.
- `image` — Inspect and estimate image token costs.
- `bench` — Run benchmarks.

Example:

```bash
cargo run --release -p tokensieve-cli -- optimize prompt.txt --mode balanced
```

Additional options:

```text
optimize <file|-> [--mode safe|balanced|aggressive] [--model id] [--question "..."] [--json] [-o out]
```

PDFs can be processed with `--question`.

## Platform support

| Platform | Status |
|---|---|
| Windows x64 | v0.1.0 installers built and installation tested |
| Linux | Development and testing performed; release installer verification pending |
| macOS | Build and installer verification pending |

Windows installers are not currently code-signed. Windows SmartScreen may display a warning. macOS distribution will require code signing and notarization.

## Tests

Run the test suites from the project root:

```bash
cargo test
cargo test -p tokensieve-app
npm test
npm run typecheck
```

The desktop backend test may require platform GUI dependencies.

Keyboard shortcuts:

- `Ctrl/Cmd + Enter` — Optimize
- `Ctrl/Cmd + Shift + C` — Copy
- `Esc` — Close dialogs

## Privacy

TokenSieve is designed to work locally.

- No account required.
- No API key required.
- No cloud processing required for core functionality.
- No telemetry.
- History stores statistics only by default.

Read the [Privacy documentation](docs/PRIVACY.md).

## Supported formats

| Category | Formats |
|---|---|
| Text | TXT, MD, JSON, CSV, TSV, logs, source files |
| Documents | PDF (text-based) |
| Images | PNG, JPEG, WebP, GIF, BMP |

Scanned PDFs require OCR, which is not currently supported.

## Known limitations

- No OCR support.
- PDF text extraction does not preserve complex layout; tables and columns may be flattened.
- Cancelling cannot interrupt a PDF parse already running.
- Constraint detection is heuristic and English-centric.
- Conflict detection examines only the first 1,500 requirement sentences.
- Large-input processing can take several seconds. A 4.5 MB input took approximately 10 seconds in Balanced mode in a release build.
- Native drag-and-drop and live clipboard paths have not been fully exercised in automated testing.
- Linux and macOS release installers still require verification.

## Contributing

Contributions, bug reports, feature requests, and testing feedback are welcome.

- [Report a bug](https://github.com/DtronicE/TokenSieve/issues)
- [Request a feature](https://github.com/DtronicE/TokenSieve/issues)
- [Join discussions](https://github.com/DtronicE/TokenSieve/discussions)
- [Contributing guidelines](CONTRIBUTING.md)

If you find TokenSieve useful, consider giving the repository a star and sharing it with other developers.

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Compression methodology](docs/COMPRESSION.md)
- [Token estimation](docs/TOKEN_ESTIMATION.md)
- [Privacy](docs/PRIVACY.md)
- [Benchmarks](docs/BENCHMARKS.md)
- [Roadmap](docs/ROADMAP.md)
- [Contributing](CONTRIBUTING.md)
- [MIT License](LICENSE)

---

**TokenSieve — Keep the meaning. Cut the tokens.**

[GitHub Repository](https://github.com/DtronicE/TokenSieve) · [Download Latest Release](https://github.com/DtronicE/TokenSieve/releases/latest)