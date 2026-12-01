//! Block-based compression for prose, prompts and markdown.
//!
//! Fenced code, tables, headings and separator rules are never rewritten. All removals and
//! rewrites are recorded as `RemovedSegment`s so nothing is discarded silently.

use crate::constraints::content_words;
use crate::retrieval::{self, Relevance};
use crate::text::*;
use crate::types::*;
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::{HashMap, HashSet};

pub struct ProseCtx<'a> {
    pub mode: Mode,
    pub threshold: f32,
    pub objective: Option<&'a str>,
    pub model_id: &'a str,
    /// `norm_key` of every modal-constraint sentence detected in the original text.
    pub constraint_keys: &'a HashSet<String>,
    pub prompt_like: bool,
}

const MIN_DEDUP_WORDS: usize = 4;

struct Rule {
    re: Regex,
    repl: &'static str,
    request_form: bool,
}

fn rules(list: &[(&str, &'static str, bool)]) -> Vec<Rule> {
    list.iter().map(|(p, r, q)| Rule { re: Regex::new(&format!("(?i){p}")).unwrap(), repl: r, request_form: *q }).collect()
}

/// Verbose-phrase and politeness rewrites (Balanced + Aggressive).
static PHRASE_RULES: Lazy<Vec<Rule>> = Lazy::new(|| {
    rules(&[
        (r"^(?:hi|hello|hey|dear)\b[^,.!\n]{0,30},\s*", "", false),
        (r"\bi hope this (?:message|email|note) finds you well[.!]?\s*", "", false),
        (r"\s*,?\s*(?:thanks|thank you)(?: so much| very much)?(?: in advance| for your help| for your time)?\s*[.!]*\s*$", "", false),
        (r"\b(?:i was wondering if you could|i was hoping you could|i would like you to|i want you to|i need you to|i'd like you to|i would appreciate it if you could)\s+", "", false),
        (r"\b(?:could|can|would) you (?:please )?", "", true),
        (r"\bplease\s+(?:note|be aware|keep in mind|remember)(?: that)?[:,]?\s*", "", false),
        (r"\bit(?: is|'s) (?:important|worth|essential|crucial) to (?:note|mention|remember|understand|point out) that\s+", "", false),
        (r"\bplease,?\s+", "", false),
        (r"\bin order to\b", "to", false),
        (r"\bdue to the fact that\b", "because", false),
        (r"\bat this point in time\b|\bat the present time\b", "now", false),
        (r"\bin the event that\b|\bin the case that\b", "if", false),
        (r"\bfor the purpose of\b", "for", false),
        (r"\bwith (?:regard|respect) to\b|\bin regards? to\b", "about", false),
        (r"\ba large number of\b", "many", false),
        (r"\b(?:the vast majority of|a majority of)\b", "most", false),
        (r"\b(?:is|are) able to\b", "can", false),
        (r"\bhas the ability to\b", "can", false),
        (r"\bin spite of the fact that\b", "although", false),
        (r"\bprior to\b", "before", false),
        (r"\bsubsequent to\b", "after", false),
        (r"^(?:okay|ok|alright),?\s+", "", false),
    ])
});

/// Hedge/intensifier/transition removal (Aggressive only; skipped for constraint sentences).
static HEDGE_RULES: Lazy<Vec<Rule>> = Lazy::new(|| {
    rules(&[
        (r"\b(?:very|really|quite|extremely|basically|actually|simply|literally|totally|definitely|certainly|essentially)\s+", "", false),
        (r"\b(?:kind of|sort of|a bit|a little bit)\s+", "", false),
        (r"^(?:furthermore|moreover|additionally|in addition|also|besides|first of all|firstly|secondly|thirdly),\s*", "", false),
        (r"\b(?:i think|i believe|i guess|i feel like|in my opinion),?\s+", "", false),
        (r"\b(?:as you (?:may|might) know|as mentioned (?:above|earlier|before)|as previously mentioned),?\s*", "", false),
    ])
});

static BOLD_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\*\*([^*\n]+)\*\*|__([^_\n]+)__").unwrap());
static LEAD_IN_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^(?:it|you|we|this|the code|the program)\s+(?:must|should|shall|has to|have to|needs? to|can't|cannot|may not)\b").unwrap());

fn first_alpha_upper(s: &str) -> bool {
    s.chars().find(|c| c.is_alphabetic()).map(|c| c.is_uppercase()).unwrap_or(false)
}

fn capitalize_first(s: &str) -> String {
    if s.starts_with(PH_OPEN) {
        return s.to_string();
    }
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_lowercase() => c.to_uppercase().collect::<String>() + chars.as_str(),
        _ => s.to_string(),
    }
}

fn tidy(s: &str) -> String {
    let mut t = s.to_string();
    for (from, to) in [(" ,", ","), (" .", "."), (" ;", ";"), (" ?", "?"), (" !", "!"), ("( ", "("), (" )", ")")] {
        t = t.replace(from, to);
    }
    while t.contains("  ") {
        t = t.replace("  ", " ");
    }
    t.trim().to_string()
}

fn negation_set(s: &str) -> Vec<String> {
    let mut v: Vec<String> = words_lower(s).into_iter().filter(|w| is_negation_word(w)).collect();
    v.sort();
    v
}

/// Apply phrase (and optionally hedge) rewrites to one sentence. Returns None if unchanged,
/// Some("") if the sentence became empty (pure pleasantry).
fn rewrite_unit(unit: &str, hedges: bool) -> Option<String> {
    let (masked, originals) = mask(unit);
    let mut cur = masked.clone();
    let mut changed = false;
    let mut was_request = false;
    let all: Vec<&Rule> = PHRASE_RULES.iter().chain(if hedges { HEDGE_RULES.iter() } else { [].iter() }).collect();
    for rule in all {
        if rule.re.is_match(&cur) {
            let next = rule.re.replace_all(&cur, rule.repl).to_string();
            if next != cur {
                changed = true;
                was_request |= rule.request_form;
                cur = next;
            }
        }
    }
    if !changed {
        return None;
    }
    let mut out = tidy(&cur);
    if out.chars().all(|c| !c.is_alphanumeric() && c != PH_OPEN) {
        return Some(String::new());
    }
    if was_request && out.ends_with('?') {
        out.pop();
        out.push('.');
    }
    if first_alpha_upper(unit) {
        out = capitalize_first(&out);
    }
    let out = unmask(&out, &originals);
    // Invariants: digits and negations must be untouched, otherwise discard the rewrite.
    if numbers_in(unit) != numbers_in(&out) || negation_set(unit) != negation_set(&out) {
        return None;
    }
    if out == unit {
        None
    } else {
        Some(out)
    }
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    a.intersection(b).count() as f32 / a.union(b).count() as f32
}

fn fnv(seed: u64, w: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64 ^ seed.wrapping_mul(0x9E3779B97F4A7C15);
    for b in w.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

const MINHASHES: u64 = 4;
const BUCKET_CAP: usize = 40;

/// Four independent min-hashes of the word set. Two sets with Jaccard similarity J share each
/// value with probability J, so near-duplicates are found without comparing every pair.
fn signature(words: &HashSet<String>) -> [u64; MINHASHES as usize] {
    let mut sig = [u64::MAX; MINHASHES as usize];
    for w in words {
        for (i, slot) in sig.iter_mut().enumerate() {
            *slot = (*slot).min(fnv(i as u64, w));
        }
    }
    sig
}

struct Seen {
    words: HashSet<String>,
    numbers: Vec<String>,
    neg: Vec<String>,
    text: String,
}

fn same_guards(a: &Seen, nums: &[String], neg: &[String]) -> bool {
    a.numbers == nums && a.neg == neg
}

fn sorted_numbers(s: &str) -> Vec<String> {
    let mut v = numbers_in(s);
    v.sort();
    v
}

fn is_constraint(ctx: &ProseCtx, s: &str) -> bool {
    ctx.constraint_keys.contains(&norm_key(s))
}

pub fn run(blocks: Vec<Block>, ctx: &ProseCtx, removed: &mut Vec<RemovedSegment>) -> Vec<Block> {
    let mut blocks = blocks;

    // 1. Exact duplicate paragraphs (all modes).
    let mut seen_par: HashSet<String> = HashSet::new();
    blocks.retain(|b| {
        if b.kind != BlockKind::Prose || b.text.chars().count() < 20 {
            return true;
        }
        let key = norm_key(&b.text);
        if seen_par.insert(key) {
            true
        } else {
            removed.push(RemovedSegment {
                kind: RemovalKind::ExactDuplicate,
                text: b.text.clone(),
                replacement: None,
                reason: "Exact duplicate paragraph (first copy kept)".into(),
            });
            false
        }
    });

    // 2. Sentence-level processing per prose block.
    let mut seen_sent: HashSet<String> = HashSet::new();
    let mut near_index: Vec<Seen> = Vec::new();
    let mut buckets: HashMap<(u64, u64), Vec<usize>> = HashMap::new();
    let hedges = ctx.mode == Mode::Aggressive;
    let rewrite = ctx.mode != Mode::Safe;
    let near = ctx.mode != Mode::Safe;

    for b in blocks.iter_mut().filter(|b| b.kind == BlockKind::Prose) {
        let mut kept: Vec<Unit> = Vec::new();
        for mut u in units(&b.text) {
            let key = norm_key(&u.text);
            let wc = u.text.split_whitespace().count();
            // exact duplicate sentence
            if wc >= MIN_DEDUP_WORDS && !seen_sent.insert(key.clone()) {
                removed.push(RemovedSegment {
                    kind: RemovalKind::ExactDuplicate,
                    text: u.text.clone(),
                    replacement: None,
                    reason: "Exact duplicate sentence (first copy kept)".into(),
                });
                continue;
            }
            let constraint = is_constraint(ctx, &u.text);
            // rewrites
            if rewrite {
                if let Some(new_text) = rewrite_unit(&u.text, hedges && !constraint) {
                    if new_text.is_empty() {
                        removed.push(RemovedSegment {
                            kind: RemovalKind::Filler,
                            text: u.text.clone(),
                            replacement: None,
                            reason: "Conversational filler removed".into(),
                        });
                        continue;
                    }
                    removed.push(RemovedSegment {
                        kind: RemovalKind::Filler,
                        text: u.text.clone(),
                        replacement: Some(new_text.clone()),
                        reason: "Verbose or conversational wording shortened".into(),
                    });
                    u.text = new_text;
                }
            }
            // near-duplicate detection on the (possibly rewritten) sentence
            if near && u.text.split_whitespace().count() >= 6 {
                let words = content_words(&u.text);
                let nums = sorted_numbers(&u.text);
                let neg = negation_set(&u.text);
                let sig = signature(&words);
                let mut hit: Option<(usize, f32)> = None;
                'search: for (i, v) in sig.iter().enumerate() {
                    if let Some(list) = buckets.get(&(i as u64, *v)) {
                        for &idx in list.iter().rev() {
                            let cand = &near_index[idx];
                            if same_guards(cand, &nums, &neg) {
                                let sim = jaccard(&cand.words, &words);
                                if sim >= ctx.threshold {
                                    hit = Some((idx, sim));
                                    break 'search;
                                }
                            }
                        }
                    }
                }
                if let Some((idx, sim)) = hit {
                    let h = &near_index[idx];
                    removed.push(RemovedSegment {
                        kind: RemovalKind::NearDuplicate,
                        text: u.text.clone(),
                        replacement: None,
                        reason: format!("Near-duplicate sentence (lexical similarity {:.0}%, same numbers and negations) of an earlier sentence: \"{}\"", sim * 100.0, truncate(&h.text, 80)),
                    });
                    continue;
                }
                let new_idx = near_index.len();
                for (i, v) in sig.iter().enumerate() {
                    let list = buckets.entry((i as u64, *v)).or_default();
                    list.push(new_idx);
                    if list.len() > BUCKET_CAP {
                        list.remove(0);
                    }
                }
                near_index.push(Seen { words, numbers: nums, neg, text: u.text.clone() });
            }
            kept.push(u);
        }
        b.text = assemble_units(&kept);
    }
    blocks.retain(|b| b.kind != BlockKind::Prose || !b.text.trim().is_empty());

    // 3. Formatting markers (Aggressive).
    if ctx.mode == Mode::Aggressive {
        for b in blocks.iter_mut().filter(|b| b.kind == BlockKind::Prose) {
            if BOLD_RE.is_match(&b.text) {
                let new = BOLD_RE.replace_all(&b.text, |c: &regex::Captures| c.get(1).or(c.get(2)).map(|m| m.as_str()).unwrap_or("").to_string()).to_string();
                removed.push(RemovedSegment {
                    kind: RemovalKind::Formatting,
                    text: b.text.clone(),
                    replacement: Some(new.clone()),
                    reason: "Bold/underline emphasis markers removed (emphasis is lost)".into(),
                });
                b.text = new;
            }
        }
    }

    // 4. Objective-driven pruning.
    let blocks = prune_by_objective(blocks, ctx, removed);

    // 5. Prompt restructuring (Aggressive, only kept when it actually saves tokens).
    maybe_structure(blocks, ctx, removed)
}

fn truncate(s: &str, n: usize) -> String {
    let t: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        format!("{t}…")
    } else {
        t
    }
}

fn prune_by_objective(blocks: Vec<Block>, ctx: &ProseCtx, removed: &mut Vec<RemovedSegment>) -> Vec<Block> {
    let objective = match ctx.objective.map(str::trim).filter(|o| !o.is_empty()) {
        Some(o) if ctx.mode != Mode::Safe => o,
        _ => return blocks,
    };
    let prose_idx: Vec<usize> = blocks.iter().enumerate().filter(|(_, b)| b.kind == BlockKind::Prose).map(|(i, _)| i).collect();
    if prose_idx.len() < 6 {
        return blocks;
    }
    let texts: Vec<String> = prose_idx.iter().map(|&i| blocks[i].text.clone()).collect();
    let scores = retrieval::rank(&texts, objective);
    if scores.iter().all(|s| s.relevance == Relevance::None) {
        // The objective matched nothing lexically: dropping everything would be reckless.
        return blocks;
    }
    let mut keep = vec![true; prose_idx.len()];
    for k in 0..prose_idx.len() {
        let rel = scores[k].relevance;
        let droppable = match ctx.mode {
            Mode::Balanced => rel == Relevance::None,
            Mode::Aggressive => matches!(rel, Relevance::None | Relevance::Low),
            Mode::Safe => false,
        };
        if !droppable {
            continue;
        }
        let has_constraint = units(&texts[k]).iter().any(|u| is_constraint(ctx, &u.text));
        if has_constraint && !(ctx.mode == Mode::Aggressive && rel == Relevance::None) {
            continue;
        }
        let next_to_high = (k > 0 && scores[k - 1].relevance == Relevance::High) || (k + 1 < scores.len() && scores[k + 1].relevance == Relevance::High);
        if ctx.mode == Mode::Balanced && next_to_high {
            continue;
        }
        keep[k] = false;
    }
    let pos_of: HashMap<usize, usize> = prose_idx.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    let mut dropped_block = vec![false; blocks.len()];
    for (&i, &k) in &pos_of {
        if !keep[k] {
            dropped_block[i] = true;
        }
    }
    // Headings whose entire section (up to the next heading) was dropped are dropped too.
    let n = blocks.len();
    for i in 0..n {
        if blocks[i].kind != BlockKind::Heading {
            continue;
        }
        let mut j = i + 1;
        let mut any = false;
        let mut all_dropped = true;
        while j < n && blocks[j].kind != BlockKind::Heading {
            any = true;
            if !dropped_block[j] {
                all_dropped = false;
            }
            j += 1;
        }
        if any && all_dropped {
            dropped_block[i] = true;
        }
    }
    let mut out = Vec::with_capacity(n);
    for (i, b) in blocks.into_iter().enumerate() {
        if dropped_block[i] {
            let (kind_reason, rel) = if b.kind == BlockKind::Heading {
                ("Heading of a section removed for low relevance".to_string(), None)
            } else {
                let k = pos_of[&i];
                (
                    format!("Low lexical relevance to the objective ({}; score {:.2})", match scores[k].relevance { Relevance::None => "no query terms", _ => "weak match" }, scores[k].score),
                    Some(k),
                )
            };
            let _ = rel;
            removed.push(RemovedSegment { kind: RemovalKind::LowRelevance, text: b.text, replacement: None, reason: kind_reason });
        } else {
            out.push(b);
        }
    }
    out
}

fn maybe_structure(blocks: Vec<Block>, ctx: &ProseCtx, removed: &mut Vec<RemovedSegment>) -> Vec<Block> {
    if ctx.mode != Mode::Aggressive || !ctx.prompt_like || blocks.is_empty() || blocks.iter().any(|b| b.kind != BlockKind::Prose) {
        return blocks;
    }
    let all_units: Vec<Unit> = blocks.iter().flat_map(|b| units(&b.text)).collect();
    let (cons, task): (Vec<&Unit>, Vec<&Unit>) = all_units.iter().partition(|u| is_constraint(ctx, &u.text) || {
        // rewritten sentences no longer match the original key: fall back to modal cue test
        crate::constraints::extract(&u.text).iter().any(|c| matches!(c.kind, ConstraintKind::Prohibition | ConstraintKind::Requirement | ConstraintKind::Exclusivity | ConstraintKind::Quantity | ConstraintKind::Recommendation))
    });
    if cons.len() < 3 || task.is_empty() {
        return blocks;
    }
    let bullets: Vec<String> = cons
        .iter()
        .map(|u| {
            let t = u.text.trim();
            let stripped = LEAD_IN_RE.replace(t, |c: &regex::Captures| {
                let m = c.get(0).map(|m| m.as_str()).unwrap_or("");
                m.split_whitespace().skip(1).collect::<Vec<_>>().join(" ")
            });
            let s = capitalize_first(stripped.as_ref());
            format!("- {s}")
        })
        .collect();
    let task_text = task.iter().map(|u| u.text.trim()).collect::<Vec<_>>().join(" ");
    let structured = format!("{task_text}\n\nConstraints:\n{}", bullets.join("\n"));
    let current = join_blocks(&blocks);
    let a = tokensieve_tokenizer::estimate(ctx.model_id, &current).tokens;
    let b = tokensieve_tokenizer::estimate(ctx.model_id, &structured).tokens;
    if b < a {
        removed.push(RemovedSegment {
            kind: RemovalKind::Structure,
            text: current,
            replacement: Some(structured.clone()),
            reason: "Reorganized into task text plus a Constraints list (applied because it used fewer tokens; sentence order changed)".into(),
        });
        vec![Block { kind: BlockKind::Prose, text: structured, start: 0 }]
    } else {
        blocks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_mode(text: &str, mode: Mode, objective: Option<&str>, keys: &HashSet<String>) -> (String, Vec<RemovedSegment>) {
        let blocks = crate::normalize::normalize_blocks(text);
        let ctx = ProseCtx { mode, threshold: 0.85, objective, model_id: "generic", constraint_keys: keys, prompt_like: false };
        let mut removed = vec![];
        let out = run(blocks, &ctx, &mut removed);
        (join_blocks(&out), removed)
    }

    #[test]
    fn safe_removes_exact_duplicates_only() {
        let t = "Please install the package now.\n\nPlease install the package now.\n\nSecond paragraph here is different.";
        let (o, r) = run_mode(t, Mode::Safe, None, &HashSet::new());
        assert_eq!(o, "Please install the package now.\n\nSecond paragraph here is different.");
        assert!(r.iter().all(|x| x.kind == RemovalKind::ExactDuplicate));
    }

    #[test]
    fn balanced_rewrites_filler_and_keeps_digits_and_urls() {
        let t = "Could you please write the report in order to meet the 30 day deadline at https://example.com/a-b?";
        let (o, r) = run_mode(t, Mode::Balanced, None, &HashSet::new());
        assert_eq!(o, "Write the report to meet the 30 day deadline at https://example.com/a-b.");
        assert!(r.iter().any(|x| x.kind == RemovalKind::Filler && x.replacement.is_some()));
    }

    #[test]
    fn pure_pleasantry_is_removed_and_reported() {
        let (o, r) = run_mode("Hello Claude, build the parser now.\n\nThanks in advance!", Mode::Balanced, None, &HashSet::new());
        assert_eq!(o, "Build the parser now.");
        assert!(r.iter().any(|x| x.replacement.is_none() && x.kind == RemovalKind::Filler));
    }

    #[test]
    fn near_duplicates_need_matching_numbers_and_negation() {
        let t = "The system must retry the failed connection after 5 seconds every time.\nThe system must retry the failed connection after 5 seconds every time again.\nThe system must not retry the failed connection after 5 seconds every time again.\nThe system must retry the failed connection after 9 seconds every time again.";
        let (o, r) = run_mode(t, Mode::Balanced, None, &HashSet::new());
        assert!(o.contains("must not retry"));
        assert!(o.contains("9 seconds"));
        assert_eq!(r.iter().filter(|x| x.kind == RemovalKind::NearDuplicate).count(), 1);
    }

    #[test]
    fn code_blocks_survive_all_modes_exactly() {
        let code = "```rust\nfn  main()  {\n    let   x = 1;   \n\n\n}\n```";
        let t = format!("Please note that this is very important.\n\n{code}\n\nThanks in advance!");
        for m in [Mode::Safe, Mode::Balanced, Mode::Aggressive] {
            let (o, _) = run_mode(&t, m, None, &HashSet::new());
            assert!(o.contains(code), "{m:?}");
        }
    }

    #[test]
    fn aggressive_hedges_skip_constraint_sentences() {
        let mut keys = HashSet::new();
        keys.insert(norm_key("You must use very strict validation."));
        let (o, _) = run_mode("You must use very strict validation.\n\nIt is really simple to do.", Mode::Aggressive, None, &keys);
        assert!(o.contains("very strict"));
        assert!(!o.contains("really"));
    }

    #[test]
    fn objective_pruning_removes_irrelevant_paragraphs_and_reports_them() {
        let mut t = String::new();
        for i in 0..4 {
            t.push_str(&format!("Paragraph about cafeteria menu number {i} with soup and bread.\n\n"));
        }
        t.push_str("Grounding conductors must be copper.\n\n");
        for i in 0..3 {
            t.push_str(&format!("Parking lot notes {i} cover bicycles and cars.\n\n"));
        }
        let (o, r) = run_mode(t.trim(), Mode::Balanced, Some("electrical grounding conductors"), &HashSet::new());
        assert!(o.contains("Grounding conductors"));
        // only the two paragraphs adjacent to the relevant one survive as context
        assert_eq!(o.matches("cafeteria").count(), 1, "{o}");
        assert_eq!(o.matches("Parking").count(), 1, "{o}");
        assert!(r.iter().any(|x| x.kind == RemovalKind::LowRelevance));
    }

    #[test]
    fn objective_with_no_lexical_match_prunes_nothing() {
        let t = (0..8).map(|i| format!("Paragraph number {i} talks about apples and pears.")).collect::<Vec<_>>().join("\n\n");
        let (o, r) = run_mode(&t, Mode::Aggressive, Some("quantum chromodynamics"), &HashSet::new());
        assert_eq!(o.split("\n\n").count(), 8);
        assert!(r.iter().all(|x| x.kind != RemovalKind::LowRelevance));
    }
}
