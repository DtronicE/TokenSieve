//! Content-type detection (heuristic, documented in docs/COMPRESSION.md).

use crate::types::ContentType;
use once_cell::sync::Lazy;
use regex::Regex;

static LOG_TS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^\s*(?:\[?\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}|\[?\d{2}:\d{2}:\d{2}|\w{3}\s+\d{1,2} \d{2}:\d{2}:\d{2})").unwrap()
});
static LOG_LEVEL: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b(?:ERROR|WARN(?:ING)?|INFO|DEBUG|TRACE|FATAL|CRITICAL)\b").unwrap());
static CODE_LINE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^\s*(?:fn |pub |use |let |const |def |class |import |from \S+ import|#include|#define|if\s*\(|for\s*\(|while\s*\(|return\b|function |var |impl |struct |enum |mod |package |public |private |static |int |void |char |//|/\*|\*/|\}|\{)|[;{}]\s*$").unwrap()
});
static PROMPT_CUE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:write|create|build|make|generate|implement|explain|summari[sz]e|translate|fix|debug|refactor|analy[sz]e|you are|please|can you|could you|help me|design|review|tafadhali|andika)\b").unwrap()
});
static MODAL_CUE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\b(?:must|never|do not|don't|should|required|only|always)\b").unwrap());
static MD_MARK: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^#{1,6} |^\s*[-*] |\*\*[^*]+\*\*|\]\([^)]+\)|^\|.*\|$|^```").unwrap());

pub fn detect(text: &str) -> ContentType {
    let t = text.trim();
    if t.is_empty() {
        return ContentType::Empty;
    }
    if (t.starts_with('{') || t.starts_with('[')) && serde_json::from_str::<serde_json::Value>(t).is_ok() {
        return ContentType::Json;
    }
    let lines: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    let n = lines.len();

    if n >= 3 {
        for delim in [',', '\t', ';'] {
            let counts: Vec<usize> = lines.iter().map(|l| l.matches(delim).count()).collect();
            let first = counts[0];
            if first >= 1 {
                let same = counts.iter().filter(|c| **c == first).count();
                let avg_len = lines.iter().map(|l| l.len()).sum::<usize>() / n;
                if same * 10 >= n * 9 && avg_len < 400 {
                    return ContentType::Csv;
                }
            }
        }
        let logish = lines.iter().filter(|l| LOG_TS.is_match(l) || LOG_LEVEL.is_match(l)).count();
        if logish * 10 >= n * 4 {
            return ContentType::Log;
        }
    }

    let has_fence = t.contains("```");
    if !has_fence && n >= 2 {
        let codeish = lines.iter().filter(|l| CODE_LINE.is_match(l)).count();
        if codeish * 100 >= n * 55 {
            return ContentType::Code;
        }
    }
    if MD_MARK.find_iter(t).count() >= 2 || has_fence {
        let first_sentence: String = t.chars().take(200).collect();
        if !(PROMPT_CUE.is_match(&first_sentence) && MODAL_CUE.find_iter(t).count() >= 2) {
            return ContentType::Markdown;
        }
        return ContentType::Prompt;
    }
    let first_sentence: String = t.chars().take(200).collect();
    if PROMPT_CUE.is_match(&first_sentence) || MODAL_CUE.find_iter(t).count() >= 2 {
        return ContentType::Prompt;
    }
    ContentType::Prose
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_types() {
        assert_eq!(detect("   \n "), ContentType::Empty);
        assert_eq!(detect(r#"{"a": [1,2,3]}"#), ContentType::Json);
        assert_eq!(detect("id,name,score\n1,a,10\n2,b,20\n3,c,30"), ContentType::Csv);
        assert_eq!(
            detect("2024-01-01 10:00:00 INFO start\n2024-01-01 10:00:01 ERROR boom\n2024-01-01 10:00:02 INFO x"),
            ContentType::Log
        );
        assert_eq!(detect("fn main() {\n    let x = 1;\n    println!(\"{}\", x);\n}\n"), ContentType::Code);
        assert_eq!(detect("# Title\n\n- a\n- b\n\nSome text."), ContentType::Markdown);
        assert_eq!(detect("Write a Rust program. It must work on Windows."), ContentType::Prompt);
        assert_eq!(detect("The river runs south through the valley."), ContentType::Prose);
    }

    #[test]
    fn invalid_json_is_not_json() {
        assert_ne!(detect("{not json at all"), ContentType::Json);
    }
}
