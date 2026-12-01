//! Strategies for structured inputs: JSON, CSV, logs. Code input is passed through.

use crate::normalize::normalize_line_endings;
use crate::types::*;
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{Map, Value};
use std::collections::HashSet;

pub struct Outcome {
    pub text: String,
    pub warnings: Vec<OptimizationWarning>,
}

// ---------- JSON ----------

fn strip_nulls(v: &mut Value, count: &mut usize) {
    match v {
        Value::Object(m) => {
            let before = m.len();
            m.retain(|_, x| !x.is_null());
            *count += before - m.len();
            for x in m.values_mut() {
                strip_nulls(x, count);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| strip_nulls(x, count)),
        _ => {}
    }
}

fn is_scalar(v: &Value) -> bool {
    !matches!(v, Value::Object(_) | Value::Array(_))
}

/// Convert an array of >=3 uniform, flat objects into {"columns":[..],"rows":[[..]]}.
fn to_columnar(arr: &[Value]) -> Option<Value> {
    if arr.len() < 3 {
        return None;
    }
    let first = arr[0].as_object()?;
    let cols: Vec<String> = first.keys().cloned().collect();
    if cols.is_empty() {
        return None;
    }
    let mut rows = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item.as_object()?;
        if o.len() != cols.len() || !o.keys().zip(cols.iter()).all(|(a, b)| a == b) || !o.values().all(is_scalar) {
            return None;
        }
        rows.push(Value::Array(o.values().cloned().collect()));
    }
    let mut m = Map::new();
    m.insert("columns".into(), Value::Array(cols.into_iter().map(Value::String).collect()));
    m.insert("rows".into(), Value::Array(rows));
    Some(Value::Object(m))
}

fn from_columnar(v: &Value) -> Option<Vec<Value>> {
    let o = v.as_object()?;
    if o.len() != 2 {
        return None;
    }
    let cols = o.get("columns")?.as_array()?;
    let rows = o.get("rows")?.as_array()?;
    let mut out = Vec::new();
    for r in rows {
        let r = r.as_array()?;
        let mut m = Map::new();
        for (c, val) in cols.iter().zip(r.iter()) {
            m.insert(c.as_str()?.to_string(), val.clone());
        }
        out.push(Value::Object(m));
    }
    Some(out)
}

fn columnarize(v: &mut Value, converted: &mut usize, depth: usize) {
    match v {
        Value::Array(a) => {
            if let Some(c) = to_columnar(a) {
                if from_columnar(&c).as_deref() == Some(a.as_slice()) {
                    *v = c;
                    *converted += 1;
                    return;
                }
            }
            if depth < 2 {
                a.iter_mut().for_each(|x| columnarize(x, converted, depth + 1));
            }
        }
        Value::Object(m) => {
            if depth < 2 {
                m.values_mut().for_each(|x| columnarize(x, converted, depth + 1));
            }
        }
        _ => {}
    }
}

pub fn json(text: &str, mode: Mode, removed: &mut Vec<RemovedSegment>) -> Outcome {
    let mut warnings = Vec::new();
    let original: Value = match serde_json::from_str(text.trim()) {
        Ok(v) => v,
        Err(e) => {
            warnings.push(OptimizationWarning::new(Severity::Warning, format!("Input looked like JSON but did not parse ({e}); returned unchanged.")));
            return Outcome { text: text.to_string(), warnings };
        }
    };
    let mut v = original.clone();
    if mode == Mode::Aggressive {
        let mut nulls = 0;
        strip_nulls(&mut v, &mut nulls);
        if nulls > 0 {
            removed.push(RemovedSegment {
                kind: RemovalKind::Structure,
                text: format!("{nulls} object member(s) with null values"),
                replacement: None,
                reason: "Null-valued JSON members removed".into(),
            });
            warnings.push(OptimizationWarning::new(Severity::Warning, format!("{nulls} null-valued member(s) were removed; \"null\" may have meant 'explicitly empty', not 'absent'.")));
        }
        let mut conv = 0;
        columnarize(&mut v, &mut conv, 0);
        if conv > 0 {
            removed.push(RemovedSegment {
                kind: RemovalKind::Structure,
                text: format!("{conv} array(s) of uniform objects"),
                replacement: Some("{\"columns\":[...],\"rows\":[[...]]}".into()),
                reason: "Arrays of uniform flat objects converted to columns/rows (lossless, verified by re-expansion)".into(),
            });
            warnings.push(OptimizationWarning::new(Severity::Info, "JSON shape changed: uniform object arrays are now {columns, rows}. Tell the model about the format if it matters."));
        }
    }
    let out = serde_json::to_string(&v).unwrap_or_else(|_| text.to_string());
    if mode != Mode::Aggressive && serde_json::from_str::<Value>(&out).ok().as_ref() != Some(&original) {
        warnings.push(OptimizationWarning::new(Severity::Error, "JSON minification failed its round-trip check; original returned."));
        return Outcome { text: text.to_string(), warnings };
    }
    Outcome { text: out, warnings }
}

