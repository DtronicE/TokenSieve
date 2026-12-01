//! Low-level text utilities: patterns, masking, blocks and sentence units.

use once_cell::sync::Lazy;
use regex::Regex;
use std::ops::Range;

pub static URL_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"https?://[^\s<>"'`)\]]+[^\s<>"'`)\].,;:!?]|www\.[^\s<>"'`)\]]+[^\s<>"'`)\].,;:!?]"#).unwrap());
pub static EMAIL_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}").unwrap());
pub static PATH_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"[A-Za-z]:\\[^\s"'<>|]+|(?:~|\.{1,2})?/[\w.\-@+]+(?:/[\w.\-@+]+)*|\b[\w\-]+(?:/[\w\-]+)*/[\w\-]+\.\w{1,6}\b"#).unwrap()
});
pub static INLINE_CODE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"`[^`\n]+`").unwrap());
pub static MATH_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"[\w.()\[\]]+\s?(?:=|≤|≥|≠|≈|\^|∑|∫|√|±)\s?[\w.()\[\]]+|\$[^$\n]+\$").unwrap()
});
pub static NUMBER_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\d+(?:[.,]\d+)*").unwrap());

/// Spans that rewrites must never touch.
pub fn protected_spans(text: &str) -> Vec<Range<usize>> {
    let mut spans: Vec<Range<usize>> = Vec::new();
    for re in [&*INLINE_CODE_RE, &*URL_RE, &*EMAIL_RE, &*PATH_RE, &*MATH_RE] {
        for m in re.find_iter(text) {
            spans.push(m.start()..m.end());
        }
    }
    spans.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    let mut merged: Vec<Range<usize>> = Vec::new();
    for s in spans {
        match merged.last_mut() {
            Some(last) if s.start <= last.end => {
                if s.end > last.end {
                    last.end = s.end;
                }
            }
            _ => merged.push(s),
        }
    }
    merged
}

pub const PH_OPEN: char = '\u{E000}';
pub const PH_CLOSE: char = '\u{E001}';

/// Replace protected spans with placeholders, returning the masked text and the originals.
pub fn mask(text: &str) -> (String, Vec<String>) {
    let spans = protected_spans(text);
    let mut out = String::with_capacity(text.len());
    let mut originals = Vec::new();
    let mut last = 0;
    for s in spans {
        out.push_str(&text[last..s.start]);
        out.push(PH_OPEN);
        out.push_str(&originals.len().to_string());
        out.push(PH_CLOSE);
        originals.push(text[s.clone()].to_string());
        last = s.end;
    }
    out.push_str(&text[last..]);
    (out, originals)
}

pub fn unmask(text: &str, originals: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == PH_OPEN {
            let mut num = String::new();
            for d in chars.by_ref() {
                if d == PH_CLOSE {
                    break;
                }
                num.push(d);
            }
            if let Some(o) = num.parse::<usize>().ok().and_then(|i| originals.get(i)) {
                out.push_str(o);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Code,
    Table,
    Heading,
    Rule,
    Prose,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub kind: BlockKind,
    pub text: String,
    /// Byte offset of the block in the (normalized) text it was parsed from.
    pub start: usize,
}

fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

fn is_table_line(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.matches('|').count() >= 2
}

fn is_rule(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '=') || t.chars().all(|c| c == '*') || t.chars().all(|c| c == '_'))
}

fn is_heading(line: &str) -> bool {
    let t = line.trim_start();
    let hashes = t.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&hashes) && t[hashes..].starts_with(' ')
}

