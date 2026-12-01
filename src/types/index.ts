// Mirrors the serde types of the Rust crates. Keep in sync with crates/*/src/types.rs.

export type Mode = "safe" | "balanced" | "aggressive";
export type Accuracy = "exact" | "approximate";
export type Severity = "info" | "warning" | "error";
export type ContentType = "empty" | "prose" | "prompt" | "markdown" | "code" | "json" | "csv" | "log";
export type ValidationResult = "verbatim" | "heuristic" | "missing";

export interface ModelInfo { id: string; name: string; accuracy: Accuracy; method: string }
export interface TokenEstimate { model_id: string; model_name: string; tokens: number; chars: number; words: number; accuracy: Accuracy; method: string }

export interface DetectedConstraint {
  id: number; text: string; kind: string; confidence: number; start: number; end: number;
  protected: boolean; ambiguous: boolean; preserved: boolean; validation: ValidationResult; overlap: number;
}
export interface RemovedSegment { kind: string; text: string; replacement: string | null; reason: string }
export interface OptimizationWarning { severity: Severity; message: string }
export interface ChangeEntry { kind: string; count: number; description: string }
export interface PreservationStats {
  constraints_total: number; constraints_verbatim: number; constraints_heuristic: number; constraints_missing: number;
  code_blocks_total: number; code_blocks_preserved: number; numbers_total: number; numbers_preserved: number;
  urls_total: number; urls_preserved: number; paths_total: number; paths_preserved: number;
}
export interface CompressionReport {
  original: TokenEstimate; optimized: TokenEstimate; reduction_tokens: number; reduction_percent: number;
  changes: ChangeEntry[]; warnings: OptimizationWarning[]; preservation: PreservationStats;
  strategy: string; mode: Mode; content_type: ContentType;
}
export interface DiffSegment { op: "equal" | "delete" | "insert"; text: string }
export interface OptimizationResult {
  optimized: string; report: CompressionReport; constraints: DetectedConstraint[];
  protected: { kind: string; text: string; preserved: boolean }[]; removed: RemovedSegment[]; diff: DiffSegment[];
}
export interface OptimizationRequest {
  text: string; mode: Mode; model_id: string; objective?: string | null; similarity_threshold?: number;
}

export interface FileText { name: string; text: string; bytes: number }

// documents
export interface DocSummary {
  id: string; name: string; kind: string; page_count: number; bytes: number; warnings: string[];
  removed_boilerplate: RemovedSegment[]; total_chars: number;
}
export interface SearchHit { page: number; snippet: string }
export type Relevance = "high" | "medium" | "low" | "none";
export interface ScoredPassage {
  passage: { id: number; page: number; heading: string | null; text: string; is_table: boolean };
  score: number; relevance: Relevance; matched_terms: string[]; included: boolean; context_only: boolean;
}
export interface Extraction {
  context_text: string; passages: ScoredPassage[]; included_pages: number[]; omitted_pages: number[];
  omitted_ranges: string; method: string; warnings: string[]; tokens_considered: number; tokens_context: number;
}
export interface ExtractOptions {
  question: string; page_filter: number[] | null; context_before: number; context_after: number;
  include_low: boolean; token_budget: number | null; model_id: string;
}

// images
export type ImageKind = "text_heavy" | "graphic" | "photo";
export interface ImageInfo { width: number; height: number; format: string; bytes: number; has_alpha: boolean; kind: ImageKind; suggestion: string }
export interface ImageTokenEstimate { provider: "open_ai" | "claude" | "gemini"; tokens: number; accuracy: string; method: string }
export interface LoadedImage { id: string; name: string; info: ImageInfo; preview: string; estimates: ImageTokenEstimate[] }
export type OutFormat = "same_as_input" | "png" | "jpeg" | "webp" | "webp_lossless";
export interface TransformOptions {
  crop: { x: number; y: number; width: number; height: number } | null;
  max_width: number | null; max_height: number | null; scale_percent: number | null; format: OutFormat; quality: number;
}
export interface TransformedImage {
  preview: string; width: number; height: number; format: string; original_bytes: number; new_bytes: number;
  warnings: string[]; estimates_before: ImageTokenEstimate[]; estimates_after: ImageTokenEstimate[];
}

// history / settings / bench
export interface HistoryEntry {
  id: string; timestamp: number; source: string; mode: Mode; model_id: string; content_type: ContentType;
  original_tokens: number; optimized_tokens: number; reduction_percent: number; accuracy: Accuracy;
  constraints_total: number; constraints_preserved: number; warnings: number;
  original_text?: string | null; optimized_text?: string | null;
}
export interface Settings {
  theme: "dark" | "light" | "system"; default_mode: Mode; default_model: string; auto_copy: boolean;
  history_enabled: boolean; history_store_content: boolean; max_file_mb: number; pdf_strip_boilerplate: boolean;
  context_before: number; context_after: number; image_quality: number; image_format: OutFormat;
}
export interface BenchRow {
  case: string; content_type: ContentType; mode: Mode; original_tokens: number; optimized_tokens: number;
  reduction_percent: number; constraints_total: number; constraints_preserved: number; changes: number; warnings: number; errors: number;
}
export interface AppInfo { version: string; engine: string; os: string; data_dir: string }
