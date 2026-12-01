use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use tokensieve_core::tokenizer::{self, Accuracy};
use tokensieve_core::{optimize, Mode, OptimizationRequest, Severity};
use tokensieve_document as docs;
use tokensieve_image as img;

#[derive(Parser)]
#[command(name = "tokensieve", version, about = "Keep the meaning. Cut the tokens. Everything runs locally.")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Safe,
    Balanced,
    Aggressive,
}

impl From<ModeArg> for Mode {
    fn from(m: ModeArg) -> Self {
        match m {
            ModeArg::Safe => Mode::Safe,
            ModeArg::Balanced => Mode::Balanced,
            ModeArg::Aggressive => Mode::Aggressive,
        }
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// Optimize a text, markdown, JSON, CSV, log or PDF file ("-" reads stdin).
    Optimize {
        input: String,
        #[arg(long, value_enum, default_value = "balanced")]
        mode: ModeArg,
        /// Tokenizer id (see `tokensieve models`)
        #[arg(long, default_value = tokenizer::DEFAULT_MODEL)]
        model: String,
        /// Task/question. For PDFs this selects relevant passages (lexical BM25).
        #[arg(long)]
        question: Option<String>,
        /// Write the optimized text here instead of stdout
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Print the full result (text + report + constraints + removed) as JSON
        #[arg(long)]
        json: bool,
        /// Maximum input size in MB
        #[arg(long, default_value_t = 100)]
        max_mb: u64,
    },
    /// Count tokens for a file. Shows whether the count is exact or approximate.
    Count {
        input: String,
        #[arg(long)]
        model: Option<String>,
    },
    /// Compare token counts of two files.
    Compare {
        original: PathBuf,
        optimized: PathBuf,
        #[arg(long, default_value = tokenizer::DEFAULT_MODEL)]
        model: String,
    },
    /// List supported tokenizers and how accurate each one is.
    Models,
    /// Run every file in a directory through all three modes and print a Markdown report.
    Bench {
        #[arg(long, default_value = "benchmarks/cases")]
        dir: PathBuf,
        #[arg(long, default_value = tokenizer::DEFAULT_MODEL)]
        model: String,
        /// Write the report here (otherwise stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Inspect/resize/crop/convert an image and estimate provider image tokens.
    Image {
        input: PathBuf,
        /// `vision` (resize/crop/convert) or `text` (OCR; not available in this build)
        #[arg(long, default_value = "vision")]
        mode: String,
        #[arg(long)]
        max_width: Option<u32>,
        #[arg(long)]
        max_height: Option<u32>,
        /// Fit the long edge to this provider's limit: openai | claude | gemini
        #[arg(long)]
        fit: Option<String>,
        /// jpeg | png | webp | webp-lossless
        #[arg(long)]
        format: Option<String>,
        #[arg(long, default_value_t = 85)]
        quality: u8,
        /// Crop as x,y,width,height
        #[arg(long)]
        crop: Option<String>,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn read_input_text(input: &str) -> Result<String> {
    if input == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).context("reading stdin")?;
        Ok(s)
    } else {
        std::fs::read_to_string(input).with_context(|| format!("reading {input} (is it a UTF-8 text file?)"))
    }
}

fn provider(name: &str) -> Result<img::Provider> {
    match name.to_lowercase().as_str() {
        "openai" => Ok(img::Provider::OpenAi),
        "claude" | "anthropic" => Ok(img::Provider::Claude),
        "gemini" | "google" => Ok(img::Provider::Gemini),
        other => bail!("unknown provider '{other}' (use openai, claude or gemini)"),
    }
}

fn acc(a: Accuracy) -> &'static str {
    match a {
        Accuracy::Exact => "exact",
        Accuracy::Approximate => "approximate",
    }
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Bench { dir, model, output } => {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
            files.sort();
            let mut md = String::new();
            md.push_str(&format!("| Case | Type | Mode | Orig tok | Opt tok | Reduction | Constraints kept/total | Changes | Warn | Err |\n|---|---|---|---:|---:|---:|---:|---:|---:|---:|\n"));
            let (mut cases, mut errors_total) = (0usize, 0usize);
            for f in &files {
                let text = std::fs::read_to_string(f).with_context(|| format!("reading {}", f.display()))?;
                let name = f.file_name().and_then(|s| s.to_str()).unwrap_or("?");
                for mode in [Mode::Safe, Mode::Balanced, Mode::Aggressive] {
                    let row = tokensieve_core::bench::run_case(name, &text, mode, &model).map_err(|e| anyhow!("{name}: {e}"))?;
                    errors_total += row.errors;
                    cases += 1;
                    md.push_str(&format!(
                        "| {} | {:?} | {:?} | {} | {} | {:.1}% | {}/{} | {} | {} | {} |\n",
                        row.case, row.content_type, mode, row.original_tokens, row.optimized_tokens, row.reduction_percent,
                        row.constraints_preserved, row.constraints_total, row.changes, row.warnings, row.errors
                    ));
                }
            }
            let e = tokenizer::estimate(&model, "");
            let header = format!(
                "# TokenSieve benchmark run\n\nTokenizer: `{}` ({}). {}\n\nCases: {} runs over {} files. Unexplained-loss errors across all runs: **{}**.\n\n",
                e.model_id, acc(e.accuracy), e.method, cases, files.len(), errors_total
            );
            let report = format!("{header}{md}\n> Token reduction alone says nothing about meaning preservation. \"Constraints kept\" is a lexical/heuristic check (see docs/COMPRESSION.md). Case 06 is run with an objective, so low-relevance paragraphs may be pruned.\n");
            match output {
                Some(p) => std::fs::write(&p, report)?,
                None => print!("{report}"),
            }
        }
        Cmd::Models => {
            for m in tokenizer::models() {
                println!("{:<14} {:<11} {}\n{:<26}{}", m.id, acc(m.accuracy), m.name, "", m.method);
            }
        }
        Cmd::Count { input, model } => {
            let text = read_input_text(&input)?;
            let ids: Vec<String> = match model {
                Some(m) => vec![m],
                None => tokenizer::models().into_iter().map(|m| m.id).collect(),
            };
            for id in ids {
                let e = tokenizer::estimate(&id, &text);
                println!("{:<14} {:>9} tokens  ({}; {} chars, {} words)", e.model_id, e.tokens, acc(e.accuracy), e.chars, e.words);
            }
        }
        Cmd::Compare { original, optimized, model } => {
            let a = tokenizer::estimate(&model, &std::fs::read_to_string(&original)?);
            let b = tokenizer::estimate(&model, &std::fs::read_to_string(&optimized)?);
            let diff = a.tokens as i64 - b.tokens as i64;
            let pct = if a.tokens == 0 { 0.0 } else { diff as f64 / a.tokens as f64 * 100.0 };
            println!("model      {} ({})", a.model_name, acc(a.accuracy));
            println!("original   {} tokens", a.tokens);
            println!("optimized  {} tokens", b.tokens);
            println!("reduction  {diff} tokens ({pct:.1}%)");
            println!("note       {}", a.method);
        }
        Cmd::Optimize { input, mode, model, question, output, json, max_mb } => {
            let cancel = AtomicBool::new(false);
            let mut text;
            let mut notes: Vec<String> = Vec::new();
            let is_pdf = input.to_lowercase().ends_with(".pdf");
            if is_pdf {
                let doc = docs::load_path(Path::new(&input), &docs::LoadOptions { max_bytes: max_mb * 1024 * 1024, strip_boilerplate: true }, &cancel)?;
                notes.extend(doc.warnings.iter().cloned());
                if !doc.removed_boilerplate.is_empty() {
                    notes.push(format!("{} repeated header/footer/page-number pattern(s) removed from the PDF text.", doc.removed_boilerplate.len()));
                }
                if let Some(q) = question.as_deref().filter(|q| !q.trim().is_empty()) {
                    let ex = docs::extract(&doc, &docs::ExtractOptions { question: q.to_string(), model_id: model.clone(), ..Default::default() }, &|_| {}, &cancel)?;
                    notes.push(format!("Pages included: {}. Omitted pages: {}.", docs::format_ranges(&ex.included_pages), if ex.omitted_ranges.is_empty() { "none".into() } else { ex.omitted_ranges.clone() }));
                    notes.extend(ex.warnings.iter().cloned());
                    text = ex.context_text;
                } else {
                    text = doc.pages.iter().map(|p| format!("[Page {}]\n{}", p.number, p.text.trim())).collect::<Vec<_>>().join("\n\n");
                }
            } else {
                text = read_input_text(&input)?;
            }
            if text.trim().is_empty() {
                bail!("nothing to optimize: the input is empty");
            }
            let objective = if is_pdf { None } else { question };
            let req = OptimizationRequest { text: std::mem::take(&mut text), mode: mode.into(), model_id: model, objective, max_input_bytes: (max_mb * 1024 * 1024) as usize, ..Default::default() };
            let res = optimize(&req).map_err(|e| anyhow!(e))?;
            if json {
                println!("{}", serde_json::to_string_pretty(&res)?);
                return Ok(());
            }
            match &output {
                Some(p) => std::fs::write(p, &res.optimized).with_context(|| format!("writing {}", p.display()))?,
                None => println!("{}", res.optimized),
            }
            let r = &res.report;
            eprintln!("\n── TokenSieve report ───────────────────────────");
            eprintln!("model      {} ({})", r.original.model_name, acc(r.original.accuracy));
            eprintln!("original   {} tokens", r.original.tokens);
            eprintln!("optimized  {} tokens", r.optimized.tokens);
            eprintln!("reduction  {} tokens ({:.1}%)", r.reduction_tokens, r.reduction_percent);
            for c in &r.changes {
                eprintln!("  • {} × {}", c.count, c.description);
            }
            for n in notes {
                eprintln!("  ℹ {n}");
            }
            for w in &r.warnings {
                let tag = match w.severity {
                    Severity::Error => "✖",
                    Severity::Warning => "⚠",
                    Severity::Info => "ℹ",
                };
                eprintln!("  {tag} {}", w.message);
            }
        }
        Cmd::Image { input, mode, max_width, max_height, fit, format, quality, crop, output } => {
            if mode == "text" {
                bail!("--mode text needs OCR, which this build does not include. Use --mode vision, or extract the text with another tool and run `tokensieve optimize` on it.");
            }
            let bytes = std::fs::read(&input).with_context(|| format!("reading {}", input.display()))?;
            let info = img::inspect(&bytes)?;
            println!("input      {}×{} {} {} bytes (looks like: {:?})", info.width, info.height, info.format, info.bytes, info.kind);
            println!("hint       {}", info.suggestion);
            let mut opts = img::TransformOptions { max_width, max_height, quality, ..Default::default() };
            if let Some(f) = &fit {
                let lim = img::provider_long_edge_limit(provider(f)?);
                opts.max_width = Some(lim);
                opts.max_height = Some(lim);
            }
            opts.format = match format.as_deref() {
                None => img::OutFormat::SameAsInput,
                Some("jpeg" | "jpg") => img::OutFormat::Jpeg,
                Some("png") => img::OutFormat::Png,
                Some("webp") => img::OutFormat::Webp,
                Some("webp-lossless") => img::OutFormat::WebpLossless,
                Some(o) => bail!("unknown format '{o}'"),
            };
            if let Some(c) = crop {
                let v: Vec<u32> = c.split(',').map(|x| x.trim().parse::<u32>()).collect::<Result<_, _>>().context("--crop must be x,y,width,height")?;
                if v.len() != 4 {
                    bail!("--crop must be x,y,width,height");
                }
                opts.crop = Some(img::CropRect { x: v[0], y: v[1], width: v[2], height: v[3] });
            }
            let r = img::transform(&bytes, &opts)?;
            println!("output     {}×{} {} {} bytes", r.width, r.height, r.format, r.new_bytes);
            for p in [img::Provider::OpenAi, img::Provider::Claude, img::Provider::Gemini] {
                let before = img::estimate_tokens(p, r.original_width, r.original_height);
                let after = img::estimate_tokens(p, r.width, r.height);
                println!("{:<10} {} → {} tokens ({})", format!("{p:?}"), before.tokens, after.tokens, before.accuracy);
            }
            println!("note       Image token counts follow each provider's documented formula; they do not scale linearly with pixels and may not match your exact model.");
            for w in &r.warnings {
                println!("warning    {w}");
            }
            let out = output.unwrap_or_else(|| input.with_file_name(format!("{}.sieved.{}", input.file_stem().and_then(|s| s.to_str()).unwrap_or("image"), if r.format == "jpeg" { "jpg" } else { &r.format })));
            std::fs::write(&out, &r.bytes)?;
            println!("saved      {}", out.display());
        }
    }
    Ok(())
}
