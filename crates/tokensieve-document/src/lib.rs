//! Local document loading and question-focused extraction.
//!
//! Relevance ranking is lexical BM25 (see `tokensieve_core::retrieval`). It does not understand
//! meaning, and the extracted context is never guaranteed to contain every answer.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;
use tokensieve_core::retrieval::{self, Relevance};
use tokensieve_core::{boilerplate, RemovedSegment};

#[derive(Debug, Error)]
pub enum DocError {
    #[error("could not read file: {0}")]
    Io(#[from] std::io::Error),
    #[error("file is {size} bytes, above the configured limit of {limit} bytes")]
    TooLarge { size: u64, limit: u64 },
    #[error("unsupported file type: {0}")]
    Unsupported(String),
    #[error("the PDF could not be parsed: {0}")]
    Pdf(String),
    #[error("the file is not valid UTF-8 text")]
    NotUtf8,
    #[error("operation cancelled")]
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocKind {
    Pdf,
    Text,
    Markdown,
    Json,
    Csv,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub number: u32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub name: String,
    pub kind: DocKind,
    pub pages: Vec<Page>,
    pub bytes: usize,
    pub warnings: Vec<String>,
    /// Header/footer/page-number lines removed during loading (inspectable).
    pub removed_boilerplate: Vec<RemovedSegment>,
}

#[derive(Debug, Clone)]
pub struct LoadOptions {
    pub max_bytes: u64,
    pub strip_boilerplate: bool,
}

impl Default for LoadOptions {
    fn default() -> Self {
        Self { max_bytes: 100 * 1024 * 1024, strip_boilerplate: true }
    }
}

pub fn kind_from_name(name: &str) -> Option<DocKind> {
    let ext = name.rsplit('.').next()?.to_lowercase();
    match ext.as_str() {
        "pdf" => Some(DocKind::Pdf),
        "txt" | "text" | "log" => Some(DocKind::Text),
        "md" | "markdown" => Some(DocKind::Markdown),
        "json" => Some(DocKind::Json),
        "csv" | "tsv" => Some(DocKind::Csv),
        _ => None,
    }
}

pub fn load_path(path: &Path, opts: &LoadOptions, cancel: &AtomicBool) -> Result<Document, DocError> {
    let meta = std::fs::metadata(path)?;
    if meta.len() > opts.max_bytes {
        return Err(DocError::TooLarge { size: meta.len(), limit: opts.max_bytes });
    }
    let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "document".into());
    let bytes = std::fs::read(path)?;
    load_bytes(&name, &bytes, opts, cancel)
}

pub fn load_bytes(name: &str, bytes: &[u8], opts: &LoadOptions, cancel: &AtomicBool) -> Result<Document, DocError> {
    if bytes.len() as u64 > opts.max_bytes {
        return Err(DocError::TooLarge { size: bytes.len() as u64, limit: opts.max_bytes });
    }
    let kind = kind_from_name(name).ok_or_else(|| DocError::Unsupported(name.to_string()))?;
    let mut warnings = Vec::new();
    let raw_pages: Vec<String> = match kind {
        DocKind::Pdf => {
            let bytes_vec = bytes.to_vec();
            // pdf-extract can panic on malformed files; isolate that from the app.
            let res = std::panic::catch_unwind(move || pdf_extract::extract_text_from_mem_by_pages(&bytes_vec));
            match res {
                Ok(Ok(p)) => p,
                Ok(Err(e)) => return Err(DocError::Pdf(e.to_string())),
                Err(_) => return Err(DocError::Pdf("the PDF parser crashed on this file (it may be malformed or encrypted)".into())),
            }
        }
        _ => {
            let s = String::from_utf8(bytes.to_vec()).map_err(|_| DocError::NotUtf8)?;
            let s = s.trim_start_matches('\u{feff}').to_string();
            if s.contains('\x0c') {
                s.split('\x0c').map(str::to_string).collect()
            } else {
                vec![s]
            }
        }
    };
    if cancel.load(Ordering::Relaxed) {
        return Err(DocError::Cancelled);
    }
    let mut pages: Vec<String> = raw_pages.into_iter().map(|p| p.replace("\r\n", "\n").replace('\r', "\n")).collect();
    if kind == DocKind::Pdf {
        let chars: usize = pages.iter().map(|p| p.trim().chars().count()).sum();
        if chars < 20 * pages.len().max(1) {
            warnings.push("Very little text could be extracted. This PDF may be scanned images; OCR is not available in this version.".to_string());
        }
        warnings.push("PDF text is extracted without layout analysis: tables and multi-column pages may be flattened or interleaved.".to_string());
    }
    let mut removed = Vec::new();
    if opts.strip_boilerplate && pages.len() >= 3 && kind == DocKind::Pdf {
        let (clean, rem) = boilerplate::strip_repeated_page_lines(&pages);
        pages = clean;
        removed = rem;
    }
    Ok(Document {
        name: name.to_string(),
        kind,
        pages: pages.into_iter().enumerate().map(|(i, text)| Page { number: i as u32 + 1, text }).collect(),
        bytes: bytes.len(),
        warnings,
        removed_boilerplate: removed,
    })
}

// ---------------------------------------------------------------- segmentation

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Passage {
    pub id: usize,
    pub page: u32,
    pub heading: Option<String>,
    pub text: String,
    pub is_table: bool,
}

fn is_heading_line(line: &str) -> bool {
    use once_cell::sync::Lazy;
    use regex::Regex;
    static NUMBERED: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:\d+(?:\.\d+)*\.?|[A-Z]\.|[IVX]+\.)\s+\S").unwrap());
    static KEYWORD: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^(?:section|chapter|article|annex|appendix|part)\s+[\dA-Z]").unwrap());
    let t = line.trim();
    if t.is_empty() || t.chars().count() > 100 || t.ends_with('.') || t.ends_with(',') || t.ends_with(';') {
        return false;
    }
    if t.starts_with('#') {
        return true;
    }
    let letters: Vec<char> = t.chars().filter(|c| c.is_alphabetic()).collect();
    let all_caps = letters.len() >= 3 && letters.iter().all(|c| c.is_uppercase());
    (NUMBERED.is_match(t) && t.split_whitespace().count() <= 12) || KEYWORD.is_match(t) || all_caps
}

