//! Benchmark harness shared by the CLI and the desktop app. Purely local; no model access.

use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchRow {
    pub case: String,
    pub content_type: ContentType,
    pub mode: Mode,
    pub original_tokens: usize,
    pub optimized_tokens: usize,
    pub reduction_percent: f64,
    pub constraints_total: usize,
    pub constraints_preserved: usize,
    pub changes: usize,
    pub warnings: usize,
    /// Unexplained-loss errors. Anything above zero is a bug in the engine.
    pub errors: usize,
}

/// Run one case in one mode. Cases whose name starts with `06_` get an objective, to exercise
/// relevance pruning.
pub fn run_case(name: &str, text: &str, mode: Mode, model_id: &str) -> Result<BenchRow, OptimizeError> {
    let objective = if name.starts_with("06_") { Some("grounding conductor requirements".to_string()) } else { None };
    let res = crate::optimize(&OptimizationRequest { text: text.to_string(), mode, model_id: model_id.to_string(), objective, ..Default::default() })?;
    let r = &res.report;
    let p = &r.preservation;
    Ok(BenchRow {
        case: name.to_string(),
        content_type: r.content_type,
        mode,
        original_tokens: r.original.tokens,
        optimized_tokens: r.optimized.tokens,
        reduction_percent: r.reduction_percent,
        constraints_total: p.constraints_total,
        constraints_preserved: p.constraints_verbatim + p.constraints_heuristic,
        changes: res.removed.len(),
        warnings: r.warnings.iter().filter(|w| w.severity == Severity::Warning).count(),
        errors: r.warnings.iter().filter(|w| w.severity == Severity::Error).count(),
    })
}

pub fn run_all(cases: &[(&str, &str)], model_id: &str) -> Result<Vec<BenchRow>, OptimizeError> {
    let mut rows = Vec::with_capacity(cases.len() * 3);
    for (name, text) in cases {
        for mode in [Mode::Safe, Mode::Balanced, Mode::Aggressive] {
            rows.push(run_case(name, text, mode, model_id)?);
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_every_mode_and_reports_honest_numbers() {
        let rows = run_all(&[("t.txt", "Please do the thing. Please do the thing. You must not delete files.")], "openai-o200k").unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.errors == 0 && r.optimized_tokens <= r.original_tokens));
        assert!(rows.iter().all(|r| r.constraints_preserved == r.constraints_total));
    }
}
