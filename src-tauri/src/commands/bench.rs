use super::{blocking, err};
use tokensieve_core::bench::{self, BenchRow};

/// The same corpus that `tokensieve bench` runs, embedded at compile time.
const CASES: &[(&str, &str)] = &[
    ("01_short_prompt.txt", include_str!("../../../benchmarks/cases/01_short_prompt.txt")),
    ("02_long_prompt.txt", include_str!("../../../benchmarks/cases/02_long_prompt.txt")),
    ("03_repetitive_prompt.txt", include_str!("../../../benchmarks/cases/03_repetitive_prompt.txt")),
    ("04_rust_prompt.md", include_str!("../../../benchmarks/cases/04_rust_prompt.md")),
    ("05_c_prompt.md", include_str!("../../../benchmarks/cases/05_c_prompt.md")),
    ("06_engineering_requirements.txt", include_str!("../../../benchmarks/cases/06_engineering_requirements.txt")),
    ("07_research_notes.txt", include_str!("../../../benchmarks/cases/07_research_notes.txt")),
    ("08_app.log", include_str!("../../../benchmarks/cases/08_app.log")),
    ("09_data.json", include_str!("../../../benchmarks/cases/09_data.json")),
    ("10_table.csv", include_str!("../../../benchmarks/cases/10_table.csv")),
    ("11_markdown_doc.md", include_str!("../../../benchmarks/cases/11_markdown_doc.md")),
    ("12_mixed_languages.txt", include_str!("../../../benchmarks/cases/12_mixed_languages.txt")),
    ("13_conflicting.txt", include_str!("../../../benchmarks/cases/13_conflicting.txt")),
    ("14_paginated_pdf_text.txt", include_str!("../../../benchmarks/cases/14_paginated_pdf_text.txt")),
    ("15_numbers_heavy.txt", include_str!("../../../benchmarks/cases/15_numbers_heavy.txt")),
];

#[tauri::command]
pub async fn run_benchmarks(model_id: String) -> Result<Vec<BenchRow>, String> {
    blocking(move || bench::run_all(CASES, &model_id).map_err(err)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_corpus_runs_without_unexplained_losses() {
        let rows = bench::run_all(CASES, "openai-o200k").unwrap();
        assert_eq!(rows.len(), CASES.len() * 3);
        assert_eq!(rows.iter().map(|r| r.errors).sum::<usize>(), 0);
    }
}