/// Split text into verbatim-safe blocks. Fenced code is kept exactly, including blank lines.
pub fn parse_blocks(text: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    let mut cur_start = 0usize;
    let mut cur_kind = BlockKind::Prose;
    let mut in_fence = false;
    let mut pos = 0usize;

    let flush = |blocks: &mut Vec<Block>, cur: &mut Vec<&str>, kind: BlockKind, start: usize| {
        if !cur.is_empty() {
            blocks.push(Block { kind, text: cur.join("\n"), start });
            cur.clear();
        }
    };

    for line in text.split('\n') {
        let line_start = pos;
        pos += line.len() + 1;
        if in_fence {
            cur.push(line);
            if is_fence(line) {
                in_fence = false;
                flush(&mut blocks, &mut cur, BlockKind::Code, cur_start);
            }
            continue;
        }
        if is_fence(line) {
            flush(&mut blocks, &mut cur, cur_kind, cur_start);
            in_fence = true;
            cur_start = line_start;
            cur.push(line);
            continue;
        }
        if line.trim().is_empty() {
            flush(&mut blocks, &mut cur, cur_kind, cur_start);
            continue;
        }
        let kind = if is_table_line(line) {
            BlockKind::Table
        } else if is_heading(line) {
            BlockKind::Heading
        } else if is_rule(line) {
            BlockKind::Rule
        } else {
            BlockKind::Prose
        };
        let same = !cur.is_empty() && kind == cur_kind && matches!(kind, BlockKind::Table | BlockKind::Prose);
        if !same {
            flush(&mut blocks, &mut cur, cur_kind, cur_start);
            cur_kind = kind;
            cur_start = line_start;
        }
        cur.push(line);
    }
    // An unterminated fence is still code: keep it verbatim.
    if in_fence {
        flush(&mut blocks, &mut cur, BlockKind::Code, cur_start);
    } else {
        flush(&mut blocks, &mut cur, cur_kind, cur_start);
    }
    blocks
}

pub fn join_blocks(blocks: &[Block]) -> String {
    blocks.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join("\n\n")
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub text: String,
    /// Separator that followed the unit in the source (" " or "\n").
    pub sep: String,
    /// Byte offset of the unit start within the paragraph.
    pub start: usize,
}

const ABBREVIATIONS: &[&str] = &["e.g", "i.e", "etc", "vs", "dr", "mr", "mrs", "ms", "no", "fig", "approx", "inc", "ltd", "st", "cf", "al"];

fn is_list_line(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("- ")
        || t.starts_with("* ")
        || t.starts_with("• ")
        || t.starts_with("+ ")
        || {
            let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
            digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") "))
        }
}

/// Split a prose paragraph into sentence/list-item units, preserving separators.
pub fn units(par: &str) -> Vec<Unit> {
    let mut out = Vec::new();
    let chars: Vec<(usize, char)> = par.char_indices().collect();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        let (bi, c) = chars[i];
        let mut boundary = false;
        let mut sep_len_chars = 0usize;
        if matches!(c, '.' | '!' | '?' | '。' | '؟') {
            let mut j = i + 1;
            while j < chars.len() && matches!(chars[j].1, '.' | '!' | '?' | '"' | '”' | ')' | '\'') {
                j += 1;
            }
            let at_end = j >= chars.len();
            if at_end || chars[j].1.is_whitespace() {
                let word_start = par[..bi].rfind(|ch: char| ch.is_whitespace()).map(|p| p + 1).unwrap_or(0);
                let word = par[word_start..bi].trim_start_matches(['(', '"', '“']).to_lowercase();
                let abbrev = c == '.' && (ABBREVIATIONS.contains(&word.as_str()) || (word.chars().count() == 1 && word.chars().all(|ch| ch.is_alphabetic())));
                let numbered = c == '.' && !word.is_empty() && word.chars().all(|ch| ch.is_ascii_digit()) && word_start == 0 || (c == '.' && word.chars().all(|ch| ch.is_ascii_digit()) && !word.is_empty() && par[..word_start].ends_with('\n'));
                if !abbrev && !numbered {
                    boundary = true;
                    let mut k = j;
                    while k < chars.len() && chars[k].1.is_whitespace() {
                        k += 1;
                    }
                    sep_len_chars = k - j;
                    let end_byte = if j < chars.len() { chars[j].0 } else { par.len() };
                    let text = par[start..end_byte].to_string();
                    let sep_end = if k < chars.len() { chars[k].0 } else { par.len() };
                    let sep = par[end_byte..sep_end].to_string();
                    out.push(Unit { text, sep, start });
                    start = sep_end;
                    i = k;
                }
            }
        } else if c == '\n' {
            // line break: boundary when next line is a list item or the current line is a list item
            let line_start = par[..bi].rfind('\n').map(|p| p + 1).unwrap_or(0).max(start);
            let cur_line = &par[line_start..bi];
            let next_line = par[bi + 1..].split('\n').next().unwrap_or("");
            if is_list_line(cur_line) || is_list_line(next_line) {
                boundary = true;
                let text = par[start..bi].to_string();
                let mut k = i + 1;
                while k < chars.len() && chars[k].1 == '\n' {
                    k += 1;
                }
                let sep_end = if k < chars.len() { chars[k].0 } else { par.len() };
                out.push(Unit { text, sep: par[bi..sep_end].to_string(), start });
                start = sep_end;
                i = k;
                sep_len_chars = 1;
            }
        }
        if !boundary {
            i += 1;
        }
        let _ = sep_len_chars;
    }
    if start < par.len() {
        out.push(Unit { text: par[start..].to_string(), sep: String::new(), start });
    }
    out.retain(|u| !u.text.trim().is_empty());
    out
}

