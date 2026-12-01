//! TokenSieve core: a local, constraint-aware text optimization engine.
//!
//! Pipeline: detect → normalize → constraint extraction → strategy (dedupe / rewrite / prune)
//! → validation → token estimation → report. Nothing here depends on Tauri or the network.

pub mod bench;
pub mod boilerplate;
pub mod constraints;
pub mod detect;
pub mod diff;
pub mod normalize;
pub mod prose;
pub mod retrieval;
pub mod special;
pub mod text;
pub mod types;
pub mod validate;

pub use tokensieve_tokenizer as tokenizer;
pub use types::*;

use std::collections::{BTreeMap, HashSet};

fn reduction(orig: usize, opt: usize) -> (i64, f64) {
    let diff = orig as i64 - opt as i64;
    let pct = if orig == 0 { 0.0 } else { diff as f64 / orig as f64 * 100.0 };
    (diff, (pct * 10.0).round() / 10.0)
}

fn change_entries(removed: &[RemovedSegment]) -> Vec<ChangeEntry> {
    let mut groups: BTreeMap<(String, String), usize> = BTreeMap::new();
    for r in removed {
        let stem = r.reason.split(" (").next().unwrap_or(&r.reason).to_string();
        *groups.entry((format!("{:?}", r.kind), stem)).or_default() += 1;
    }
    groups.into_iter().map(|((kind, description), count)| ChangeEntry { kind, count, description }).collect()
}

