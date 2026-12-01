import type { OptimizationResult } from "./types";

const est = (tokens: number) => ({ model_id: "openai-o200k", model_name: "OpenAI GPT-4o / o-series (o200k_base)", tokens, chars: tokens * 4, words: tokens, accuracy: "exact" as const, method: "Exact: bundled vocabulary." });

export const RESULT: OptimizationResult = {
  optimized: "Write a Rust program. Do not use unsafe.",
  report: {
    original: est(100), optimized: est(40), reduction_tokens: 60, reduction_percent: 60.0,
    changes: [{ kind: "ExactDuplicate", count: 2, description: "Exact duplicate sentence" }, { kind: "Preserved", count: 3, description: "of 3 detected constraint(s) preserved" }],
    warnings: [{ severity: "error", message: "Constraint not found in output: \"Use TCP\"" }, { severity: "warning", message: "2 ambiguous requirement(s)." }, { severity: "info", message: "Token counts are exact." }],
    preservation: { constraints_total: 3, constraints_verbatim: 2, constraints_heuristic: 0, constraints_missing: 1, code_blocks_total: 0, code_blocks_preserved: 0, numbers_total: 0, numbers_preserved: 0, urls_total: 0, urls_preserved: 0, paths_total: 0, paths_preserved: 0 },
    strategy: "prose_blocks", mode: "balanced", content_type: "prompt",
  },
  constraints: [
    { id: 0, text: "Do not use unsafe.", kind: "prohibition", confidence: 0.92, start: 0, end: 18, protected: true, ambiguous: false, preserved: true, validation: "verbatim", overlap: 1 },
    { id: 1, text: "Use TCP.", kind: "requirement", confidence: 0.9, start: 20, end: 28, protected: true, ambiguous: false, preserved: false, validation: "missing", overlap: 0 },
  ],
  protected: [], removed: [{ kind: "exact_duplicate", text: "Do not use unsafe.", replacement: null, reason: "Exact duplicate sentence (first copy kept)" }],
  diff: [{ op: "equal", text: "Write a Rust program. " }, { op: "delete", text: "Please " }, { op: "insert", text: "Strictly " }],
};