fn is_table_line(line: &str) -> bool {
    line.contains('|') && line.matches('|').count() >= 2 || line.contains('\t') || line.matches("  ").count() >= 2 && line.trim().len() > 8
}

pub fn segment(doc: &Document) -> Vec<Passage> {
    let mut out: Vec<Passage> = Vec::new();
    let mut heading: Option<String> = None;
    for page in &doc.pages {
        let mut buf: Vec<String> = Vec::new();
        let mut buf_table = false;
        let flush = |buf: &mut Vec<String>, table: bool, heading: &Option<String>, out: &mut Vec<Passage>| {
            if buf.is_empty() {
                return;
            }
            let text = if table { buf.join("\n") } else { buf.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ") };
            if !text.trim().is_empty() {
                out.push(Passage { id: out.len(), page: page.number, heading: heading.clone(), text, is_table: table });
            }
            buf.clear();
        };
        for line in page.text.lines() {
            if line.trim().is_empty() {
                flush(&mut buf, buf_table, &heading, &mut out);
                continue;
            }
            if is_heading_line(line) && doc.kind != DocKind::Csv && doc.kind != DocKind::Json {
                flush(&mut buf, buf_table, &heading, &mut out);
                heading = Some(line.trim().trim_start_matches('#').trim().to_string());
                continue;
            }
            let table = is_table_line(line);
            if !buf.is_empty() && table != buf_table {
                flush(&mut buf, buf_table, &heading, &mut out);
            }
            buf_table = table;
            buf.push(line.to_string());
            // PDFs often lack blank lines; cap passage size at a sentence end.
            let len: usize = buf.iter().map(|l| l.len()).sum();
            if !table && len >= 700 && line.trim_end().ends_with(['.', '!', '?', ':']) {
                flush(&mut buf, buf_table, &heading, &mut out);
            }
            if table && buf.len() >= 60 {
                flush(&mut buf, buf_table, &heading, &mut out);
            }
        }
        flush(&mut buf, buf_table, &heading, &mut out);
    }
    for (i, p) in out.iter_mut().enumerate() {
        p.id = i;
    }
    out
}

// ---------------------------------------------------------------- search

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub page: u32,
    pub snippet: String,
}

