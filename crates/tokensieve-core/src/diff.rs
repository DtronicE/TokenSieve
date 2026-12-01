//! Word-level diff for the compare view.

use crate::types::{DiffOp, DiffSegment};
use similar::{Algorithm, ChangeTag, TextDiff};
use std::time::Duration;

const WORD_DIFF_MAX_CHARS: usize = 400_000;

pub fn diff(original: &str, optimized: &str) -> Vec<DiffSegment> {
    let mut segs: Vec<DiffSegment> = Vec::new();
    let mut push = |op: DiffOp, text: &str| {
        if let Some(last) = segs.last_mut() {
            if last.op == op {
                last.text.push_str(text);
                return;
            }
        }
        segs.push(DiffSegment { op, text: text.to_string() });
    };
    let td = {
        let mut cfg = TextDiff::configure();
        cfg.algorithm(Algorithm::Myers).timeout(Duration::from_millis(1500));
        if original.len() + optimized.len() > WORD_DIFF_MAX_CHARS {
            cfg.diff_lines(original, optimized)
        } else {
            cfg.diff_words(original, optimized)
        }
    };
    for c in td.iter_all_changes() {
        let op = match c.tag() {
            ChangeTag::Equal => DiffOp::Equal,
            ChangeTag::Delete => DiffOp::Delete,
            ChangeTag::Insert => DiffOp::Insert,
        };
        push(op, c.value());
    }
    segs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconstructs_both_sides() {
        let a = "Please write the code in order to test it.";
        let b = "Write the code to test it.";
        let d = diff(a, b);
        let left: String = d.iter().filter(|s| s.op != DiffOp::Insert).map(|s| s.text.as_str()).collect();
        let right: String = d.iter().filter(|s| s.op != DiffOp::Delete).map(|s| s.text.as_str()).collect();
        assert_eq!(left, a);
        assert_eq!(right, b);
        assert!(d.iter().any(|s| s.op == DiffOp::Delete));
    }

    #[test]
    fn identical_is_single_equal() {
        let d = diff("same text", "same text");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].op, DiffOp::Equal);
    }
}
