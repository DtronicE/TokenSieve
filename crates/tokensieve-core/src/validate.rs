//! Validation stage: checks that protected content survived and explains every loss.

use crate::text::{self, BlockKind};
use crate::types::*;
use std::collections::HashSet;

/// Cap the substring scan so a huge removed list cannot make validation quadratic.
const MAX_EXPLAIN_SCAN: usize = 3000;

fn explained_by_removal(removed: &[RemovedSegment], needle: &str) -> bool {
    removed.iter().take(MAX_EXPLAIN_SCAN).any(|r| r.text.contains(needle))
}

fn short(s: &str) -> String {
    let t: String = s.chars().take(60).collect();
    if s.chars().count() > 60 {
        format!("{t}…")
    } else {
        t
    }
}

/// `reference` is the normalized text the compression stages started from.
pub fn preservation(
    reference: &str,
    output: &str,
    removed: &[RemovedSegment],
    constraints: &mut [DetectedConstraint],
    warnings: &mut Vec<OptimizationWarning>,
) -> (PreservationStats, Vec<ProtectedSegment>) {
    let mut stats = PreservationStats::default();
    let mut protected: Vec<ProtectedSegment> = Vec::new();
    let mut seen: HashSet<(ProtectedKind, String)> = HashSet::new();
    let out_numbers: HashSet<String> = text::numbers_in(output).into_iter().collect();
    let mut prose_text = String::new();

    let mut lost_unexplained: Vec<String> = Vec::new();
    let mut lost_explained = 0usize;

    let mut check = |kind: ProtectedKind, t: &str, protected: &mut Vec<ProtectedSegment>, lost_unexplained: &mut Vec<String>, lost_explained: &mut usize| -> bool {
        if !seen.insert((kind, t.to_string())) {
            return true;
        }
        let ok = output.contains(t);
        if !ok {
            if explained_by_removal(removed, t) {
                *lost_explained += 1;
            } else {
                lost_unexplained.push(format!("{:?}: {}", kind, short(t)));
            }
        }
        let start = reference.find(t).unwrap_or(0);
        protected.push(ProtectedSegment { kind, text: t.to_string(), start, end: start + t.len(), preserved: ok });
        ok
    };

    for b in text::parse_blocks(reference) {
        match b.kind {
            BlockKind::Code => {
                stats.code_blocks_total += 1;
                if check(ProtectedKind::CodeBlock, &b.text, &mut protected, &mut lost_unexplained, &mut lost_explained) {
                    stats.code_blocks_preserved += 1;
                }
            }
            BlockKind::Table => {
                check(ProtectedKind::Table, &b.text, &mut protected, &mut lost_unexplained, &mut lost_explained);
                prose_text.push_str(&b.text);
                prose_text.push('\n');
            }
            _ => {
                prose_text.push_str(&b.text);
                prose_text.push('\n');
            }
        }
    }
    for m in text::URL_RE.find_iter(&prose_text) {
        stats.urls_total += 1;
        if check(ProtectedKind::Url, m.as_str(), &mut protected, &mut lost_unexplained, &mut lost_explained) {
            stats.urls_preserved += 1;
        }
    }
    for m in text::PATH_RE.find_iter(&prose_text) {
        let s = m.as_str();
        // skip fragments of URLs already handled
        if prose_text[..m.start()].ends_with(':') || prose_text[..m.start()].ends_with('/') || s.len() < 4 {
            continue;
        }
        stats.paths_total += 1;
        if check(ProtectedKind::Path, s, &mut protected, &mut lost_unexplained, &mut lost_explained) {
            stats.paths_preserved += 1;
        }
    }
    for m in text::INLINE_CODE_RE.find_iter(&prose_text) {
        check(ProtectedKind::InlineCode, m.as_str(), &mut protected, &mut lost_unexplained, &mut lost_explained);
    }
    for m in text::MATH_RE.find_iter(&prose_text) {
        check(ProtectedKind::Math, m.as_str(), &mut protected, &mut lost_unexplained, &mut lost_explained);
    }

    // numbers (distinct values, outside fenced code)
    let numbers: HashSet<String> = text::numbers_in(&prose_text).into_iter().collect();
    stats.numbers_total = numbers.len();
    let mut num_lost_unexplained: Vec<String> = Vec::new();
    let mut num_lost_explained = 0usize;
    for n in &numbers {
        if out_numbers.contains(n) {
            stats.numbers_preserved += 1;
        } else if removed.iter().take(MAX_EXPLAIN_SCAN).any(|r| r.text.contains(n.as_str())) {
            num_lost_explained += 1;
        } else {
            num_lost_unexplained.push(n.clone());
        }
    }

    // constraints
    crate::constraints::validate(constraints, output);
    stats.constraints_total = constraints.len();
    for c in constraints.iter() {
        match c.validation {
            ValidationResult::Verbatim => stats.constraints_verbatim += 1,
            ValidationResult::Heuristic => stats.constraints_heuristic += 1,
            ValidationResult::Missing => {
                stats.constraints_missing += 1;
                if explained_by_removal(removed, &c.text) {
                    warnings.push(OptimizationWarning::new(Severity::Warning, format!("Constraint removed together with low-relevance or duplicate text: \"{}\"", short(&c.text))));
                } else {
                    warnings.push(OptimizationWarning::new(Severity::Error, format!("Constraint not found in output: \"{}\"", short(&c.text))));
                }
            }
        }
    }

    if !lost_unexplained.is_empty() {
        warnings.push(OptimizationWarning::new(Severity::Error, format!("Protected content missing from the output without an explained removal ({}): {}", lost_unexplained.len(), lost_unexplained.iter().take(5).cloned().collect::<Vec<_>>().join("; "))));
    }
    if lost_explained > 0 {
        warnings.push(OptimizationWarning::new(Severity::Warning, format!("{lost_explained} protected item(s) (URLs, paths, code…) were inside removed passages. Review the removed list.")));
    }
    if !num_lost_unexplained.is_empty() {
        warnings.push(OptimizationWarning::new(Severity::Error, format!("Numeric value(s) missing from the output without an explained removal: {}", num_lost_unexplained.iter().take(8).cloned().collect::<Vec<_>>().join(", "))));
    }
    if num_lost_explained > 0 {
        warnings.push(OptimizationWarning::new(Severity::Warning, format!("{num_lost_explained} numeric value(s) were only present in removed passages.")));
    }
    (stats, protected)
}