/// Case-insensitive literal search within pages.
pub fn search(doc: &Document, query: &str, limit: usize) -> Vec<SearchHit> {
    let q = query.trim().to_lowercase();
    let mut hits = Vec::new();
    if q.is_empty() {
        return hits;
    }
    for page in &doc.pages {
        let lower = page.text.to_lowercase();
        // `to_lowercase` can change byte lengths; only trust offsets when lengths match.
        let same_len = lower.len() == page.text.len();
        let mut from = 0;
        while let Some(pos) = lower[from..].find(&q) {
            let abs = from + pos;
            let snippet = if same_len {
                let s = page.text.floor_char_boundary(abs.saturating_sub(60));
                let e = page.text.ceil_char_boundary((abs + q.len() + 60).min(page.text.len()));
                page.text[s..e].replace('\n', " ")
            } else {
                page.text.chars().take(120).collect()
            };
            hits.push(SearchHit { page: page.number, snippet });
            if hits.len() >= limit {
                return hits;
            }
            from = abs + q.len().max(1);
        }
    }
    hits
}

// ---------------------------------------------------------------- extraction

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ExtractOptions {
    pub question: String,
    /// 1-based page numbers to consider; None = all pages.
    pub page_filter: Option<Vec<u32>>,
    pub context_before: usize,
    pub context_after: usize,
    pub include_low: bool,
    /// Optional token cap for the passages' text (estimated with `model_id`).
    pub token_budget: Option<usize>,
    pub model_id: String,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            question: String::new(),
            page_filter: None,
            context_before: 1,
            context_after: 1,
            include_low: false,
            token_budget: None,
            model_id: tokensieve_core::tokenizer::DEFAULT_MODEL.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoredPassage {
    pub passage: Passage,
    pub score: f32,
    pub relevance: Relevance,
    pub matched_terms: Vec<String>,
    pub included: bool,
    /// Included only as neighbouring context, not because it matched.
    pub context_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extraction {
    pub context_text: String,
    pub passages: Vec<ScoredPassage>,
    pub included_pages: Vec<u32>,
    pub omitted_pages: Vec<u32>,
    pub omitted_ranges: String,
    pub method: String,
    pub warnings: Vec<String>,
    pub tokens_considered: usize,
    pub tokens_context: usize,
}

pub fn format_ranges(pages: &[u32]) -> String {
    let mut v = pages.to_vec();
    v.sort_unstable();
    v.dedup();
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
            j += 1;
        }
        parts.push(if i == j { v[i].to_string() } else { format!("{}–{}", v[i], v[j]) });
        i = j + 1;
    }
    parts.join(", ")
}

fn label(r: Relevance) -> &'static str {
    match r {
        Relevance::High => "HIGH RELEVANCE",
        Relevance::Medium => "MEDIUM RELEVANCE",
        Relevance::Low => "LOW RELEVANCE",
        Relevance::None => "NO MATCH",
    }
}