/// Run the whole pipeline.
pub fn optimize(req: &OptimizationRequest) -> Result<OptimizationResult, OptimizeError> {
    if req.text.trim().is_empty() {
        return Err(OptimizeError::EmptyInput);
    }
    if req.text.len() > req.max_input_bytes {
        return Err(OptimizeError::InputTooLarge { size: req.text.len(), limit: req.max_input_bytes });
    }
    let original = req.text.as_str();
    let mut removed: Vec<RemovedSegment> = Vec::new();
    let mut warnings: Vec<OptimizationWarning> = Vec::new();

    // Stage: content detection
    let content_type = req.content_type_hint.unwrap_or_else(|| detect::detect(original));

    // Stage: pagination artifacts (form-feed separated pasted PDF text)
    let mut working = original.to_string();
    if working.contains('\x0c') {
        let pages: Vec<String> = working.split('\x0c').map(|p| p.to_string()).collect();
        if pages.len() >= 3 {
            let (cleaned, rem) = boilerplate::strip_repeated_page_lines(&pages);
            removed.extend(rem);
            working = cleaned.into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n\n");
        } else {
            working = working.replace('\x0c', "\n\n");
        }
    }

    // Stage: constraint extraction (text-like inputs only)
    let text_like = matches!(content_type, ContentType::Prose | ContentType::Prompt | ContentType::Markdown);
    let mut detected = if text_like { constraints::extract(&working) } else { Vec::new() };
    let constraint_keys: HashSet<String> = detected
        .iter()
        .filter(|c| matches!(c.kind, ConstraintKind::Prohibition | ConstraintKind::Requirement | ConstraintKind::Exclusivity | ConstraintKind::Quantity | ConstraintKind::Ordering | ConstraintKind::Recommendation))
        .map(|c| text::norm_key(&c.text))
        .collect();

    // Stage: normalization + strategy
    let (mut output, strategy, reference) = match content_type {
        ContentType::Json => {
            let o = special::json(&working, req.mode, &mut removed);
            warnings.extend(o.warnings);
            (o.text, CompressionStrategy::JsonMinify, working.clone())
        }
        ContentType::Csv => {
            let o = special::csv(&working, req.mode, &mut removed);
            warnings.extend(o.warnings);
            (o.text, CompressionStrategy::CsvTidy, working.clone())
        }
        ContentType::Log => {
            let o = special::log(&working, req.mode, req.objective.as_deref(), &mut removed);
            warnings.extend(o.warnings);
            (o.text, CompressionStrategy::LogCollapse, working.clone())
        }
        ContentType::Code => {
            warnings.push(OptimizationWarning::new(Severity::Info, "Source code is never rewritten. Only line endings were normalized."));
            (normalize::normalize_code(&working), CompressionStrategy::CodePassthrough, working.clone())
        }
        _ => {
            let blocks = normalize::normalize_blocks(&working);
            let reference = text::join_blocks(&blocks);
            let ctx = prose::ProseCtx {
                mode: req.mode,
                threshold: req.similarity_threshold.clamp(0.5, 1.0),
                objective: req.objective.as_deref(),
                model_id: &req.model_id,
                constraint_keys: &constraint_keys,
                prompt_like: content_type == ContentType::Prompt,
            };
            let blocks = prose::run(blocks, &ctx, &mut removed);
            (text::join_blocks(&blocks), CompressionStrategy::ProseBlocks, reference)
        }
    };

    // Stage: token estimation + "never make it worse" guard
    let orig_est = tokenizer::estimate(&req.model_id, original);
    let mut opt_est = tokenizer::estimate(&req.model_id, &output);
    let mut strategy = strategy;
    let mut reference = reference;
    if opt_est.tokens > orig_est.tokens || output.trim().is_empty() {
        warnings.push(OptimizationWarning::new(Severity::Info, "No reduction was possible without risk; the original text is returned unchanged."));
        output = original.to_string();
        removed.clear();
        opt_est = orig_est.clone();
        strategy = CompressionStrategy::None;
        reference = original.to_string();
    }

    // Stage: validation
    let (preservation, protected) = validate::preservation(&reference, &output, &removed, &mut detected, &mut warnings);

    if req.mode == Mode::Aggressive {
        warnings.push(OptimizationWarning::new(Severity::Warning, "Aggressive mode: some nuance, emphasis or minor detail may have been lost. Review the diff before sending."));
    }
    let ambiguous = detected.iter().filter(|c| c.ambiguous).count();
    if ambiguous > 0 {
        warnings.push(OptimizationWarning::new(Severity::Warning, format!("{ambiguous} ambiguous requirement(s) were detected (for example \"should\", \"before/after\", \"only\"). Check that their wording is preserved as you intend.")));
    }
    for (a, b) in constraints::find_conflicts(&detected) {
        warnings.push(OptimizationWarning::new(Severity::Warning, format!("Possible conflicting requirements: \"{}\" vs \"{}\".", detected[a].text, detected[b].text)));
    }
    if preservation.constraints_heuristic > 0 {
        warnings.push(OptimizationWarning::new(Severity::Info, format!("{} reworded constraint(s) were checked only by word overlap and negation cues, not by meaning. Please review them.", preservation.constraints_heuristic)));
    }
    if removed.iter().any(|r| r.kind == RemovalKind::LowRelevance) {
        warnings.push(OptimizationWarning::new(Severity::Warning, format!("Some passages were excluded by lexical relevance ({}). Excluded text may still matter; inspect the removed list.", retrieval::METHOD)));
    }
    if text_like || content_type == ContentType::Log {
        warnings.push(OptimizationWarning::new(Severity::Info, "Constraint detection is heuristic pattern matching and can miss or mis-flag requirements."));
    }
    warnings.push(OptimizationWarning::new(
        Severity::Info,
        format!("Token counts are {} for {}. {}", match orig_est.accuracy { tokenizer::Accuracy::Exact => "exact", tokenizer::Accuracy::Approximate => "approximate" }, orig_est.model_name, orig_est.method),
    ));
    warnings.sort_by(|a, b| b.severity.cmp(&a.severity));

    // Stage: report
    let mut changes = change_entries(&removed);
    let norm_saved = original.chars().count().saturating_sub(reference.chars().count());
    if norm_saved > 0 && strategy != CompressionStrategy::None && text_like {
        changes.insert(0, ChangeEntry { kind: "Whitespace".into(), count: norm_saved, description: "Normalized whitespace, blank lines and line endings (characters saved)".into() });
    }
    if preservation.code_blocks_total > 0 {
        changes.push(ChangeEntry {
            kind: "Preserved".into(),
            count: preservation.code_blocks_preserved,
            description: format!("of {} code block(s) preserved byte-for-byte", preservation.code_blocks_total),
        });
    }
    if preservation.constraints_total > 0 {
        changes.push(ChangeEntry {
            kind: "Preserved".into(),
            count: preservation.constraints_verbatim + preservation.constraints_heuristic,
            description: format!(
                "of {} detected constraint(s) preserved ({} verbatim, {} reworded and checked heuristically, {} not found)",
                preservation.constraints_total, preservation.constraints_verbatim, preservation.constraints_heuristic, preservation.constraints_missing
            ),
        });
    }
    if preservation.numbers_total > 0 {
        changes.push(ChangeEntry { kind: "Preserved".into(), count: preservation.numbers_preserved, description: format!("of {} distinct numeric value(s) preserved", preservation.numbers_total) });
    }

    let (red_tokens, red_pct) = reduction(orig_est.tokens, opt_est.tokens);
    let diff = diff::diff(original, &output);
    let report = CompressionReport {
        original: orig_est,
        optimized: opt_est,
        reduction_tokens: red_tokens,
        reduction_percent: red_pct,
        changes,
        warnings,
        preservation,
        strategy,
        mode: req.mode,
        content_type,
    };
    Ok(OptimizationResult { optimized: output, report, constraints: detected, protected, removed, diff })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, mode: Mode) -> OptimizationResult {
        optimize(&OptimizationRequest { text: text.into(), mode, ..Default::default() }).unwrap()
    }

    #[test]
    fn empty_and_whitespace_are_errors() {
        assert!(matches!(optimize(&OptimizationRequest::default()), Err(OptimizeError::EmptyInput)));
        assert!(matches!(optimize(&OptimizationRequest { text: " \n\t ".into(), ..Default::default() }), Err(OptimizeError::EmptyInput)));
    }

    #[test]
    fn oversize_is_rejected() {
        let r = optimize(&OptimizationRequest { text: "abc def".into(), max_input_bytes: 3, ..Default::default() });
        assert!(matches!(r, Err(OptimizeError::InputTooLarge { .. })));
    }

    #[test]
    fn spec_example_prompt_keeps_all_constraints() {
        let t = "Write a Rust program using Tokio. Do not use unsafe. It must work on Windows. Use TCP, not UDP. It should reconnect automatically. Do not use cloud services.";
        for m in [Mode::Safe, Mode::Balanced, Mode::Aggressive] {
            let r = run(t, m);
            assert_eq!(r.report.preservation.constraints_missing, 0, "{m:?}: {:?}", r.constraints.iter().filter(|c| !c.preserved).collect::<Vec<_>>());
            assert!(r.optimized.contains("Do not use unsafe"), "{m:?}: {}", r.optimized);
            assert!(r.optimized.contains("not UDP"));
            assert!(r.report.original.tokens >= r.report.optimized.tokens);
        }
    }

    #[test]
    fn repeated_text_shrinks_with_exact_token_accounting() {
        let para = "The deployment must use Docker 24.0.7 and the config lives in /etc/app/config.yaml for all hosts.";
        let t = format!("{para}\n\n{para}\n\n{para}\n\nSeparate closing note about the rollout plan.");
        let r = run(&t, Mode::Safe);
        assert_eq!(r.optimized.matches("Docker 24.0.7").count(), 1);
        assert!(r.report.reduction_tokens > 0);
        assert!(r.report.reduction_percent > 30.0);
        assert!(r.report.original.tokens > r.report.optimized.tokens);
        assert!(r.optimized.contains("/etc/app/config.yaml"));
        assert_eq!(r.report.preservation.paths_total, r.report.preservation.paths_preserved);
    }

    #[test]
    fn never_returns_longer_output_than_input() {
        let r = run("Short.", Mode::Aggressive);
        assert!(r.report.optimized.tokens <= r.report.original.tokens);
    }

    #[test]
    fn code_input_is_untouched_except_eol() {
        let code = "fn main() {\r\n    let   x = 1;  \r\n\r\n\r\n}\r\n";
        let r = run(code, Mode::Aggressive);
        assert_eq!(r.optimized, "fn main() {\n    let   x = 1;  \n\n\n}\n");
        assert_eq!(r.report.strategy, CompressionStrategy::CodePassthrough);
    }

    #[test]
    fn unicode_arabic_swahili_survive() {
        let t = "Tafadhali andika programu kwa lugha ya Rust.  Tafadhali andika programu kwa lugha ya Rust.\n\nمرحبا بالعالم، هذا اختبار للنص العربي   مع مسافات.\n\n你好，世界 🌍";
        let r = run(t, Mode::Balanced);
        assert!(r.optimized.contains("مرحبا بالعالم، هذا اختبار للنص العربي مع مسافات."));
        assert!(r.optimized.contains("你好，世界 🌍"));
        assert!(std::str::from_utf8(r.optimized.as_bytes()).is_ok());
    }

    #[test]
    fn markdown_table_and_urls_preserved() {
        let t = "# Report\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nSee https://example.com/x?y=1 for details.   Version v2.3.4 is required.";
        let r = run(t, Mode::Aggressive);
        assert!(r.optimized.contains("| a | b |\n|---|---|\n| 1 | 2 |"));
        assert!(r.optimized.contains("https://example.com/x?y=1"));
        assert!(r.optimized.contains("v2.3.4"));
        assert!(r.report.warnings.iter().all(|w| w.severity != Severity::Error), "{:?}", r.report.warnings);
    }

    #[test]
    fn aggressive_always_warns() {
        let r = run("Write a poem about the sea in detail please and thanks.", Mode::Aggressive);
        assert!(r.report.warnings.iter().any(|w| w.message.contains("Aggressive mode")));
    }

    #[test]
    fn json_roundtrip_through_pipeline() {
        let r = run("{\n  \"name\": \"x\",\n  \"n\": [1, 2, 3]\n}", Mode::Safe);
        assert_eq!(r.optimized, "{\"name\":\"x\",\"n\":[1,2,3]}");
        assert_eq!(r.report.content_type, ContentType::Json);
    }

    #[test]
    fn paginated_text_loses_headers_not_content() {
        let pages: Vec<String> = (1..=5).map(|i| format!("ACME Standard 2024\nGrounding rule number {i} applies to panels.\nPage {i}")).collect();
        let r = run(&pages.join("\x0c"), Mode::Safe);
        assert!(!r.optimized.contains("ACME Standard"));
        assert!(r.optimized.contains("Grounding rule number 3"));
        assert!(r.removed.iter().any(|x| x.kind == RemovalKind::Boilerplate));
    }

    #[test]
    fn conflicting_requirements_warn() {
        let r = run("You must use TCP for transport. Do not use TCP for transport.", Mode::Safe);
        assert!(r.report.warnings.iter().any(|w| w.message.contains("conflicting")));
    }

    #[test]
    fn diff_reconstructs_original_and_output() {
        let r = run("Could you please write the code in order to test it? Could you please write the code in order to test it?", Mode::Balanced);
        let left: String = r.diff.iter().filter(|s| s.op != DiffOp::Insert).map(|s| s.text.as_str()).collect();
        let right: String = r.diff.iter().filter(|s| s.op != DiffOp::Delete).map(|s| s.text.as_str()).collect();
        assert_eq!(left, "Could you please write the code in order to test it? Could you please write the code in order to test it?");
        assert_eq!(right, r.optimized);
    }

    #[test]
    fn large_input_is_handled() {
        let line = "This is a moderately long sentence number {} about nothing in particular at all.\n";
        let mut t = String::new();
        for i in 0..20000 {
            t.push_str(&line.replace("{}", &(i % 500).to_string()));
        }
        let r = run(&t, Mode::Balanced);
        assert!(r.report.optimized.tokens < r.report.original.tokens);
    }
}
