# Compression

Pipeline (`tokensieve_core::optimize`): detect → (split paginated text) → extract constraints from the **original** → normalize → strategy → "never worse" guard → validate → estimate tokens → report.

Every removal or rewrite is recorded as a `RemovedSegment` (kind, original text, optional replacement, reason). Nothing is dropped silently.

## Content detection (`detect.rs`, heuristic)
JSON (parses), CSV (≥3 lines, ≥90% share one delimiter count), log (≥40% of lines carry a timestamp or level), source code (≥55% code-looking lines, no fences), Markdown, prompt (imperative cue or ≥2 modal words), otherwise prose. Misdetection is possible; `content_type_hint` overrides it.

## Modes
| | Safe | Balanced | Aggressive |
|---|---|---|---|
| Normalize whitespace / EOL / blank lines / repeated rules | ✔ | ✔ | ✔ |
| Exact duplicate paragraphs and sentences (≥4 words) | ✔ | ✔ | ✔ |
| Near-duplicate sentences (word-set Jaccard ≥ threshold, default 0.85) | | ✔ | ✔ |
| Verbose-phrase / politeness rewrites ("in order to"→"to", greetings, "please note that") | | ✔ | ✔ |
| Hedge and intensifier removal ("very", "basically"…) — **skipped inside constraint sentences** | | | ✔ |
| Bold/underline marker removal | | | ✔ |
| Prune low-relevance paragraphs when an objective is given | | None-scored | None + Low |
| Task/Constraints restructuring (kept only if it uses fewer tokens) | | | ✔ |

Aggressive always warns that nuance may be lost.

## Algorithms and their limits
- **Near-duplicates:** content-word sets with a light stemmer; candidates found with 4 min-hash buckets (approximate: can miss pairs). A pair is merged only if it has the **same numbers and the same negation words**, so "must" vs "must not" or "5 s" vs "9 s" are never merged. The later copy is removed, the first kept.
- **Rewrites:** fixed regex tables applied on text with URLs, paths, inline code and math masked. A rewrite is discarded if it changes any digit or negation word.
- **Relevance pruning:** lexical BM25 (`retrieval.rs`). Needs ≥6 prose paragraphs; if the objective matches nothing, nothing is pruned. Code blocks and tables are never removed. Neighbours of high-relevance paragraphs are kept in Balanced. This is keyword matching, not understanding.
- **Prose blocks:** fenced code (including unterminated), tables, headings and rules are never rewritten.
- **Code input:** only line endings and trailing blank lines at end of file change.
- **JSON:** compacted with `serde_json` (key order and arbitrary-precision numbers preserved), round-trip verified. Aggressive additionally removes `null` members and converts arrays of ≥3 uniform flat objects to `{columns, rows}` (verified by re-expansion); both produce warnings. Duplicate keys in the input collapse to the last one (a `serde_json` property).
- **CSV:** trailing whitespace and blank lines removed; Aggressive drops exact duplicate rows (warns). Files containing quotes are left alone except line endings.
- **Logs:** identical consecutive lines (≥3) → `line [×N]`; Balanced+ collapses runs differing only in numbers/timestamps/ids (the differing values are not kept; warns). Lines with error/panic/trace/stack-frame markers are never collapsed or dropped. Aggressive drops DEBUG/TRACE (or, with an objective, lines unrelated to it), with a warning.
- **Pasted PDF text:** form-feed separated pages with ≥3 pages get repeated header/footer and page-number lines removed (lines repeated on ≥40% of pages in the first/last 3 lines; digits are masked only in explicit "page N [of M]" markers).
- **Never-worse guard:** if the result has more tokens than the input, the original is returned with a notice.

## Constraint detection (`constraints.rs`)
Pattern matching, not language understanding. Sentence cues: prohibitions (must not, do not, does not, never, cannot…), requirements (must, always, required, shall…), exclusivity (only, exactly…), quantity (at least, at most, greater than…), recommendations (should…), ordering (before/after — kept only with a number or technology term). Entities: versions, number+unit, dates, hardware models, technology names, URLs, inline code, paths. Each has a confidence; low-confidence cues (< 0.7) are flagged **ambiguous**.

Validation against the output:
- **verbatim** — exact (case/whitespace-normalized) sentence found;
- **heuristic** — reworded: some output sentence of the *same polarity* contains ≥80% of the key words. This is lexical overlap, **not** a semantic check, and the report says so;
- **missing** — warned as an error unless the text sits inside a recorded removal.

Also checked: every code block, table, URL, path, inline code span, math span and distinct number must appear in the output, or be inside a recorded removal; otherwise an **error** warning is raised ("unexplained loss"). Possible conflicting requirements (same content, opposite polarity) are flagged; only the first 1,500 requirement sentences are compared.

## Performance bounds (to avoid quadratic blow-ups)
Whole-output substring validation only for outputs ≤200 KB; ≤500 candidate sentences per word in overlap checks; ≤3,000 removed segments scanned when explaining a loss. Measured numbers are in BENCHMARKS.md.

## Known limitations
No semantic evaluation of meaning preservation. English-centric rules and stopwords (other languages are preserved but compress less). Heuristic detection can miss or mis-flag requirements. No Word/PowerPoint/HTML support.
