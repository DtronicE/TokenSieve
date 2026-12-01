//! Repeated page header/footer and page-number detection for paginated text.

use crate::types::{RemovalKind, RemovedSegment};
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashMap;

static PAGE_NUM: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^\s*(?:[-–—]\s*)?(?:page\s+)?\d{1,5}(?:\s*(?:of|/)\s*\d{1,5})?(?:\s*[-–—])?\s*$").unwrap()
});
static PAGE_MARK: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)(?:^(?:page|pg\.?|p\.)\s*\d+(?:\s*(?:of|/)\s*\d+)?|(?:page|pg\.?|p\.)\s*\d+(?:\s*(?:of|/)\s*\d+)?\s*$)").unwrap());

const EDGE_LINES: usize = 3;

fn key(line: &str) -> String {
    // Only explicit "page N [of M]" markers at the start or end of a line are digit-masked, so headings such as "Section 3" and
    // "Section 4" stay distinct and are never mistaken for a repeated header.
    PAGE_MARK.replace_all(&line.trim().to_lowercase(), "page #").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Remove lines that repeat in the first/last few lines of many pages, plus bare page numbers.
/// Returns cleaned pages and one aggregated `RemovedSegment` per distinct removed pattern.
pub fn strip_repeated_page_lines(pages: &[String]) -> (Vec<String>, Vec<RemovedSegment>) {
    let n = pages.len();
    if n < 3 {
        return (pages.to_vec(), Vec::new());
    }
    let threshold = ((n as f32) * 0.4).ceil().max(3.0) as usize;
    let page_lines: Vec<Vec<&str>> = pages.iter().map(|p| p.split('\n').collect()).collect();

    let edge_indices = |lines: &Vec<&str>| -> Vec<usize> {
        let non_empty: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| !l.trim().is_empty()).map(|(i, _)| i).collect();
        let mut idx: Vec<usize> = non_empty.iter().take(EDGE_LINES).copied().collect();
        idx.extend(non_empty.iter().rev().take(EDGE_LINES).copied());
        idx.sort_unstable();
        idx.dedup();
        idx
    };

    let mut counts: HashMap<String, usize> = HashMap::new();
    for lines in &page_lines {
        let mut keys: Vec<String> = edge_indices(lines).into_iter().map(|i| key(lines[i])).collect();
        keys.sort();
        keys.dedup();
        for k in keys {
            *counts.entry(k).or_default() += 1;
        }
    }
    let mut cleaned = Vec::with_capacity(n);
    let mut agg: HashMap<String, (String, usize)> = HashMap::new();
    for lines in &page_lines {
        let edges = edge_indices(lines);
        let mut drop = vec![false; lines.len()];
        for &i in &edges {
            let l = lines[i];
            let k = key(l);
            let is_num = PAGE_NUM.is_match(l);
            let repeated = counts.get(&k).copied().unwrap_or(0) >= threshold && k.chars().any(|c| c.is_alphabetic()) && l.trim().chars().count() <= 120;
            if is_num || repeated {
                drop[i] = true;
                let label = if is_num { "<page number>".to_string() } else { k.clone() };
                let e = agg.entry(label).or_insert_with(|| (l.trim().to_string(), 0));
                e.1 += 1;
            }
        }
        cleaned.push(lines.iter().enumerate().filter(|(i, _)| !drop[*i]).map(|(_, l)| *l).collect::<Vec<_>>().join("\n").trim_matches('\n').to_string());
    }
    let mut removed: Vec<RemovedSegment> = agg
        .into_iter()
        .map(|(label, (example, count))| RemovedSegment {
            kind: RemovalKind::Boilerplate,
            text: example,
            replacement: None,
            reason: if label == "<page number>" { format!("Page number line removed from {count} page(s)") } else { format!("Repeated header/footer line removed from {count} page(s)") },
        })
        .collect();
    removed.sort_by(|a, b| a.reason.cmp(&b.reason));
    (cleaned, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> Vec<String> {
        (1..=6).map(|i| format!("ACME Electrical Standard\nSection body text for page {i} about wiring.\nMore content {i}.\nPage {i} of 6")).collect()
    }

    #[test]
    fn strips_repeating_headers_and_page_numbers_only() {
        let (c, r) = strip_repeated_page_lines(&pages());
        assert!(c.iter().all(|p| !p.contains("ACME") && !p.contains(" of 6")));
        assert!(c[2].contains("Section body text for page 3"));
        assert!(!r.is_empty());
    }

    #[test]
    fn too_few_pages_is_noop() {
        let p = vec!["a".to_string(), "b".to_string()];
        assert_eq!(strip_repeated_page_lines(&p).0, p);
    }

    #[test]
    fn unique_first_lines_are_kept() {
        let p: Vec<String> = (1..=5).map(|i| format!("Section {i}\nbody {i} text here")).collect();
        let (c, _) = strip_repeated_page_lines(&p);
        assert_eq!(c, p);
    }
}
