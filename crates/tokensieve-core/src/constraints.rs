//! Heuristic constraint extraction and post-hoc validation.
//!
//! This is pattern matching, not language understanding. Every constraint carries a confidence
//! value and an `ambiguous` flag; validation distinguishes verbatim presence from a lexical
//! overlap heuristic.

use crate::text::{self, norm_key, words_lower, BlockKind};
use crate::types::*;
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashSet;

struct Cue {
    re: Regex,
    kind: ConstraintKind,
    confidence: f32,
}

static CUES: Lazy<Vec<Cue>> = Lazy::new(|| {
    let mk = |p: &str, kind, confidence| Cue { re: Regex::new(&format!("(?i){p}")).unwrap(), kind, confidence };
    vec![
        mk(r"\b(?:must not|mustn't|do not|don't|does not|doesn't|did not|should not|shouldn't|will not|won't|never|cannot|can't|shall not|prohibit(?:ed|s)?|forbidden|(?:is|are) not allowed|not allowed|may not|must never|usitumie|usiwe)\b", ConstraintKind::Prohibition, 0.92),
        mk(r"\b(?:at least|at most|no more than|no fewer than|no less than|greater than|less than|more than|fewer than|exceed(?:s|ing)?|up to|maximum|minimum|min\.|max\.)\b", ConstraintKind::Quantity, 0.75),
        mk(r"\b(?:only|exactly|solely|exclusively|just the)\b", ConstraintKind::Exclusivity, 0.65),
        mk(r"\b(?:must|always|required|requires?|mandatory|shall|need(?:s)? to|has to|have to|lazima)\b", ConstraintKind::Requirement, 0.9),
        mk(r"\b(?:should|ought to|ideally|prefer(?:ably)?)\b", ConstraintKind::Recommendation, 0.6),
        mk(r"\b(?:before|after|prior to|once|until)\b", ConstraintKind::Ordering, 0.45),
    ]
});

static VERSION_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\bv\d+(?:\.\d+){0,3}(?:-[\w.]+)?\b|\b\d+\.\d+\.\d+(?:-[\w.]+)?\b").unwrap());
static UNIT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b\d+(?:[.,]\d+)?\s?(?:(?:milliseconds?|seconds?|minutes?|hours?|days?|bytes?|bits?|ohms?|ms|sec|min|kb|mb|gb|tb|khz|mhz|ghz|hz|mv|ma|kw|px|dpi|fps|rpm|kg|cm|mm|km|v|a|w|s|h|m)\b|%|°C|°F|Ω)").unwrap()
});
static DATE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\b\d{4}-\d{2}-\d{2}\b|\b\d{1,2}/\d{1,2}/\d{2,4}\b|\b(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Sept|Oct|Nov|Dec)[a-z]*\.? \d{1,2}(?:, \d{4})?\b").unwrap()
});
static HARDWARE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:ESP32(?:-\w+)?|ESP8266|STM32\w*|nRF\d+\w*|RP2040|ATmega\d+\w*|Raspberry Pi(?: \d\w*)?|Arduino \w+|RTX ?\d{3,4}|GTX ?\d{3,4}|Jetson \w+)\b").unwrap()
});
static TECH_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(?:\b(?:rust|python|javascript|typescript|java|kotlin|swift|golang|tokio|react|django|flask|tauri|node\.js|nodejs|windows|linux|macos|android|ios|tcp|udp|http2?|https|grpc|sql|postgres(?:ql)?|mysql|sqlite|docker|kubernetes|aws|azure|gcp|cuda|vulkan|wasm|unsafe|async|embedded)\b|c\+\+|c#)").unwrap()
});

const MAX_SENTENCE_CONSTRAINT_LEN: usize = 600;
const WHOLE_SCAN_MAX_BYTES: usize = 200_000;
const MAX_CANDIDATES_PER_WORD: usize = 500;

/// Content-word set used for lexical overlap: lowercase words, minus a small stoplist.
pub fn content_words(s: &str) -> HashSet<String> {
    // Polarity/auxiliary words are compared separately (see `is_prohibition`), so they are
    // excluded here; otherwise a reworded "Do not X" ("Prohibit X") would score poorly.
    const STOP: &[&str] = &[
        "a", "an", "the", "and", "or", "of", "to", "in", "on", "at", "for", "with", "is", "are", "be", "it", "this", "that", "i", "you",
        "we", "as", "by", "from", "so", "if", "then", "your", "my", "our", "please", "can", "will", "would", "also",
        "do", "does", "did", "dont", "don't",
    ];
    words_lower(s).into_iter().filter(|w| !STOP.contains(&w.as_str()) && !text::is_negation_word(w)).map(|w| stem(&w)).collect()
}

