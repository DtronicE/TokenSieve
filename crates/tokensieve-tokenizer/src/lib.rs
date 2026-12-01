//! Tokenizer abstraction.
//!
//! Every count carries an [`Accuracy`] label so the UI can never present an
//! approximation as an exact number. Only OpenAI BPE vocabularies are exact;
//! tokenizers for other vendors are not publicly shippable offline, so they are
//! reported as proxies and labelled as such.

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use tiktoken_rs::CoreBPE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accuracy {
    /// The real tokenizer vocabulary for this model is used.
    Exact,
    /// A different tokenizer or heuristic is used as a stand-in.
    Approximate,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TokenEstimate {
    pub model_id: String,
    pub model_name: String,
    pub tokens: usize,
    pub chars: usize,
    pub words: usize,
    pub accuracy: Accuracy,
    /// Human-readable explanation of how the number was produced.
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub accuracy: Accuracy,
    pub method: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backend {
    O200k,
    Cl100k,
    /// ceil(chars / 4): a very rough, language-agnostic rule of thumb.
    CharsOver4,
}

struct Spec {
    id: &'static str,
    name: &'static str,
    backend: Backend,
    accuracy: Accuracy,
    method: &'static str,
}

const SPECS: &[Spec] = &[
    Spec { id: "openai-o200k", name: "OpenAI GPT-4o / o-series (o200k_base)", backend: Backend::O200k, accuracy: Accuracy::Exact,
        method: "Exact: o200k_base BPE vocabulary bundled with the app, run locally." },
    Spec { id: "openai-cl100k", name: "OpenAI GPT-4 / GPT-3.5 (cl100k_base)", backend: Backend::Cl100k, accuracy: Accuracy::Exact,
        method: "Exact: cl100k_base BPE vocabulary bundled with the app, run locally." },
    Spec { id: "claude", name: "Anthropic Claude", backend: Backend::Cl100k, accuracy: Accuracy::Approximate,
        method: "Approximation: Claude's tokenizer is not bundled. Count uses OpenAI cl100k_base as a proxy; real counts can differ noticeably." },
    Spec { id: "gemini", name: "Google Gemini", backend: Backend::O200k, accuracy: Accuracy::Approximate,
        method: "Approximation: Gemini's SentencePiece vocabulary is not bundled. Count uses OpenAI o200k_base as a proxy." },
    Spec { id: "llama", name: "Meta Llama", backend: Backend::Cl100k, accuracy: Accuracy::Approximate,
        method: "Approximation: Llama vocabularies are not bundled. Count uses cl100k_base as a proxy; Llama 3 is close for English, Llama 2 is not." },
    Spec { id: "qwen", name: "Alibaba Qwen", backend: Backend::Cl100k, accuracy: Accuracy::Approximate,
        method: "Approximation: Qwen's BPE vocabulary is not bundled. Count uses cl100k_base as a proxy." },
    Spec { id: "deepseek", name: "DeepSeek", backend: Backend::Cl100k, accuracy: Accuracy::Approximate,
        method: "Approximation: DeepSeek's vocabulary is not bundled. Count uses cl100k_base as a proxy." },
    Spec { id: "generic", name: "Generic (characters / 4)", backend: Backend::CharsOver4, accuracy: Accuracy::Approximate,
        method: "Rule of thumb: about 4 characters per token. Poor for code, CJK, Arabic and other non-English text." },
];

static O200K: Lazy<Option<CoreBPE>> = Lazy::new(|| tiktoken_rs::o200k_base().ok());
static CL100K: Lazy<Option<CoreBPE>> = Lazy::new(|| tiktoken_rs::cl100k_base().ok());

pub const DEFAULT_MODEL: &str = "openai-o200k";

pub fn models() -> Vec<ModelInfo> {
    SPECS
        .iter()
        .map(|s| ModelInfo { id: s.id.into(), name: s.name.into(), accuracy: s.accuracy, method: s.method.into() })
        .collect()
}

pub fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

fn count_backend(b: Backend, text: &str) -> (usize, bool) {
    let bpe = match b {
        Backend::O200k => O200K.as_ref(),
        Backend::Cl100k => CL100K.as_ref(),
        Backend::CharsOver4 => None,
    };
    match bpe {
        Some(bpe) => (bpe.encode_ordinary(text).len(), true),
        None => (text.chars().count().div_ceil(4), b == Backend::CharsOver4),
    }
}

/// Estimate tokens for `model_id`. Unknown ids fall back to the generic estimator.
/// If a BPE vocabulary fails to load, the result is downgraded to Approximate and says so.
pub fn estimate(model_id: &str, text: &str) -> TokenEstimate {
    let spec = SPECS.iter().find(|s| s.id == model_id).unwrap_or(&SPECS[SPECS.len() - 1]);
    let (tokens, backend_ok) = count_backend(spec.backend, text);
    let (accuracy, method) = if backend_ok {
        (spec.accuracy, spec.method.to_string())
    } else {
        (Accuracy::Approximate, "Fallback: tokenizer vocabulary failed to load; characters / 4 used.".to_string())
    };
    TokenEstimate {
        model_id: spec.id.into(),
        model_name: spec.name.into(),
        tokens,
        chars: text.chars().count(),
        words: word_count(text),
        accuracy,
        method,
    }
}

pub fn estimate_all(text: &str) -> Vec<TokenEstimate> {
    SPECS.iter().map(|s| estimate(s.id, text)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_openai_counts_known_string() {
        // "hello world" is 2 tokens in both cl100k and o200k.
        assert_eq!(estimate("openai-cl100k", "hello world").tokens, 2);
        assert_eq!(estimate("openai-o200k", "hello world").tokens, 2);
        assert_eq!(estimate("openai-o200k", "hello world").accuracy, Accuracy::Exact);
    }

    #[test]
    fn non_openai_models_are_never_exact() {
        for id in ["claude", "gemini", "llama", "qwen", "deepseek", "generic"] {
            assert_eq!(estimate(id, "some text").accuracy, Accuracy::Approximate, "{id}");
        }
    }

    #[test]
    fn empty_and_unicode() {
        assert_eq!(estimate("generic", "").tokens, 0);
        let t = estimate("openai-o200k", "Habari yako? مرحبا بالعالم 你好");
        assert!(t.tokens > 0);
        assert_eq!(t.chars, "Habari yako? مرحبا بالعالم 你好".chars().count());
    }

    #[test]
    fn unknown_model_falls_back_to_generic() {
        let t = estimate("nope", "abcdefgh");
        assert_eq!(t.model_id, "generic");
        assert_eq!(t.tokens, 2);
    }

    #[test]
    fn lists_all_models_with_methods() {
        let m = models();
        assert!(m.len() >= 8 && m.iter().all(|x| !x.method.is_empty()));
    }
}