pub fn assemble_units(units: &[Unit]) -> String {
    let mut s = String::new();
    for (i, u) in units.iter().enumerate() {
        s.push_str(&u.text);
        if i + 1 < units.len() {
            s.push_str(if u.sep.is_empty() { " " } else { &u.sep });
        }
    }
    s
}

/// Lowercase, collapse whitespace, strip trailing punctuation: used for equality tests.
pub fn norm_key(s: &str) -> String {
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    collapsed.trim_end_matches(['.', '!', '?', ';', ':', ',']).to_string()
}

pub fn words_lower(s: &str) -> Vec<String> {
    use unicode_segmentation::UnicodeSegmentation;
    s.unicode_words().map(|w| w.to_lowercase()).collect()
}

pub fn is_negation_word(w: &str) -> bool {
    matches!(
        w,
        "not" | "no" | "never" | "cannot" | "don't" | "dont" | "doesn't" | "won't" | "can't" | "shouldn't" | "mustn't" | "without"
            | "prohibit" | "prohibited" | "forbid" | "forbidden" | "avoid" | "except" | "neither" | "nor" | "usitumie" | "usiwe" | "hapana" | "bila"
    )
}

pub fn numbers_in(s: &str) -> Vec<String> {
    NUMBER_RE.find_iter(s).map(|m| m.as_str().to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_roundtrip_preserves_urls_paths_code() {
        let t = "See https://example.com/a?b=1 and /usr/local/bin/foo or `x = 1` ok.";
        let (m, o) = mask(t);
        assert!(!m.contains("example.com"));
        assert_eq!(unmask(&m, &o), t);
    }

    #[test]
    fn blocks_keep_fenced_code_verbatim_with_blank_lines() {
        let t = "Intro text.\n\n```rust\nfn a() {}\n\n\nfn b() {}\n```\n\nAfter.";
        let b = parse_blocks(t);
        assert_eq!(b.len(), 3);
        assert_eq!(b[1].kind, BlockKind::Code);
        assert!(b[1].text.contains("\n\n\nfn b"));
    }

    #[test]
    fn units_split_sentences_not_abbreviations_or_versions() {
        let u = units("Use v1.2.3 e.g. now. Second one! Third?");
        let t: Vec<_> = u.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(t, vec!["Use v1.2.3 e.g. now.", "Second one!", "Third?"]);
    }

    #[test]
    fn units_roundtrip() {
        let p = "A one. B two.\nC three.";
        assert_eq!(assemble_units(&units(p)), p);
    }

    #[test]
    fn list_items_are_units() {
        let u = units("- alpha\n- beta\n- gamma");
        assert_eq!(u.len(), 3);
    }
}