/// Very light stemmer (plural/gerund/past) so "reconnects"/"reconnect" match. Not linguistic.
pub fn stem(w: &str) -> String {
    if w.chars().any(|c| !c.is_ascii()) || w.len() <= 4 || w.chars().any(|c| c.is_ascii_digit()) {
        return w.to_string();
    }
    for suf in ["ing", "ed", "es", "s"] {
        if let Some(base) = w.strip_suffix(suf) {
            if base.len() >= 3 {
                return base.to_string();
            }
        }
    }
    w.to_string()
}

fn overlap(constraint_words: &HashSet<String>, sentence_words: &HashSet<String>) -> f32 {
    if constraint_words.is_empty() {
        return 0.0;
    }
    constraint_words.iter().filter(|w| sentence_words.contains(*w)).count() as f32 / constraint_words.len() as f32
}

fn is_prohibition(s: &str) -> bool {
    words_lower(s).iter().any(|w| text::is_negation_word(w))
}

/// Extract constraints from the ORIGINAL text. Fenced code is excluded from modal analysis
/// (a `must` in a code comment is not an instruction) but kept as protected segments elsewhere.
pub fn extract(original: &str) -> Vec<DetectedConstraint> {
    let mut found: Vec<DetectedConstraint> = Vec::new();
    let blocks = text::parse_blocks(&original.replace("\r\n", "\n"));
    // Offsets are relative to the CRLF-normalized text, which equals the original for LF input.
    // For CRLF input we re-locate by search below, so positions always index the original.
    let mut push = |text_: &str, kind: ConstraintKind, conf: f32, approx_start: usize| {
        let start = original.get(approx_start..).and_then(|tail| tail.find(text_)).map(|p| p + approx_start).or_else(|| original.find(text_)).unwrap_or(approx_start);
        let end = (start + text_.len()).min(original.len());
        let ambiguous = conf < 0.7;
        found.push(DetectedConstraint {
            id: 0,
            text: text_.to_string(),
            kind,
            confidence: conf,
            start,
            end,
            protected: true,
            ambiguous,
            preserved: false,
            validation: ValidationResult::Missing,
            overlap: 0.0,
        });
    };

    for b in blocks.iter().filter(|b| matches!(b.kind, BlockKind::Prose | BlockKind::Heading)) {
        for u in text::units(&b.text) {
            let s = u.text.trim();
            if s.is_empty() || s.len() > MAX_SENTENCE_CONSTRAINT_LEN {
                continue;
            }
            // Pick the strongest matching cue; precedence = declared order (prohibition first).
            let mut best: Option<(&Cue, f32)> = None;
            for cue in CUES.iter() {
                if cue.re.is_match(s) {
                    // "should" + "only" style combinations keep the first (strongest) kind.
                    if best.is_none() {
                        best = Some((cue, cue.confidence));
                    }
                }
            }
            if let Some((cue, conf)) = best {
                // Ordering words are very common in narrative; require a number or technical token to count.
                if cue.kind == ConstraintKind::Ordering && !(text::NUMBER_RE.is_match(s) || TECH_RE.is_match(s)) {
                    continue;
                }
                push(s, cue.kind, conf, b.start + u.start);
            }
        }
        for (re, kind, conf) in [
            (&*VERSION_RE, ConstraintKind::Version, 0.9),
            (&*UNIT_RE, ConstraintKind::NumberWithUnit, 0.8),
            (&*DATE_RE, ConstraintKind::Date, 0.8),
            (&*HARDWARE_RE, ConstraintKind::Hardware, 0.85),
            (&*TECH_RE, ConstraintKind::Technology, 0.7),
            (&*text::URL_RE, ConstraintKind::Url, 0.95),
            (&*text::INLINE_CODE_RE, ConstraintKind::CodeSnippet, 0.9),
        ] {
            for m in re.find_iter(&b.text) {
                push(m.as_str(), kind, conf, b.start + m.start());
            }
        }
        for m in text::PATH_RE.find_iter(&b.text) {
            // Avoid treating "and/or" style slashes or URL fragments as paths.
            let s = m.as_str();
            if s.len() >= 4 && !b.text[..m.start()].ends_with(':') && !b.text[..m.start()].ends_with('/') {
                push(s, ConstraintKind::Path, 0.8, b.start + m.start());
            }
        }
    }
    // De-duplicate identical (kind, text) pairs, keeping the first occurrence; sort by position.
    let mut seen: HashSet<(ConstraintKind, String)> = HashSet::new();
    found.retain(|c| seen.insert((c.kind, norm_key(&c.text))));
    found.sort_by_key(|c| c.start);
    for (i, c) in found.iter_mut().enumerate() {
        c.id = i;
    }
    found
}

