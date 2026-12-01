# Contributing to TokenSieve

## Setup
- Rust **1.92 or newer** (the Tauri `wry` dependency requires it) and Node.js 20+.
- Linux desktop builds also need: `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev patchelf`.
- Windows needs the WebView2 runtime and MSVC build tools; macOS needs Xcode command line tools.

## Test
```bash
cargo test                      # engine crates (default members, no GUI libraries needed)
cargo test -p tokensieve-app    # desktop backend (needs the Linux libs above)
npm install && npm test         # frontend (vitest, Tauri bridge is mocked)
npm run typecheck
cargo run --release -p tokensieve-cli -- bench   # benchmark corpus
```

## Rules of the project
1. **Never silently drop information.** Every removal or rewrite must be recorded as a `RemovedSegment`.
2. **Never claim more than is verified.** Exact tokenizer counts only for implemented vocabularies; constraint validation is labelled heuristic.
3. Code blocks, tables, URLs, paths, numbers and negations must survive every mode. Add a regression test with any change that touches compression.
4. The engine (`crates/tokensieve-core`) must not depend on Tauri or the network.
5. No `unwrap()` on user-controlled data paths. No telemetry, ever.
6. Keep `docs/` in sync with behaviour.

Run `cargo run -p tokensieve-core --release --example profile -- big.txt` to see stage timings when touching performance-sensitive code.