pub fn extract(doc: &Document, opts: &ExtractOptions, progress: &dyn Fn(f32), cancel: &AtomicBool) -> Result<Extraction, DocError> {
    use tokensieve_core::tokenizer::estimate;
    let all = segment(doc);
    progress(0.3);
    if cancel.load(Ordering::Relaxed) {
        return Err(DocError::Cancelled);
    }
    let in_scope = |p: &Passage| opts.page_filter.as_ref().map(|f| f.contains(&p.page)).unwrap_or(true);
    let scoped: Vec<&Passage> = all.iter().filter(|p| in_scope(p)).collect();
    let texts: Vec<String> = scoped.iter().map(|p| p.text.clone()).collect();
    let scores = retrieval::rank(&texts, &opts.question);
    progress(0.7);
    if cancel.load(Ordering::Relaxed) {
        return Err(DocError::Cancelled);
    }
    let n = scoped.len();
    let mut include = vec![false; n];
    let mut context_only = vec![false; n];
    let mut warnings: Vec<String> = Vec::new();
    let min_ok = |r: Relevance| matches!(r, Relevance::High | Relevance::Medium) || (opts.include_low && r == Relevance::Low);

    // candidates by descending score, optionally capped by the token budget
    let mut order: Vec<usize> = (0..n).filter(|&i| min_ok(scores[i].relevance)).collect();
    order.sort_by(|&a, &b| scores[b].score.partial_cmp(&scores[a].score).unwrap_or(std::cmp::Ordering::Equal));
    let mut used = 0usize;
    for &i in &order {
        let t = estimate(&opts.model_id, &texts[i]).tokens;
        if let Some(b) = opts.token_budget {
            if used + t > b && used > 0 {
                warnings.push(format!("Token budget reached: lower-scoring matching passages were left out (budget {b} tokens)."));
                break;
            }
        }
        used += t;
        include[i] = true;
    }
    // neighbouring context (same page or adjacent), budget permitting
    let matched: Vec<usize> = (0..n).filter(|&i| include[i]).collect();
    for &i in &matched {
        let lo = i.saturating_sub(opts.context_before);
        let hi = (i + opts.context_after).min(n.saturating_sub(1));
        for j in lo..=hi {
            if !include[j] {
                let t = estimate(&opts.model_id, &texts[j]).tokens;
                if opts.token_budget.map(|b| used + t <= b).unwrap_or(true) {
                    include[j] = true;
                    context_only[j] = true;
                    used += t;
                }
            }
        }
    }
    if matched.is_empty() {
        warnings.push("No passage matched the question's keywords. Nothing was selected; try different wording (this ranking cannot match synonyms).".into());
    }
    warnings.push("Relevance is lexical (BM25 keyword statistics). It can miss passages that use different words, and the selection is not guaranteed to contain every answer.".into());

    let tokens_considered: usize = texts.iter().map(|t| estimate(&opts.model_id, t).tokens).sum();
    let mut scored: Vec<ScoredPassage> = Vec::with_capacity(n);
    for (i, p) in scoped.iter().enumerate() {
        scored.push(ScoredPassage { passage: (*p).clone(), score: scores[i].score, relevance: scores[i].relevance, matched_terms: scores[i].matched_terms.clone(), included: include[i], context_only: context_only[i] });
    }

    // Compose the context document in reading order.
    let scope_pages: Vec<u32> = match &opts.page_filter {
        Some(f) => {
            let mut v: Vec<u32> = f.iter().copied().filter(|p| doc.pages.iter().any(|d| d.number == *p)).collect();
            v.sort_unstable();
            v.dedup();
            v
        }
        None => doc.pages.iter().map(|p| p.number).collect(),
    };
    let mut included_pages: Vec<u32> = scored.iter().filter(|s| s.included).map(|s| s.passage.page).collect();
    included_pages.sort_unstable();
    included_pages.dedup();
    let omitted_pages: Vec<u32> = scope_pages.iter().copied().filter(|p| !included_pages.contains(p)).collect();
    let omitted_ranges = format_ranges(&omitted_pages);

    let mut ctx = String::new();
    ctx.push_str(&format!("DOCUMENT: {}\n\nQUESTION:\n{}\n\n", doc.name, opts.question.trim()));
    let mut last_heading: Option<String> = None;
    for s in scored.iter().filter(|s| s.included) {
        let tag = if s.context_only { "CONTEXT" } else { label(s.relevance) };
        ctx.push_str(&format!("PAGE {} — {}:\n", s.passage.page, tag));
        if s.passage.heading != last_heading {
            if let Some(h) = &s.passage.heading {
                ctx.push_str(&format!("[{h}]\n"));
            }
            last_heading = s.passage.heading.clone();
        }
        ctx.push_str(&s.passage.text);
        ctx.push_str("\n\n");
    }
    if omitted_pages.is_empty() {
        ctx.push_str("OMITTED: none (all pages in scope contributed at least one passage).\n");
    } else {
        ctx.push_str(&format!("OMITTED PAGES (no selected passage): {}\n", omitted_ranges));
    }
    ctx.push_str("NOTE: Selected by keyword relevance; other pages may also contain relevant information.\n");
    let tokens_context = estimate(&opts.model_id, &ctx).tokens;
    if !matched.is_empty() && tokens_context >= tokens_considered {
        warnings.push(format!(
            "The selected context ({tokens_context} tokens) is not smaller than the text in scope ({tokens_considered} tokens): labels and neighbouring passages add overhead. For a document this small, sending it whole (or reducing context passages in Settings) is cheaper."
        ));
    }
    progress(1.0);
    Ok(Extraction {
        context_text: ctx,
        passages: scored,
        included_pages,
        omitted_pages,
        omitted_ranges,
        method: retrieval::METHOD.to_string(),
        warnings,
        tokens_considered,
        tokens_context,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_doc(t: &str) -> Document {
        load_bytes("a.txt", t.as_bytes(), &LoadOptions::default(), &AtomicBool::new(false)).unwrap()
    }

    #[test]
    fn ranges_format() {
        assert_eq!(format_ranges(&[1, 2, 3, 5, 7, 8]), "1–3, 5, 7–8");
        assert_eq!(format_ranges(&[]), "");
    }

    #[test]
    fn rejects_unsupported_oversize_and_bad_utf8() {
        let c = AtomicBool::new(false);
        assert!(matches!(load_bytes("x.exe", b"a", &LoadOptions::default(), &c), Err(DocError::Unsupported(_))));
        assert!(matches!(load_bytes("x.txt", b"abcdef", &LoadOptions { max_bytes: 3, strip_boilerplate: true }, &c), Err(DocError::TooLarge { .. })));
        assert!(matches!(load_bytes("x.txt", &[0xff, 0xfe, 0xfa], &LoadOptions::default(), &c), Err(DocError::NotUtf8)));
    }

    #[test]
    fn corrupt_pdf_is_an_error_not_a_crash() {
        let c = AtomicBool::new(false);
        assert!(matches!(load_bytes("x.pdf", b"%PDF-1.4 garbage", &LoadOptions::default(), &c), Err(DocError::Pdf(_))));
    }

    #[test]
    fn cancellation_is_honoured() {
        let c = AtomicBool::new(true);
        assert!(matches!(load_bytes("x.txt", b"hello", &LoadOptions::default(), &c), Err(DocError::Cancelled)));
        let d = text_doc("hello");
        assert!(matches!(extract(&d, &ExtractOptions { question: "hello".into(), ..Default::default() }, &|_| {}, &c), Err(DocError::Cancelled)));
    }

    #[test]
    fn segments_headings_and_tables() {
        let d = text_doc("1. GROUNDING\n\nConductors must be bonded.\n\n| a | b |\n| 1 | 2 |\n\n2. LIGHTING\n\nLamps.");
        let p = segment(&d);
        assert_eq!(p[0].heading.as_deref(), Some("1. GROUNDING"));
        assert!(p.iter().any(|x| x.is_table && x.text.contains("| 1 | 2 |")));
        assert_eq!(p.last().unwrap().heading.as_deref(), Some("2. LIGHTING"));
    }

    #[test]
    fn search_finds_case_insensitive_with_snippet() {
        let d = text_doc("The Grounding system. More text about grounding here.");
        let h = search(&d, "GROUNDING", 10);
        assert_eq!(h.len(), 2);
        assert!(h[0].snippet.contains("Grounding"));
    }

    #[test]
    fn extraction_selects_relevant_and_lists_omissions() {
        let mut t = String::new();
        for i in 0..6 {
            t.push_str(&format!("Cafeteria menu item {i} soup and bread served daily.\n\n"));
        }
        t.push_str("Grounding conductors must be copper and bonded to the panel enclosure.\n\n");
        for i in 0..6 {
            t.push_str(&format!("Parking rule {i} bicycles and cars park outside.\n\n"));
        }
        let d = text_doc(&t);
        let e = extract(&d, &ExtractOptions { question: "electrical grounding conductors".into(), context_before: 0, context_after: 0, ..Default::default() }, &|_| {}, &AtomicBool::new(false)).unwrap();
        let inc: Vec<_> = e.passages.iter().filter(|p| p.included).collect();
        assert_eq!(inc.len(), 1);
        assert!(inc[0].passage.text.contains("Grounding conductors"));
        assert!(e.context_text.contains("HIGH RELEVANCE"));
        assert!(e.context_text.contains("lexical") || e.method.contains("Lexical"));
        assert!(e.tokens_context > 0);
        // every non-included passage is still available for inspection
        assert_eq!(e.passages.len(), 13);
    }

    #[test]
    fn page_filter_limits_scope() {
        let d = text_doc("Alpha grounding page one.\x0cBeta grounding page two.\x0cGamma page three.");
        assert_eq!(d.pages.len(), 3);
        let e = extract(&d, &ExtractOptions { question: "grounding".into(), page_filter: Some(vec![2, 3]), context_before: 0, context_after: 0, ..Default::default() }, &|_| {}, &AtomicBool::new(false)).unwrap();
        assert_eq!(e.included_pages, vec![2]);
        assert_eq!(e.omitted_pages, vec![3]);
        assert!(!e.context_text.contains("Alpha"));
    }

    #[test]
    fn warns_when_context_is_not_smaller_than_source() {
        let d = text_doc("Grounding rule one.\n\nGrounding rule two.\n\nOther.");
        let e = extract(&d, &ExtractOptions { question: "grounding".into(), ..Default::default() }, &|_| {}, &AtomicBool::new(false)).unwrap();
        assert!(e.tokens_context >= e.tokens_considered);
        assert!(e.warnings.iter().any(|w| w.contains("not smaller")));
    }

    #[test]
    fn no_match_warns_and_selects_nothing() {
        let d = text_doc("apples and pears");
        let e = extract(&d, &ExtractOptions { question: "quantum".into(), ..Default::default() }, &|_| {}, &AtomicBool::new(false)).unwrap();
        assert!(e.included_pages.is_empty());
        assert!(e.warnings.iter().any(|w| w.contains("No passage matched")));
    }

    #[test]
    fn token_budget_is_respected() {
        let t = (0..20).map(|i| format!("Grounding rule {i}: conductors must be bonded and tested regularly according to table {i}.")).collect::<Vec<_>>().join("\n\n");
        let d = text_doc(&t);
        let e = extract(&d, &ExtractOptions { question: "grounding conductors".into(), token_budget: Some(60), context_before: 0, context_after: 0, ..Default::default() }, &|_| {}, &AtomicBool::new(false)).unwrap();
        let used: usize = e.passages.iter().filter(|p| p.included).map(|p| tokensieve_core::tokenizer::estimate("openai-o200k", &p.passage.text).tokens).sum();
        assert!(used <= 60 + 40 && e.passages.iter().filter(|p| p.included).count() < 20, "{used}");
    }
}