fn is_sentence_kind(k: ConstraintKind) -> bool {
    matches!(
        k,
        ConstraintKind::Prohibition | ConstraintKind::Requirement | ConstraintKind::Exclusivity | ConstraintKind::Quantity | ConstraintKind::Ordering | ConstraintKind::Recommendation
    )
}

/// Validate each constraint against the final output. `removed_text` is the concatenation of
/// text the engine reported as intentionally removed; used only to explain misses.
pub fn validate(constraints: &mut [DetectedConstraint], output: &str) {
    let out_lc = output.to_lowercase();
    let out_units: Vec<String> = text::parse_blocks(&output.replace("\r\n", "\n"))
        .iter()
        .filter(|b| matches!(b.kind, BlockKind::Prose | BlockKind::Heading))
        .flat_map(|b| text::units(&b.text))
        .map(|u| u.text)
        .collect();
    // O(1) verbatim lookup; the whole-output substring scan below is only a fallback for misses.
    let out_unit_keys: HashSet<String> = out_units.iter().map(|u| norm_key(u)).collect();
    let mut out_key: Option<String> = None;
    type Index = (Vec<(HashSet<String>, bool)>, std::collections::HashMap<String, Vec<usize>>);
    let mut out_sentences: Option<Index> = None;

    for c in constraints.iter_mut() {
        if !is_sentence_kind(c.kind) {
            let present = output.contains(&c.text) || out_lc.contains(&c.text.to_lowercase());
            c.validation = if present { ValidationResult::Verbatim } else { ValidationResult::Missing };
            c.preserved = present;
            c.overlap = if present { 1.0 } else { 0.0 };
            continue;
        }
        let key = norm_key(&c.text);
        // The whole-output substring scan is O(n) per constraint, so it is skipped for big outputs;
        // those fall through to the indexed word-overlap check below.
        let in_output = out_unit_keys.contains(&key) || (output.len() <= WHOLE_SCAN_MAX_BYTES && out_key.get_or_insert_with(|| norm_key(output).replace('\n', " ")).contains(&key));
        if in_output {
            c.validation = ValidationResult::Verbatim;
            c.preserved = true;
            c.overlap = 1.0;
            continue;
        }
        let cw = content_words(&c.text);
        let neg = is_prohibition(&c.text);
        let mut best = 0.0f32;
        let (sentences, index) = out_sentences.get_or_insert_with(|| {
            let sents: Vec<(HashSet<String>, bool)> = out_units.iter().map(|u| (content_words(u), is_prohibition(u))).collect();
            let mut index: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
            for (i, (w, _)) in sents.iter().enumerate() {
                for word in w {
                    index.entry(word.clone()).or_default().push(i);
                }
            }
            (sents, index)
        });
        // Only sentences containing one of the constraint's two rarest words can reach 80% overlap
        // in practice; checking just those keeps validation near-linear on large inputs.
        let mut rare: Vec<(&String, usize)> = cw.iter().filter_map(|w| index.get(w).map(|v| (w, v.len()))).collect();
        rare.sort_by_key(|(_, n)| *n);
        for (w, _) in rare.iter().take(2) {
            for &i in index[*w].iter().take(MAX_CANDIDATES_PER_WORD) {
                let (sw, sneg) = &sentences[i];
                // A candidate with opposite polarity ("Use X" for "Do not use X") never counts.
                if neg == *sneg {
                    best = best.max(overlap(&cw, sw));
                }
            }
        }
        c.overlap = best;
        if best >= 0.8 && !cw.is_empty() {
            c.validation = ValidationResult::Heuristic;
            c.preserved = true;
        } else {
            c.validation = ValidationResult::Missing;
            c.preserved = false;
        }
    }
}

/// Conflict detection compares requirement sentences pairwise, so it only looks at the first
/// `MAX_CONFLICT_SENTENCES` of them to keep large documents fast.
pub const MAX_CONFLICT_SENTENCES: usize = 1500;

