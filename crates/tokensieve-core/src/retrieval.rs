//! Lexical relevance ranking: BM25 with a light stemmer and phrase boost.
//!
//! IMPORTANT: this is keyword statistics. It has no semantic understanding: synonyms and
//! paraphrases that share no words with the query will not be found. The UI labels it
//! "Lexical BM25".

use crate::constraints::stem;
use crate::text::words_lower;
use std::collections::{HashMap, HashSet};

pub const METHOD: &str = "Lexical BM25 (k1=1.5, b=0.75) with light stemming and exact-phrase boost. Keyword-based; no semantic understanding.";

const STOP: &[&str] = &[
    "the", "a", "an", "and", "or", "of", "to", "in", "on", "at", "for", "with", "is", "are", "was", "were", "be", "it", "this", "that", "what", "which", "who",
    "how", "find", "show", "give", "me", "about", "all", "any", "from", "by", "as", "i", "you", "please", "concerning", "regarding", "identify", "list", "requirements", "requirement",
];

pub fn query_terms(query: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    words_lower(query)
        .into_iter()
        .filter(|w| !STOP.contains(&w.as_str()) && (w.chars().count() > 1 || w.chars().any(|c| c.is_ascii_digit())))
        .map(|w| stem(&w))
        .filter(|w| seen.insert(w.clone()))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relevance {
    High,
    Medium,
    Low,
    None,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Scored {
    pub score: f32,
    pub relevance: Relevance,
    pub matched_terms: Vec<String>,
}

/// Score each passage against the query. Relevance buckets are relative to the best score.
pub fn rank(passages: &[String], query: &str) -> Vec<Scored> {
    let terms = query_terms(query);
    let n = passages.len().max(1) as f32;
    let tokenized: Vec<Vec<String>> = passages.iter().map(|p| words_lower(p).into_iter().map(|w| stem(&w)).collect()).collect();
    let avgdl = (tokenized.iter().map(|t| t.len()).sum::<usize>() as f32 / n).max(1.0);
    let mut df: HashMap<&str, usize> = HashMap::new();
    for t in &tokenized {
        let set: HashSet<&str> = t.iter().map(|s| s.as_str()).collect();
        for term in &terms {
            if set.contains(term.as_str()) {
                *df.entry(term.as_str()).or_default() += 1;
            }
        }
    }
    let phrase = query.trim().to_lowercase();
    let mut scored: Vec<Scored> = Vec::with_capacity(passages.len());
    for (i, toks) in tokenized.iter().enumerate() {
        let dl = toks.len() as f32;
        let mut score = 0.0f32;
        let mut matched = Vec::new();
        for term in &terms {
            let tf = toks.iter().filter(|w| *w == term).count() as f32;
            if tf == 0.0 {
                continue;
            }
            let d = *df.get(term.as_str()).unwrap_or(&0) as f32;
            let idf = ((n - d + 0.5) / (d + 0.5) + 1.0).ln();
            score += idf * (tf * 2.5) / (tf + 1.5 * (0.25 + 0.75 * dl / avgdl));
            matched.push(term.clone());
        }
        if phrase.split_whitespace().count() >= 2 && passages[i].to_lowercase().contains(&phrase) {
            score *= 1.5;
        }
        scored.push(Scored { score, relevance: Relevance::None, matched_terms: matched });
    }
    let max = scored.iter().map(|s| s.score).fold(0.0f32, f32::max);
    for s in scored.iter_mut() {
        s.relevance = if s.score <= 0.0 || max <= 0.0 {
            Relevance::None
        } else if s.score >= 0.6 * max {
            Relevance::High
        } else if s.score >= 0.25 * max {
            Relevance::Medium
        } else {
            Relevance::Low
        };
    }
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_matching_passage_first() {
        let p = vec![
            "Grounding conductors must be copper and sized per table 4.".to_string(),
            "The lobby shall be painted white.".to_string(),
            "Testing of the grounding system occurs yearly.".to_string(),
        ];
        let r = rank(&p, "Find the requirements concerning electrical grounding");
        // BM25 length-normalizes, so the shorter matching passage may score slightly higher.
        assert!(r[0].score > r[1].score && r[2].score > r[1].score);
        assert_eq!(r[1].relevance, Relevance::None);
        assert!(matches!(r[0].relevance, Relevance::High | Relevance::Medium));
        assert!(matches!(r[2].relevance, Relevance::High | Relevance::Medium));
    }

    #[test]
    fn stemming_and_stopwords() {
        assert_eq!(query_terms("the Grounding conductors"), vec!["ground", "conductor"]);
    }

    #[test]
    fn empty_query_scores_nothing() {
        let r = rank(&["abc".to_string()], "the of");
        assert_eq!(r[0].relevance, Relevance::None);
    }
}
