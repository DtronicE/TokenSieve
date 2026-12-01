//! Normalization stage. Never touches fenced code, tables, or code-typed input beyond line endings.

use crate::text::{parse_blocks, Block, BlockKind};

/// Characters that are invisible and safe to drop. ZWNJ/ZWJ (U+200C/U+200D) are deliberately
/// kept because Arabic, Persian and Indic scripts rely on them.
fn clean_chars(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{200B}' | '\u{FEFF}' | '\u{00AD}' | '\u{2060}'))
        .map(|c| if c == '\u{00A0}' || c == '\u{202F}' { ' ' } else { c })
        .collect()
}

pub fn normalize_line_endings(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// Collapse runs of spaces/tabs inside a line, keeping leading indentation.
fn collapse_inline_spaces(line: &str) -> String {
    let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
    let (indent, rest) = line.split_at(indent_len);
    let mut out = String::with_capacity(line.len());
    out.push_str(indent);
    let mut prev_space = false;
    for c in rest.trim_end().chars() {
        if c == ' ' || c == '\t' {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(c);
            prev_space = false;
        }
    }
    out
}

/// Normalize a document that has been parsed into blocks. Returns normalized blocks.
pub fn normalize_blocks(text: &str) -> Vec<Block> {
    let text = clean_chars(&normalize_line_endings(text));
    let mut blocks = parse_blocks(&text);
    for b in blocks.iter_mut() {
        match b.kind {
            BlockKind::Code => {}
            BlockKind::Table => {
                b.text = b.text.lines().map(|l| l.trim_end().to_string()).collect::<Vec<_>>().join("\n");
            }
            _ => {
                b.text = b.text.lines().map(collapse_inline_spaces).collect::<Vec<_>>().join("\n");
            }
        }
    }
    // Collapse consecutive identical separator rules into one.
    let mut out: Vec<Block> = Vec::with_capacity(blocks.len());
    for b in blocks {
        if b.kind == BlockKind::Rule {
            if let Some(last) = out.last() {
                if last.kind == BlockKind::Rule {
                    continue;
                }
            }
        }
        out.push(b);
    }
    out
}

/// For code-typed input only: line endings and trailing blank lines at the end of the file.
pub fn normalize_code(text: &str) -> String {
    let t = normalize_line_endings(text);
    let trimmed = t.trim_end_matches('\n');
    if t.ends_with('\n') {
        format!("{trimmed}\n")
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::join_blocks;

    #[test]
    fn collapses_whitespace_but_not_in_code() {
        let t = "Hello    world  \r\n\r\n\r\n\r\nNext\u{00A0}line\n\n```\nlet  x  =  1;   \n```";
        let out = join_blocks(&normalize_blocks(t));
        assert!(out.starts_with("Hello world\n\nNext line"));
        assert!(out.contains("let  x  =  1;   "));
    }

    #[test]
    fn keeps_zwnj_and_arabic() {
        let t = "می\u{200C}خواهم مرحبا   بالعالم";
        let out = join_blocks(&normalize_blocks(t));
        assert!(out.contains('\u{200C}'));
        assert_eq!(out, "می\u{200C}خواهم مرحبا بالعالم");
    }

    #[test]
    fn dedups_adjacent_rules() {
        let out = join_blocks(&normalize_blocks("a\n\n-----\n\n=====\n\nb"));
        assert_eq!(out.matches("---").count() + out.matches("===").count(), 1);
    }
}