// ---------- CSV ----------

pub fn csv(text: &str, mode: Mode, removed: &mut Vec<RemovedSegment>) -> Outcome {
    let t = normalize_line_endings(text);
    let mut warnings = Vec::new();
    if t.contains('"') {
        warnings.push(OptimizationWarning::new(Severity::Info, "CSV contains quoted fields; only line endings were normalized to avoid corrupting multi-line cells."));
        return Outcome { text: t, warnings };
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for (i, line) in t.split('\n').enumerate() {
        let l = line.trim_end();
        if l.trim().is_empty() {
            continue;
        }
        if mode == Mode::Aggressive && i > 0 && !seen.insert(l.to_string()) {
            removed.push(RemovedSegment { kind: RemovalKind::DuplicateRow, text: l.to_string(), replacement: None, reason: "Exact duplicate CSV row".into() });
            continue;
        }
        seen.insert(l.to_string());
        out.push(l.to_string());
    }
    if mode == Mode::Aggressive && removed.iter().any(|r| r.kind == RemovalKind::DuplicateRow) {
        warnings.push(OptimizationWarning::new(Severity::Warning, "Duplicate rows were removed; if row counts matter to your task, keep them."));
    }
    Outcome { text: out.join("\n"), warnings }
}

// ---------- Logs ----------

static CRITICAL: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:error|fatal|panic(?:ked)?|exception|traceback|critical|failed|failure|segfault|caused by|assert(?:ion)?|stack backtrace)\b|^\s+at\s|^\s*File\s+\x22|^\s+\d+:\s|^thread\s").unwrap()
});
static NOISE_LEVEL: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b(?:DEBUG|TRACE)\b").unwrap());
static VOLATILE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d{2}:?\d{2})?|\b\d{2}:\d{2}:\d{2}(?:[.,]\d+)?|0x[0-9a-fA-F]+|\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b|\d+").unwrap()
});

fn template(line: &str) -> String {
    VOLATILE.replace_all(line, "#").to_string()
}

