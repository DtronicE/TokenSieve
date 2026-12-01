//! Structured data types shared by every pipeline stage.

use serde::{Deserialize, Serialize};
use tokensieve_tokenizer::TokenEstimate;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Empty,
    Prose,
    Prompt,
    Markdown,
    Code,
    Json,
    Csv,
    Log,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Safe,
    #[default]
    Balanced,
    Aggressive,
}

/// Name of a compression strategy actually applied (reported to the user).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompressionStrategy {
    ProseBlocks,
    JsonMinify,
    CsvTidy,
    LogCollapse,
    CodePassthrough,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OptimizationRequest {
    pub text: String,
    pub mode: Mode,
    pub model_id: String,
    /// Optional task/question. Enables relevance-based pruning (lexical BM25 only).
    pub objective: Option<String>,
    /// Jaccard threshold (0..1) for near-duplicate detection (Balanced/Aggressive).
    pub similarity_threshold: f32,
    pub max_input_bytes: usize,
    pub content_type_hint: Option<ContentType>,
}

impl Default for OptimizationRequest {
    fn default() -> Self {
        Self {
            text: String::new(),
            mode: Mode::Balanced,
            model_id: tokensieve_tokenizer::DEFAULT_MODEL.to_string(),
            objective: None,
            similarity_threshold: 0.85,
            max_input_bytes: 20 * 1024 * 1024,
            content_type_hint: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintKind {
    Prohibition,
    Requirement,
    Exclusivity,
    Quantity,
    Ordering,
    Recommendation,
    Version,
    NumberWithUnit,
    Date,
    Url,
    Path,
    Technology,
    Hardware,
    CodeSnippet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationResult {
    /// Exact text found in the output.
    Verbatim,
    /// Reworded: a single output sentence still contains most key words and the
    /// negation cue. This is a lexical heuristic, NOT a semantic check.
    Heuristic,
    /// Not found in the output.
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedConstraint {
    pub id: usize,
    pub text: String,
    pub kind: ConstraintKind,
    pub confidence: f32,
    /// Byte offsets into the ORIGINAL input.
    pub start: usize,
    pub end: usize,
    pub protected: bool,
    pub ambiguous: bool,
    pub preserved: bool,
    pub validation: ValidationResult,
    /// Best lexical overlap with any output sentence (0..1).
    pub overlap: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtectedKind {
    CodeBlock,
    Table,
    InlineCode,
    Url,
    Path,
    Math,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtectedSegment {
    pub kind: ProtectedKind,
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub preserved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemovalKind {
    ExactDuplicate,
    NearDuplicate,
    Boilerplate,
    Filler,
    Formatting,
    LowRelevance,
    RepeatedLogLine,
    DuplicateRow,
    Structure,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemovedSegment {
    pub kind: RemovalKind,
    /// Original text removed or rewritten.
    pub text: String,
    /// Replacement text, if rewritten rather than deleted.
    pub replacement: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    /// Information was lost or altered without an explained removal.
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationWarning {
    pub severity: Severity,
    pub message: String,
}

impl OptimizationWarning {
    pub fn new(severity: Severity, message: impl Into<String>) -> Self {
        Self { severity, message: message.into() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeEntry {
    pub kind: String,
    pub count: usize,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PreservationStats {
    pub constraints_total: usize,
    pub constraints_verbatim: usize,
    pub constraints_heuristic: usize,
    pub constraints_missing: usize,
    pub code_blocks_total: usize,
    pub code_blocks_preserved: usize,
    pub numbers_total: usize,
    pub numbers_preserved: usize,
    pub urls_total: usize,
    pub urls_preserved: usize,
    pub paths_total: usize,
    pub paths_preserved: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompressionReport {
    pub original: TokenEstimate,
    pub optimized: TokenEstimate,
    pub reduction_tokens: i64,
    pub reduction_percent: f64,
    pub changes: Vec<ChangeEntry>,
    pub warnings: Vec<OptimizationWarning>,
    pub preservation: PreservationStats,
    pub strategy: CompressionStrategy,
    pub mode: Mode,
    pub content_type: ContentType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffOp {
    Equal,
    Delete,
    Insert,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffSegment {
    pub op: DiffOp,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationResult {
    pub optimized: String,
    pub report: CompressionReport,
    pub constraints: Vec<DetectedConstraint>,
    pub protected: Vec<ProtectedSegment>,
    pub removed: Vec<RemovedSegment>,
    pub diff: Vec<DiffSegment>,
}

#[derive(Debug, thiserror::Error)]
pub enum OptimizeError {
    #[error("the input is empty or contains only whitespace")]
    EmptyInput,
    #[error("the input is {size} bytes, which exceeds the configured limit of {limit} bytes")]
    InputTooLarge { size: usize, limit: usize },
}