/// Flag pairs like "Use TCP." / "Do not use TCP." (same content, opposite polarity).
pub fn find_conflicts(constraints: &[DetectedConstraint]) -> Vec<(usize, usize)> {
    struct S {
        id: usize,
        neg: bool,
        words: HashSet<String>,
    }
    let sentences: Vec<S> = constraints
        .iter()
        .filter(|c| is_sentence_kind(c.kind))
        .take(MAX_CONFLICT_SENTENCES)
        .map(|c| S {
            id: c.id,
            neg: is_prohibition(&c.text),
            words: content_words(&c.text).into_iter().filter(|w| !matches!(w.as_str(), "must" | "should" | "use" | "do" | "never" | "always")).collect(),
        })
        .collect();
    let mut out = Vec::new();
    for (i, a) in sentences.iter().enumerate() {
        if a.words.is_empty() {
            continue;
        }
        for b in sentences.iter().skip(i + 1) {
            if a.neg == b.neg || b.words.is_empty() {
                continue;
            }
            // Containment (not Jaccard): extra words such as "the lead said" must not hide a clash.
            let inter = a.words.intersection(&b.words).count() as f32;
            let smaller = a.words.len().min(b.words.len());
            if (smaller >= 2 && inter / smaller as f32 >= 0.75) || (a.words == b.words && smaller >= 1) {
                out.push((a.id, b.id));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROMPT: &str = "Write a Rust program using Tokio. Do not use unsafe. It must work on Windows. Use TCP, not UDP. It should reconnect automatically. Do not use cloud services.";

    #[test]
    fn extracts_core_constraints_from_example() {
        let cs = extract(PROMPT);
        let has = |k: ConstraintKind, needle: &str| cs.iter().any(|c| c.kind == k && c.text.contains(needle));
        assert!(has(ConstraintKind::Prohibition, "Do not use unsafe"));
        assert!(has(ConstraintKind::Requirement, "must work on Windows"));
        assert!(has(ConstraintKind::Recommendation, "reconnect automatically"));
        assert!(has(ConstraintKind::Prohibition, "cloud services"));
        assert!(has(ConstraintKind::Technology, "Tokio"));
        assert!(cs.iter().all(|c| c.protected));
    }

    #[test]
    fn does_not_and_should_not_are_prohibitions() {
        for t in ["The program does not use unsafe code.", "It shouldn't allocate.", "Clients are not allowed to retry."] {
            assert!(extract(t).iter().any(|c| c.kind == ConstraintKind::Prohibition), "{t}");
        }
    }

    #[test]
    fn should_is_flagged_ambiguous() {
        let cs = extract("It should reconnect automatically.");
        assert!(cs[0].ambiguous);
    }

    #[test]
    fn positions_index_original() {
        let t = "Intro.\r\nYou must keep v1.2.3 and /etc/app.conf.";
        for c in extract(t) {
            assert_eq!(&t[c.start..c.end], c.text, "{c:?}");
        }
    }

    #[test]
    fn validation_verbatim_heuristic_and_missing() {
        let mut cs = extract("Do not use unsafe. It must work on Windows.");
        validate(&mut cs, "Do not use unsafe. It must work on Windows.");
        assert!(cs.iter().all(|c| c.preserved && c.validation == ValidationResult::Verbatim));

        let mut cs = extract("Do not use unsafe code anywhere.");
        validate(&mut cs, "Prohibit: unsafe code anywhere (never use).");
        let p = cs.iter().find(|c| c.kind == ConstraintKind::Prohibition).unwrap();
        assert!(p.preserved, "{p:?}");
        assert_eq!(p.validation, ValidationResult::Heuristic);

        let mut cs = extract("Do not use unsafe code anywhere.");
        validate(&mut cs, "Write a program.");
        assert!(cs.iter().any(|c| !c.preserved && c.validation == ValidationResult::Missing));
    }

    #[test]
    fn dropped_negation_is_not_accepted() {
        let mut cs = extract("Do not use unsafe code.");
        validate(&mut cs, "Use unsafe code.");
        let p = cs.iter().find(|c| c.kind == ConstraintKind::Prohibition).unwrap();
        assert!(!p.preserved);
    }

    #[test]
    fn detects_conflicting_requirements() {
        let cs = extract("You must use TCP. Do not use TCP.");
        assert!(!find_conflicts(&cs).is_empty());
    }

    #[test]
    fn conflict_detected_despite_extra_words_but_not_for_unrelated_pairs() {
        let cs = extract("You must use TCP for the transport layer. The team lead said do not use TCP for the transport layer.");
        assert!(!find_conflicts(&cs).is_empty());
        let cs = extract("You must use TCP for transport. Do not use cloud services for storage.");
        assert!(find_conflicts(&cs).is_empty());
    }

    #[test]
    fn code_blocks_are_not_scanned_for_modal_words() {
        let cs = extract("Hello.\n\n```\n// you must never do this\n```\n");
        assert!(cs.iter().all(|c| !c.text.contains("never do this")));
    }
}
