//! Stage timing for a large file: `cargo run --release -p tokensieve-core --example profile -- file.txt`
use std::time::Instant;
use tokensieve_core::*;

fn main() {
    let path = std::env::args().nth(1).expect("usage: profile <file>");
    let text = std::fs::read_to_string(path).expect("read");
    let t = Instant::now();
    let lap = |name: &str, t: &mut Instant| {
        eprintln!("{name:<22} {:>7.2}s", t.elapsed().as_secs_f64());
        *t = Instant::now();
    };
    let mut t = t;
    let ct = detect::detect(&text);
    lap("detect", &mut t);
    let blocks = normalize::normalize_blocks(&text);
    lap("normalize", &mut t);
    let cs = constraints::extract(&text);
    lap(&format!("extract ({} found)", cs.len()), &mut t);
    let keys: std::collections::HashSet<String> = cs.iter().map(|c| text::norm_key(&c.text)).collect();
    let ctx = prose::ProseCtx { mode: Mode::Balanced, threshold: 0.85, objective: None, model_id: "openai-o200k", constraint_keys: &keys, prompt_like: false };
    let mut removed = vec![];
    let out = prose::run(blocks, &ctx, &mut removed);
    lap(&format!("prose::run ({} removed)", removed.len()), &mut t);
    let output = text::join_blocks(&out);
    let _ = tokenizer::estimate("openai-o200k", &text);
    lap("tokenize original", &mut t);
    let _ = tokenizer::estimate("openai-o200k", &output);
    lap("tokenize output", &mut t);
    let mut cs3 = cs.clone();
    constraints::validate(&mut cs3, &output);
    lap("constraints::validate", &mut t);
    let miss = cs3.iter().filter(|c| c.validation == ValidationResult::Missing).count();
    let heur = cs3.iter().filter(|c| c.validation == ValidationResult::Heuristic).count();
    let sent = cs3.iter().filter(|c| matches!(c.kind, ConstraintKind::Requirement | ConstraintKind::Prohibition | ConstraintKind::Recommendation | ConstraintKind::Quantity | ConstraintKind::Exclusivity | ConstraintKind::Ordering)).count();
    eprintln!("missing {miss}, heuristic {heur}, sentence-kind {sent}, total {}", cs3.len());
    let mut cs2 = cs.clone();
    let mut w = vec![];
    let _ = validate::preservation(&text::join_blocks(&normalize::normalize_blocks(&text)), &output, &removed, &mut cs2, &mut w);
    lap("validate", &mut t);
    let _ = constraints::find_conflicts(&cs);
    lap("conflicts", &mut t);
    let _ = diff::diff(&text, &output);
    lap("diff", &mut t);
    eprintln!("type {ct:?}");
}