pub fn log(text: &str, mode: Mode, objective: Option<&str>, removed: &mut Vec<RemovedSegment>) -> Outcome {
    let t = normalize_line_endings(text);
    let lines: Vec<&str> = t.split('\n').map(|l| l.trim_end()).filter(|l| !l.is_empty()).collect();
    let mut warnings = Vec::new();

    // Aggressive: drop non-critical noise lines (DEBUG/TRACE, or unrelated to the objective).
    let terms = objective.map(crate::retrieval::query_terms).unwrap_or_default();
    let mut keep = vec![true; lines.len()];
    if mode == Mode::Aggressive {
        let mut dropped = 0usize;
        for (i, l) in lines.iter().enumerate() {
            if CRITICAL.is_match(l) {
                continue;
            }
            let lower = l.to_lowercase();
            let relevant = !terms.is_empty() && terms.iter().any(|w| lower.contains(w.as_str()));
            let noisy = NOISE_LEVEL.is_match(l);
            let objective_irrelevant = !terms.is_empty() && !relevant;
            if (noisy && !relevant) || objective_irrelevant {
                keep[i] = false;
                dropped += 1;
            }
        }
        // keep one line of context around kept critical/relevant lines
        for i in 0..lines.len() {
            if !keep[i] && ((i > 0 && keep[i - 1] && (CRITICAL.is_match(lines[i - 1]))) ) {
                keep[i] = true;
                dropped -= 1;
            }
        }
        if dropped > 0 {
            let removed_lines: Vec<&str> = lines.iter().zip(&keep).filter(|(_, k)| !**k).map(|(l, _)| *l).collect();
            for chunk in removed_lines.chunks(50) {
                removed.push(RemovedSegment {
                    kind: RemovalKind::LowRelevance,
                    text: chunk.join("\n"),
                    replacement: None,
                    reason: if terms.is_empty() { "DEBUG/TRACE log lines removed".into() } else { "Log lines without objective terms and not errors".into() },
                });
            }
            warnings.push(OptimizationWarning::new(Severity::Warning, format!("{dropped} log line(s) were dropped. Errors, stack frames and lines matching the objective were kept.")));
        }
    }
    let kept: Vec<&str> = lines.iter().zip(&keep).filter(|(_, k)| **k).map(|(l, _)| *l).collect();

    // Collapse consecutive repeats.
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < kept.len() {
        // exact consecutive duplicates (all modes)
        let mut j = i + 1;
        while j < kept.len() && kept[j] == kept[i] {
            j += 1;
        }
        let exact = j - i;
        if exact >= 3 {
            out.push(format!("{} [×{}]", kept[i], exact));
            removed.push(RemovedSegment {
                kind: RemovalKind::RepeatedLogLine,
                text: kept[i + 1..j].join("\n"),
                replacement: Some(format!("{} [×{}]", kept[i], exact)),
                reason: "Identical consecutive log lines collapsed".into(),
            });
            i = j;
            continue;
        }
        // same template (differ only in timestamps/numbers/ids); skip critical lines
        if mode != Mode::Safe && !CRITICAL.is_match(kept[i]) {
            let tpl = template(kept[i]);
            let mut k = i + 1;
            while k < kept.len() && !CRITICAL.is_match(kept[k]) && template(kept[k]) == tpl {
                k += 1;
            }
            let n = k - i;
            if n >= 3 {
                out.push(format!("{} [+{} similar line(s) differing only in numbers/timestamps/ids]", kept[i], n - 1));
                removed.push(RemovedSegment {
                    kind: RemovalKind::RepeatedLogLine,
                    text: kept[i + 1..k].join("\n"),
                    replacement: None,
                    reason: "Log lines identical apart from numbers/timestamps/ids collapsed (differing values are not kept)".into(),
                });
                i = k;
                continue;
            }
        }
        out.push(kept[i].to_string());
        i += 1;
    }
    if removed.iter().any(|r| r.reason.contains("apart from numbers")) {
        warnings.push(OptimizationWarning::new(Severity::Warning, "Near-identical log lines were collapsed; the individual timestamps/numbers/ids of the collapsed lines are not in the output (see removed list)."));
    }
    Outcome { text: out.join("\n"), warnings }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_minify_is_lossless_and_preserves_order_and_numbers() {
        let src = "{\n  \"z\": 1.50,\n  \"a\": [1, 2,   3],\n  \"big\": 123456789012345678901234567890,\n  \"u\": \"héllo مرحبا\"\n}";
        let mut r = vec![];
        let o = json(src, Mode::Safe, &mut r);
        assert_eq!(o.text, "{\"z\":1.50,\"a\":[1,2,3],\"big\":123456789012345678901234567890,\"u\":\"héllo مرحبا\"}");
    }

    #[test]
    fn json_aggressive_columnar_roundtrips() {
        let src = r#"[{"id":1,"n":"a"},{"id":2,"n":"b"},{"id":3,"n":"c"}]"#;
        let mut r = vec![];
        let o = json(src, Mode::Aggressive, &mut r);
        assert_eq!(o.text, r#"{"columns":["id","n"],"rows":[[1,"a"],[2,"b"],[3,"c"]]}"#);
        assert!(o.warnings.iter().any(|w| w.message.contains("shape")));
    }

    #[test]
    fn json_aggressive_null_removal_warns() {
        let mut r = vec![];
        let o = json(r#"{"a":null,"b":1}"#, Mode::Aggressive, &mut r);
        assert_eq!(o.text, r#"{"b":1}"#);
        assert!(o.warnings.iter().any(|w| w.severity == Severity::Warning));
    }

    #[test]
    fn invalid_json_returned_unchanged() {
        let mut r = vec![];
        let o = json("{oops", Mode::Safe, &mut r);
        assert_eq!(o.text, "{oops");
    }

    #[test]
    fn csv_tidy_and_quoted_is_left_alone() {
        let mut r = vec![];
        let o = csv("a,b  \n\n1,2\n1,2\n", Mode::Safe, &mut r);
        assert_eq!(o.text, "a,b\n1,2\n1,2");
        let o = csv("a,b\n1,2\n1,2\n", Mode::Aggressive, &mut r);
        assert_eq!(o.text, "a,b\n1,2");
        let o = csv("a,b\n\"x\n\ny\",2\n", Mode::Aggressive, &mut r);
        assert!(o.text.contains("x\n\ny"));
    }

    #[test]
    fn log_collapses_repeats_but_keeps_errors_and_traces() {
        let src = "INFO tick\nINFO tick\nINFO tick\nINFO tick\nERROR boom at /src/main.rs:10\n    at foo (bar.js:1)\n2024-01-01 10:00:01 INFO req 1 ok\n2024-01-01 10:00:02 INFO req 2 ok\n2024-01-01 10:00:03 INFO req 3 ok";
        let mut r = vec![];
        let o = log(src, Mode::Balanced, None, &mut r);
        assert!(o.text.contains("INFO tick [×4]"));
        assert!(o.text.contains("ERROR boom at /src/main.rs:10"));
        assert!(o.text.contains("    at foo (bar.js:1)") || o.text.contains("at foo (bar.js:1)"));
        assert!(o.text.contains("similar line"));
    }

    #[test]
    fn log_aggressive_drops_debug_but_never_errors() {
        let src = "DEBUG a\nDEBUG b\nINFO ok\nERROR failed DEBUG\n";
        let mut r = vec![];
        let o = log(src, Mode::Aggressive, None, &mut r);
        assert!(!o.text.contains("DEBUG a"));
        assert!(o.text.contains("ERROR failed"));
    }
}
