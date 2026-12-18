//! `vox corpus` subcommand — native training data pipeline.
//!
//! Replaces the Python scripts with in-process Rust implementations:
//! - `extract` — walk .vox files, emit JSONL corpus
//! - `validate` — re-check entries, dedup, print coverage
//! - `pairs` — generate instruction→response training pairs
//! - `mix` — merge sources per `mens/config/mix.yaml`
//! - `prompt` — auto-generate system prompt from construct reference

mod back_translate;
pub(crate) mod build_spoke_dataset;
pub(crate) mod build_v7;
pub(crate) mod distill_gaps;
pub(crate) mod distill_rust_rft;
pub(crate) mod gapfill_seeds;
pub(crate) mod generate;
mod rft;
pub(crate) mod rust_spoke_mix;
pub(crate) mod source_pool;
mod stats;
pub(crate) mod synth;
mod validate;

pub use synth::SynthLlmArgs;

use anyhow::{Context, Result};

use clap::Parser;
use vox_bounded_fs::read_utf8_path_capped_async;

#[cfg(all(feature = "mens-dei", feature = "gpu"))]
pub(crate) use stats::{eval_metrics, run_benchmark_gate};

/// Subcommands for invoking native Mens training data pipelines.
#[derive(Parser)]
pub enum CorpusAction {
    /// Generate synthetic training pairs (tools, orchestrator, A2A, etc)
    Generate {
        /// Output JSONL file
        #[arg(short, long, default_value = "mens/data/synthetic.jsonl")]
        output: std::path::PathBuf,
        /// Force regeneration even if corpus fingerprint is fresh
        #[arg(long)]
        force_regen: bool,
        /// Dry-run mode (print pairs generated but do not write output or update fingerprint)
        #[arg(long)]
        dry_run: bool,
    },
    /// Print current corpus fingerprint based on AST/generator files
    Fingerprint,
    /// Extract training corpus from .vox files
    Extract {
        /// Directory containing .vox files (recursive). Omit to use the roots in `--pool`.
        dir: Option<std::path::PathBuf>,
        /// Output JSONL file
        #[arg(short, long, default_value = "mens/data/validated.jsonl")]
        output: std::path::PathBuf,
        /// Source-pool SSOT (roots, exclude globs, heldout bench); exclusions apply even with `dir`
        #[arg(long, default_value = "mens/config/vox-source-pool.yaml")]
        pool: std::path::PathBuf,
        /// Write a per-file inventory (marker, compile result, decision) as JSON; compiles every walked file
        #[arg(long)]
        report: Option<std::path::PathBuf>,
    },
    /// Extract training pairs from Rust source code (.rs)
    ExtractRs {
        /// Root directory (usually `crates/`)
        #[arg(default_value = "crates")]
        dir: std::path::PathBuf,
        /// Output JSONL file
        #[arg(short, long, default_value = "mens/data/mix_sources/rust_source.jsonl")]
        output: std::path::PathBuf,
    },
    /// Extract training pairs from documentation (.md)
    ExtractDocs {
        /// Documentation directory (usually `docs/src/`)
        #[arg(default_value = "docs/src")]
        dir: std::path::PathBuf,
        /// Output JSONL file
        #[arg(short, long, default_value = "mens/data/mix_sources/docs.jsonl")]
        output: std::path::PathBuf,
    },
    /// Extract GSD workflow, skill, roadmap, and MCP supervision pairs
    ExtractGsd {
        /// Repository root containing `.planning/` and `assets/skills/`
        #[arg(default_value = ".")]
        dir: std::path::PathBuf,
        /// Output JSONL file
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/gsd_workflows.jsonl"
        )]
        output: std::path::PathBuf,
    },
    /// Synthesize Rust structural translation pairs
    RustMine {
        /// Source directory of Rust code
        #[arg(long, default_value = ".")]
        source_dir: std::path::PathBuf,
        /// Output JSONL file
        #[arg(short, long, default_value = "target/dogfood/rust_to_vox.jsonl")]
        output: std::path::PathBuf,
    },
    /// Generate SFT pairs by structurally mutating a source directory
    Mutate {
        /// Input source directory containing .vox files
        #[arg(long, default_value = "examples/golden")]
        source_dir: std::path::PathBuf,
        /// How many target pairs to aim for
        #[arg(short, long, default_value_t = 5000)]
        count: usize,
        /// Output JSONL file
        #[arg(short, long, default_value = "target/dogfood/mutated_vox.jsonl")]
        output: std::path::PathBuf,
    },
    /// Validate and deduplicate a corpus JSONL file
    #[command(name = "validate-batch", alias = "validate")]
    Validate {
        /// Input JSONL file
        #[arg(short, long)]
        input: std::path::PathBuf,
        /// Output JSONL file (optional, defaults to overwriting input if not specified)
        #[arg(short, long)]
        output: Option<std::path::PathBuf>,
        /// Skip re-checking code through the compiler
        #[arg(long)]
        no_recheck: bool,
        /// Write compiler-rejected rows (original line + reason) as JSONL
        #[arg(long)]
        quarantine: Option<std::path::PathBuf>,
        /// Write JSON summary (counts, sample failures)
        #[arg(long)]
        report: Option<std::path::PathBuf>,
        /// Apply reward-based filter (e.g., cargo_build, cargo_test) to reject low-performing rows
        #[arg(long)]
        reward_hook: Option<String>,
    },
    /// Audit corpus diversity by measuring AST semantic entropy
    DiversityCheck {
        /// Input JSONL file
        #[arg(short, long)]
        input: std::path::PathBuf,
        /// Minimum allowed AST diversity (0.0-1.0, recommended 0.40)
        #[arg(long, default_value_t = 0.40)]
        min_diversity: f64,
        /// Optional training domain for segmented telemetry (vox-lang, rust-expert, agents)
        #[arg(short, long)]
        domain: Option<String>,
    },
    /// Generate instruction→response training pairs from validated corpus
    Pairs {
        /// Input validated JSONL file
        #[arg(required = true)]
        input: std::path::PathBuf,
        /// Output training JSONL file
        #[arg(short, long, default_value = "target/dogfood/train.jsonl")]
        output: std::path::PathBuf,
        /// Documentation root(s) for additional fenced `vox` pairs (repeatable; merged)
        #[arg(long, action = clap::ArgAction::Append)]
        docs: Vec<std::path::PathBuf>,
    },
    /// Replay Arca telemetry into Mens training pairs
    Replay {
        /// Emit full multi-turn ChatML sessions (groups events by session_id)
        #[arg(long)]
        chatml: bool,
        /// Minimum session quality score to include (0.0 = all)
        #[arg(long, default_value = "0.0")]
        min_score: f64,
        /// Output JSONL path (auto-picked by `vox mens mix`)
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/autofeedback.jsonl"
        )]
        output: std::path::PathBuf,
        /// Max session/event rows to query
        #[arg(long, default_value = "500")]
        limit: i64,
    },
    /// Export high-quality agent traces from VoxDB for A2A training
    Dogfood {
        /// Output JSONL path
        #[arg(short, long, default_value = "target/dogfood/agent_dogfood.jsonl")]
        output: std::path::PathBuf,
        /// Max records to query
        #[arg(short, long, default_value = "1000")]
        limit: i64,
    },
    /// Export high-quality agent DPO pairs (correction vs failure) from VoxDB
    DpoDogfood {
        /// Output JSONL path
        #[arg(short, long, default_value = "target/dogfood/agent_dpo.jsonl")]
        output: std::path::PathBuf,
        /// Max records to query
        #[arg(short, long, default_value = "1000")]
        limit: i64,
    },
    /// Auto-generate vox_system_prompt.txt from construct reference
    Prompt {
        /// Output file path
        #[arg(short, long, default_value = "scripts/vox_system_prompt.txt")]
        output: std::path::PathBuf,
    },
    /// Run eval metrics on training data (format, safety, parse, coverage)
    Eval {
        /// Input training JSONL file
        #[arg(required = true)]
        input: std::path::PathBuf,
        /// Output eval results JSON
        #[arg(short, long, default_value = "target/dogfood/eval_results.json")]
        output: std::path::PathBuf,
        /// Print one machine-readable summary line to stdout (for CI logs).
        #[arg(long)]
        print_summary: bool,
    },
    /// Merge corpus sources defined in a mix config (same as `vox mens train` preflight)
    Mix {
        /// Path to mix YAML (default: `mens/config/mix.yaml`)
        #[arg(long, default_value = "mens/config/mix.yaml")]
        config: std::path::PathBuf,
        /// Allow missing or empty required sources (warn only; default is strict fail for operator mixes).
        #[arg(long)]
        allow_missing_sources: bool,
    },
    /// Show corpus statistics (domain mixture, category counts)
    Stats {
        /// Input JSONL file (defaults to `target/dogfood/train.jsonl`)
        #[arg(short, long, default_value = "target/dogfood/train.jsonl")]
        input: std::path::PathBuf,
    },
    /// Export review-derived dataset rows from VoxDB.
    ReviewExport {
        /// Repository id, e.g. `owner/repo`.
        #[arg(long)]
        repository_id: String,
        /// Max findings window.
        #[arg(long, default_value_t = 500)]
        limit: i64,
        /// Output JSONL file.
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/review_findings.jsonl"
        )]
        output: std::path::PathBuf,
    },
    /// Validate review-derived dataset rows.
    ReviewValidate {
        /// Input JSONL file.
        #[arg(required = true)]
        input: std::path::PathBuf,
    },
    /// Show review-derived dataset stats.
    ReviewStats {
        /// Input JSONL file.
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/review_findings.jsonl"
        )]
        input: std::path::PathBuf,
    },
    /// Convert dogfood interaction JSONL (produced live by MCP tools) into train-ready format.
    DogfoodConvert {
        /// Input JSONL file.
        #[arg(required = true)]
        input: std::path::PathBuf,
        /// Output JSONL file.
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/dogfood_converted.jsonl"
        )]
        output: std::path::PathBuf,
    },
    /// Convert heal_pairs.jsonl into DPO preference pairs
    #[command(name = "heal-to-dpo")]
    HealToDpo {
        /// Input JSONL file
        #[arg(short, long)]
        input: Option<std::path::PathBuf>,
        /// Output JSONL file
        #[arg(short, long, default_value = "target/dogfood/preference_pairs.jsonl")]
        output: std::path::PathBuf,
    },
    /// Generate synthetic research multi-hop chains
    ResearchGen {
        /// Output JSONL file
        #[arg(short, long, default_value = "mens/data/research-lane-sft.jsonl")]
        output: std::path::PathBuf,
        /// Number of chains to generate
        #[arg(short, long, default_value_t = 1000)]
        count: usize,
    },
    /// Curate prose-heavy lanes using a frontier LLM to filter logic hazards.
    CurateProse {
        /// Input JSONL file
        #[arg(required = true)]
        input: std::path::PathBuf,
        /// Output JSONL file (curated)
        #[arg(short, long)]
        output: std::path::PathBuf,
        /// Minimum semantic integrity score (0.0-1.0)
        #[arg(long, default_value_t = 0.7)]
        min_score: f64,
        /// Optional quarantine file for rejected records
        #[arg(long)]
        quarantine: Option<std::path::PathBuf>,
    },
    /// Mine PR code-review findings into Rust-review DPO preference pairs (R.2).
    #[command(name = "review-to-dpo")]
    ReviewToDpo {
        /// Input JSONL from `vox corpus review-export`
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/review_findings.jsonl"
        )]
        input: std::path::PathBuf,
        /// Output DPO preference-pair JSONL
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/rust_review_dpo.jsonl"
        )]
        output: std::path::PathBuf,
    },
    /// Ingest agent traces (JSON/JSONL) into SFT rows with semantic diversity gate.
    #[command(name = "trace-ingest")]
    TraceIngest {
        /// Input agent trace file (JSON array or JSONL of agent_trace_record objects)
        #[arg(short, long, default_value = "target/dogfood/a2a_traces.jsonl")]
        input: std::path::PathBuf,
        /// Output SFT JSONL
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/agent_traces.jsonl"
        )]
        output: std::path::PathBuf,
        /// Minimum AST semantic diversity (0.0-1.0); corpus rejected if monoculture
        #[arg(long, default_value_t = 0.40)]
        min_diversity: f64,
    },
    /// Back-translate compile-clean code rows into instruction pairs via the LLM facade
    /// (dry-run by default; `--apply` to spend).
    #[command(name = "back-translate")]
    BackTranslate {
        /// Input JSONL of code rows (`response` or `code`, plus `source`)
        #[arg(short, long, default_value = "mens/data/validated.jsonl")]
        input: std::path::PathBuf,
        /// Output pair JSONL (vox_codegen lane)
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/back_translated.jsonl"
        )]
        output: std::path::PathBuf,
        /// Reply cache keyed by hash(prompt version, model, code)
        #[arg(long, default_value = "target/dogfood/back_translate_cache.jsonl")]
        cache: std::path::PathBuf,
        /// Held-out bench manifest; code overlapping a bench answer is skipped
        #[arg(long, default_value = "mens/data/heldout_bench/manifest.json")]
        bench: std::path::PathBuf,
        /// Maximum compile-clean rows to consider
        #[arg(long, default_value_t = 200)]
        max_rows: usize,
        /// Keep a pair only if a regeneration from the instruction also compiles (2x calls)
        #[arg(long)]
        round_trip: bool,
        #[command(flatten)]
        llm: SynthLlmArgs,
    },
    /// Rejection-sampling fine-tuning: sample K completions per task, keep compiler-verified ones
    /// (dry-run by default; `--apply` to spend).
    Rft {
        /// Task JSONL (`prompt` / `instruction` / `description`); back-translate output works
        #[arg(
            short,
            long,
            default_value = "mens/data/mix_sources/back_translated.jsonl"
        )]
        input: std::path::PathBuf,
        /// Output pair JSONL (vox_codegen lane)
        #[arg(short, long, default_value = "mens/data/mix_sources/rft_vox.jsonl")]
        output: std::path::PathBuf,
        /// Held-out bench manifest used for leakage exclusion
        #[arg(long, default_value = "mens/data/heldout_bench/manifest.json")]
        bench: std::path::PathBuf,
        /// Samples per task
        #[arg(short, default_value_t = 4)]
        k: usize,
        /// Maximum verified completions kept per task
        #[arg(long, default_value_t = 2)]
        max_per_task: usize,
        /// Maximum tasks to sample
        #[arg(long, default_value_t = 100)]
        max_tasks: usize,
        /// Sampling temperature
        #[arg(long, default_value_t = 0.8)]
        temperature: f32,
        #[command(flatten)]
        llm: SynthLlmArgs,
    },
    /// Check whether a spoke's corpus meets readiness thresholds before training spend.
    ///
    /// Exits non-zero when the corpus is not ready.  Writes corpus_readiness.json
    /// to the working directory (or --output path if given).
    #[command(name = "readiness")]
    ReadinessCheck {
        /// Spoke name (vox-lang, rust-expert, agents, tool-selection, argument-generation …)
        #[arg(long)]
        spoke: String,
        /// Input JSONL corpus to assess (if omitted, uses an empty in-memory sample)
        #[arg(long)]
        input: Option<std::path::PathBuf>,
        /// Minimum rows required (overrides per-spoke default)
        #[arg(long)]
        min_rows: Option<usize>,
        /// Minimum AST diversity required (overrides per-spoke default)
        #[arg(long)]
        min_diversity: Option<f64>,
        /// Output path for the readiness report JSON
        #[arg(long, default_value = "corpus_readiness.json")]
        output: std::path::PathBuf,
    },
    /// Distill MIT/Apache-2.0 open-weight teacher gap-fill & `<think> -> .vox` bridge rows via `vox_actor_runtime::llm`.
    #[command(name = "distill-gaps")]
    DistillGaps(distill_gaps::DistillGapsArgs),
    /// Build deduplicated, harness-verified `target/dogfood_v7/train.jsonl` and sync `mens/config/mix.yaml`.
    #[command(name = "build-v7")]
    BuildV7(build_v7::BuildV7Args),
    /// Build curated, 8-suite-decontaminated `target/dogfood_v97/rust/train_v97.jsonl` and emit provenance JSON.
    #[command(name = "build-rust-v97")]
    BuildRustV97 {
        /// Output directory for `train_v97.jsonl`.
        #[arg(long, default_value = "target/dogfood_v97/rust")]
        out_dir: std::path::PathBuf,
        /// Path to write provenance JSON.
        #[arg(
            long,
            default_value = "contracts/reports/mens-rust-corpus-v97-provenance.json"
        )]
        provenance_out: std::path::PathBuf,
        /// Maximum rows to keep after FPS/dedup capping.
        #[arg(long, default_value_t = 5500)]
        target_max_rows: usize,
        /// Deterministic RNG seed.
        #[arg(long, default_value_t = 42)]
        seed: u64,
    },
    /// Build sandbox-verified standalone `std`-only Rust 2024 `target/dogfood_v98/rust_train/train.jsonl` and provenance JSON (`RUST-05`).
    #[command(name = "build-rust-v98")]
    BuildRustV98 {
        /// Output directory for `train.jsonl`.
        #[arg(long, default_value = "target/dogfood_v98/rust_train")]
        out_dir: std::path::PathBuf,
        /// Path to write provenance JSON.
        #[arg(
            long,
            default_value = "contracts/reports/mens-rust-corpus-v98-provenance.json"
        )]
        provenance_out: std::path::PathBuf,
        /// Deterministic RNG seed.
        #[arg(long, default_value_t = 42)]
        seed: u64,
    },
    /// Build curated, 8-suite-decontaminated `target/dogfood_v97/harness/*.jsonl` (mono + decomposed) and emit provenance JSON.
    #[command(name = "build-harness-v97")]
    BuildHarnessV97 {
        /// Output directory for `train_{mono,tool_selection,argument_generation}_v97.jsonl`.
        #[arg(long, default_value = "target/dogfood_v97/harness")]
        out_dir: std::path::PathBuf,
        /// Path to write provenance JSON.
        #[arg(
            long,
            default_value = "contracts/reports/mens-harness-corpus-v97-provenance.json"
        )]
        provenance_out: std::path::PathBuf,
        /// Maximum mono rows to keep after dedup capping.
        #[arg(long, default_value_t = 3500)]
        target_max_rows: usize,
        /// Deterministic RNG seed.
        #[arg(long, default_value_t = 42)]
        seed: u64,
    },
    /// Build v9.8 learner + oracle-verified capability-slice `harness` corpus and provenance (`HARN-07`).
    #[command(name = "build-harness-v98")]
    BuildHarnessV98 {
        /// Output directory for `train.jsonl`.
        #[arg(long, default_value = "target/dogfood_v98/harness_train")]
        out_dir: std::path::PathBuf,
        /// Path to write provenance JSON.
        #[arg(
            long,
            default_value = "contracts/reports/mens-harness-corpus-v98-provenance.json"
        )]
        provenance_out: std::path::PathBuf,
        /// Paths to sealed `TrainingRecordV2` learner snapshots.
        #[arg(long = "learner-snapshot")]
        learner_snapshots: Vec<std::path::PathBuf>,
        /// Deterministic RNG seed.
        #[arg(long, default_value_t = 42)]
        seed: u64,
    },
    /// Distill verified Qwen CoT Rust trajectories (`v9.9`) via local Metal rejection sampling.
    DistillRustRft(distill_rust_rft::DistillRustRftArgs),
    /// Combine on-policy RFT, base-greedy anchor, and ORPO pairs into a firewall/length-verified Rust mix (`v10.3`).
    BuildRustSpokeMix(rust_spoke_mix::BuildRustSpokeMixArgs),
    /// Build a clean, 4-layer decontaminated, primitive-floored spoke dataset (`CORP-03..05`).
    #[command(name = "build-spoke-dataset")]
    BuildSpokeDataset(build_spoke_dataset::BuildSpokeDatasetArgs),
}

/// Execute the native training data extraction or validation logic.
pub async fn run(action: CorpusAction) -> Result<()> {
    match action {
        CorpusAction::Fingerprint => stats::run_fingerprint().await,
        CorpusAction::Generate {
            output,
            force_regen,
            dry_run,
        } => generate::run_generate(output, force_regen, dry_run).await,
        CorpusAction::Extract {
            dir,
            output,
            pool,
            report,
        } => generate::run_extract(dir.as_deref(), &output, &pool, report.as_deref()).await,
        CorpusAction::ExtractRs { dir, output } => {
            let config = vox_corpus::corpus::extract_rs::ExtractRsConfig {
                root: dir,
                ..Default::default()
            };
            let pairs = vox_corpus::corpus::extract_rs::walk_and_extract(&config)?;
            let count = vox_corpus::corpus::extract_rs::write_to_jsonl(&pairs, &output)?;
            println!(
                "✓ Extracted {} Rust source pairs → {}",
                count,
                output.display()
            );
            Ok(())
        }
        CorpusAction::ExtractDocs { dir, output } => {
            let config = vox_corpus::corpus::extract_docs::ExtractDocsConfig {
                root: dir,
                ..Default::default()
            };
            let pairs = vox_corpus::corpus::extract_docs::walk_and_extract_docs(&config)?;
            let count = vox_corpus::corpus::extract_docs::write_docs_to_jsonl(&pairs, &output)?;
            println!(
                "✓ Extracted {} documentation pairs → {}",
                count,
                output.display()
            );
            Ok(())
        }
        CorpusAction::ExtractGsd { dir, output } => {
            let _ = vox_corpus::corpus::extract_gsd::extract_and_write_all_learnings(&dir);
            let config = vox_corpus::corpus::extract_gsd::ExtractGsdConfig {
                root: dir,
                ..Default::default()
            };
            let pairs = vox_corpus::corpus::extract_gsd::extract_gsd_corpus(&config)?;
            let count = vox_corpus::corpus::extract_gsd::write_gsd_to_jsonl(&pairs, &output)?;
            println!(
                "✓ Extracted {} GSD workflow pairs → {}",
                count,
                output.display()
            );
            Ok(())
        }
        CorpusAction::RustMine { source_dir, output } => {
            generate::run_rust_mine(&source_dir, &output).await
        }
        CorpusAction::Mutate {
            source_dir,
            count,
            output,
        } => generate::run_mutate(&source_dir, count, &output).await,
        CorpusAction::Validate {
            input,
            output,
            no_recheck,
            quarantine,
            report,
            reward_hook,
        } => {
            let out = output.as_deref().unwrap_or(&input);
            validate::run_validate(
                &input,
                out,
                !no_recheck,
                quarantine.as_deref(),
                report.as_deref(),
                reward_hook.as_deref(),
            )
            .await
        }
        CorpusAction::DiversityCheck {
            input,
            min_diversity,
            domain,
        } => generate::run_diversity_check(&input, min_diversity, domain.as_deref()).await,
        CorpusAction::Pairs {
            input,
            output,
            docs,
        } => generate::run_pairs(&input, &output, &docs).await,
        CorpusAction::Prompt { output } => generate::run_prompt(&output).await,
        CorpusAction::Eval {
            input,
            output,
            print_summary,
        } => stats::run_eval(&input, &output, print_summary).await,
        CorpusAction::Mix {
            config,
            allow_missing_sources,
        } => {
            if let Ok(cfg) = vox_corpus::corpus::mix::MixConfigSchema::load(&config) {
                let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
                vox_corpus::training::mix_prepare::ensure_missing_mix_sources(&cfg, &cwd);
            }
            vox_corpus::corpus::run_mix_with_options(
                &config,
                None,
                vox_corpus::corpus::MixRunOptions {
                    strict: !allow_missing_sources,
                    write_report: true,
                },
            )
        }
        CorpusAction::Replay {
            chatml: _chatml,
            min_score: _min_score,
            output: _output,
            limit: _limit,
        } => {
            #[cfg(feature = "database")]
            {
                let db = vox_db::VoxDb::connect_default()
                    .await
                    .context("Replay requires a database connection (set VOX_DB_URL)")?;
                let rows =
                    vox_corpus::arca_replay::extract_arca_pairs(&db, _limit, _chatml, _min_score)
                        .await
                        .context("Failed to extract Arca replay pairs")?;
                let parent = _output.parent().unwrap_or(std::path::Path::new("."));
                tokio::fs::create_dir_all(parent).await?;
                let mut body = String::new();
                for row in &rows {
                    body.push_str(&serde_json::to_string(row)?);
                    body.push('\n');
                }
                tokio::fs::write(&_output, body)
                    .await
                    .with_context(|| format!("Cannot create output: {}", _output.display()))?;
                println!(
                    "✓ Wrote {} replay pairs → {}",
                    rows.len(),
                    _output.display()
                );
            }
            #[cfg(not(feature = "database"))]
            {
                eprintln!(
                    "Replay requires the `database` feature. Rebuild with --features database"
                );
            }
            Ok(())
        }
        CorpusAction::Dogfood { output, limit } => {
            let db = vox_db::VoxDb::connect_default()
                .await
                .context("dogfood-export requires DB connection")?;
            let exporter = vox_corpus::corpus::dogfood::DogfoodExporter::new(&db);

            if let Some(p) = output.parent() {
                tokio::fs::create_dir_all(p).await?;
            }

            let mut file = std::fs::File::create(&output)?;
            let count = exporter.export_agent_traces(limit, &mut file).await?;
            println!(
                "✓ Exported {} high-quality agent traces → {}",
                count,
                output.display()
            );
            Ok(())
        }
        CorpusAction::DpoDogfood { output, limit } => {
            let db = vox_db::VoxDb::connect_default()
                .await
                .context("dpo-dogfood-export requires DB connection")?;

            if let Some(p) = output.parent() {
                tokio::fs::create_dir_all(p).await?;
            }

            let count = vox_corpus::corpus::dpo::export_dogfood_dpo(&db, limit, &output).await?;
            println!(
                "✓ Exported {} agent DPO preference pairs → {}",
                count,
                output.display()
            );
            Ok(())
        }
        CorpusAction::Stats { input } => stats::run_stats(&input).await,
        CorpusAction::ReviewExport {
            repository_id,
            limit,
            output,
        } => {
            let db = vox_db::VoxDb::connect_default()
                .await
                .context("review-export requires DB connection")?;
            let findings = db
                .list_external_review_findings_for_training_window(&repository_id, limit)
                .await
                .context("list external review findings for export")?;
            let mut rows = Vec::new();
            for f in findings {
                let prompt = format!(
                    "Review finding in {}:{} category={} severity={}: {}",
                    f.file_path.as_deref().unwrap_or("global"),
                    f.line_start.unwrap_or(0),
                    f.category,
                    f.severity,
                    f.title
                );
                let response = f.suggested_fix.clone().unwrap_or_else(|| f.details.clone());
                rows.push(
                    vox_corpus::external_review_replay::ExternalReviewReplayRow {
                        prompt,
                        response,
                        category: f.category,
                        severity: f.severity,
                        placement_kind: f.placement_kind,
                        source_id: f.finding_identity,
                        repository_id: f.repository_id,
                        pr_number: f.pr_number,
                        file_path: f.file_path,
                        line_start: f.line_start,
                        correctness_state: f.status,
                        sample_kind: "review_fix_pairs".to_string(),
                    },
                );
            }
            vox_corpus::external_review_replay::validate_external_review_rows(&rows)
                .context("validate extracted review rows")?;
            let parent = output.parent().unwrap_or(std::path::Path::new("."));
            tokio::fs::create_dir_all(parent).await?;
            let mut body = String::new();
            for row in &rows {
                body.push_str(&serde_json::to_string(row)?);
                body.push('\n');
            }
            tokio::fs::write(&output, body).await?;
            println!(
                "✓ Wrote {} review-derived rows -> {}",
                rows.len(),
                output.display()
            );
            Ok(())
        }
        CorpusAction::ReviewValidate { input } => {
            let raw: String = read_utf8_path_capped_async(&input).await?;
            let mut rows = Vec::new();
            for (idx, line) in raw.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                let row: vox_corpus::external_review_replay::ExternalReviewReplayRow =
                    serde_json::from_str(line)
                        .with_context(|| format!("parse review row at line {}", idx + 1))?;
                rows.push(row);
            }
            vox_corpus::external_review_replay::validate_external_review_rows(&rows)?;
            println!("✓ Review dataset valid: {} rows", rows.len());
            Ok(())
        }
        CorpusAction::ReviewStats { input } => stats::run_review_stats(&input).await,
        CorpusAction::DogfoodConvert { input, output } => {
            let raw: String = read_utf8_path_capped_async(&input).await?;
            let mut out = String::new();
            let mut converted = 0;
            // Best effort parse as Vox ToolTraceRecord
            for line in raw.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
                    if let Some(_msgs) = value.get("messages") {
                        // Already formatted
                        out.push_str(line);
                        out.push('\n');
                        converted += 1;
                        continue;
                    }
                    if let Some(tool) = value.get("tool").and_then(|t| t.as_str()) {
                        let ok = value
                            .get("success")
                            .and_then(|t| t.as_bool())
                            .unwrap_or(false);
                        if !ok {
                            continue;
                        }
                        let args = value.get("args_json").unwrap_or(&serde_json::Value::Null);
                        let user = format!("Call tool `{}` with: {}", tool, args);
                        let asst = value
                            .get("result_preview")
                            .and_then(|t| t.as_str())
                            .unwrap_or("[ok]");
                        let chatml = serde_json::json!({
                            "messages": [
                                {"role": "user", "content": user},
                                {"role": "assistant", "content": asst}
                            ],
                            "category": "tool_trace",
                            "tool": tool,
                        });
                        out.push_str(&serde_json::to_string(&chatml)?);
                        out.push('\n');
                        converted += 1;
                    }
                }
            }
            if let Some(p) = output.parent() {
                tokio::fs::create_dir_all(p).await?;
            }
            tokio::fs::write(&output, out).await?;
            println!(
                "✓ Converted {} dogfood traces -> {}",
                converted,
                output.display()
            );
            Ok(())
        }
        CorpusAction::HealToDpo { input, output } => {
            generate::run_heal_to_dpo(input, &output).await
        }
        CorpusAction::ResearchGen { output, count } => {
            if let Some(p) = output.parent() {
                tokio::fs::create_dir_all(p).await?;
            }
            let mut file = std::fs::File::create(&output)?;
            let actual = vox_corpus::research_gen::generate_research_chains(&mut file, count)?;
            println!(
                "✓ Generated {} research multi-hop chains -> {}",
                actual,
                output.display()
            );
            Ok(())
        }
        CorpusAction::CurateProse {
            input,
            output,
            min_score,
            quarantine,
        } => generate::run_curate_prose(&input, &output, min_score, quarantine.as_deref()).await,
        CorpusAction::ReviewToDpo { input, output } => {
            let count = vox_corpus::corpus::dpo::review_findings_to_dpo(&input, &output)
                .with_context(|| format!("review-to-dpo: {}", input.display()))?;
            println!(
                "✓ Mined {} rust_review DPO pairs → {}",
                count,
                output.display()
            );
            Ok(())
        }
        CorpusAction::TraceIngest {
            input,
            output,
            min_diversity,
        } => {
            let count = vox_corpus::corpus::trace_ingest::generate_agent_traces_sft_file(
                &input,
                &output,
                min_diversity,
            )
            .with_context(|| format!("trace-ingest: {}", input.display()))?;
            println!(
                "✓ Ingested {} agent trace SFT rows → {}",
                count,
                output.display()
            );
            Ok(())
        }
        CorpusAction::BackTranslate {
            input,
            output,
            cache,
            bench,
            max_rows,
            round_trip,
            llm,
        } => {
            let backend = synth::FacadeBackend::from_args(&llm, 1024)?;
            let opts = back_translate::BackTranslateOpts {
                input,
                output,
                cache,
                bench,
                max_rows,
                round_trip,
                max_spend_usd: llm.max_spend_usd,
                usd_per_1k_tokens: llm.usd_per_1k_tokens,
                apply: llm.apply,
            };
            back_translate::run_back_translate(&opts, &backend)
                .await
                .map(|_| ())
        }
        CorpusAction::Rft {
            input,
            output,
            bench,
            k,
            max_per_task,
            max_tasks,
            temperature,
            llm,
        } => {
            let backend = synth::FacadeBackend::from_args(&llm, 1024)?;
            let opts = rft::RftOpts {
                input,
                output,
                bench,
                k,
                max_per_task,
                max_tasks,
                temperature,
                max_spend_usd: llm.max_spend_usd,
                usd_per_1k_tokens: llm.usd_per_1k_tokens,
                apply: llm.apply,
            };
            rft::run_rft(&opts, &backend).await.map(|_| ())
        }
        CorpusAction::ReadinessCheck {
            spoke,
            input,
            min_rows,
            min_diversity,
            output,
        } => {
            // Resolve per-spoke defaults then apply overrides.
            let (default_rows, default_diversity) = spoke_readiness_defaults(&spoke);
            let effective_rows = min_rows.unwrap_or(default_rows);
            let effective_diversity = min_diversity.unwrap_or(default_diversity);

            // Load corpus rows if an input file was provided.
            let rows: Vec<serde_json::Value> = if let Some(ref path) = input {
                let raw = read_utf8_path_capped_async(path)
                    .await
                    .with_context(|| format!("readiness: cannot read {}", path.display()))?;
                raw.lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        serde_json::from_str(l)
                            .with_context(|| format!("readiness: bad JSONL line: {l}"))
                    })
                    .collect::<Result<Vec<_>>>()?
            } else {
                Vec::new()
            };

            let report = run_readiness_check(&spoke, &rows, effective_rows, effective_diversity);

            // Serialise the report.
            let json = serde_json::to_string_pretty(&serde_json::json!({
                "spoke": spoke,
                "rows": report.rows,
                "ast_diversity": report.ast_diversity,
                "rows_ok": report.rows_ok,
                "diversity_ok": report.diversity_ok,
                "ready": report.ready,
                "thresholds": {
                    "min_rows": effective_rows,
                    "min_ast_diversity": effective_diversity,
                },
            }))?;

            if let Some(p) = output.parent()
                && !p.as_os_str().is_empty()
            {
                tokio::fs::create_dir_all(p).await?;
            }
            tokio::fs::write(&output, &json).await?;

            if report.ready {
                println!(
                    "✓ Corpus READY — spoke={spoke} rows={} diversity={:.3} → {}",
                    report.rows,
                    report.ast_diversity,
                    output.display()
                );
                Ok(())
            } else {
                eprintln!(
                    "✗ Corpus NOT READY — spoke={spoke} rows={}/{} diversity={:.3}/{:.3} → {}",
                    report.rows,
                    effective_rows,
                    report.ast_diversity,
                    effective_diversity,
                    output.display()
                );
                std::process::exit(1);
            }
        }
        CorpusAction::DistillGaps(args) => distill_gaps::run_distill_gaps(args).await,
        CorpusAction::BuildV7(args) => build_v7::run_build_v7(args).await,
        CorpusAction::BuildRustV97 {
            out_dir,
            provenance_out,
            target_max_rows,
            seed,
        } => {
            let repo_root = std::env::current_dir()?;
            let cfg = vox_corpus::corpus::rust_authoring::RustV97Config {
                repo_root,
                out_dir,
                target_max_rows,
                seed,
                ..Default::default()
            };
            let prov = vox_corpus::corpus::rust_authoring::build_rust_v97_corpus(&cfg)?;
            if let Some(parent) = provenance_out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&provenance_out, serde_json::to_string_pretty(&prov)?)?;
            println!(
                "Built rust v97 corpus: {} rows -> {} (provenance: {})",
                prov.final_rows,
                prov.output_path,
                provenance_out.display()
            );
            Ok(())
        }
        CorpusAction::BuildRustV98 {
            out_dir,
            provenance_out,
            seed,
        } => {
            let repo_root = std::env::current_dir()?;
            let cfg = vox_corpus::corpus::rust_v98_exec::RustV98ExecConfig {
                repo_root,
                out_dir,
                seed,
                ..Default::default()
            };
            let prov = vox_corpus::corpus::rust_v98_exec::build_rust_v98_exec_corpus(&cfg)?;
            if let Some(parent) = provenance_out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&provenance_out, serde_json::to_string_pretty(&prov)?)?;
            println!(
                "Built rust v98 exec-verified corpus: kept={} (thinking={}, direct={}, compile_fail={}, test_fail={}, rust_bench_overlaps={}) -> {} (provenance: {})",
                prov.kept_exec_verified,
                prov.thinking_mode_rows,
                prov.direct_mode_rows,
                prov.dropped_compile_fail,
                prov.dropped_test_fail,
                prov.rust_bench_overlaps,
                prov.output_path,
                provenance_out.display()
            );
            Ok(())
        }
        CorpusAction::BuildHarnessV97 {
            out_dir,
            provenance_out,
            target_max_rows,
            seed,
        } => {
            let repo_root = std::env::current_dir()?;
            let cfg = vox_corpus::corpus::harness_union::HarnessV97Config {
                repo_root,
                out_dir,
                target_max_rows,
                seed,
                ..Default::default()
            };
            let prov = vox_corpus::corpus::harness_union::build_harness_v97_corpus(&cfg)?;
            if let Some(parent) = provenance_out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&provenance_out, serde_json::to_string_pretty(&prov)?)?;
            println!(
                "Built harness v97 corpus: mono={} tool_sel={} arg_gen={} -> {} (provenance: {})",
                prov.mono_rows,
                prov.tool_selection_rows,
                prov.argument_generation_rows,
                prov.mono_output_path,
                provenance_out.display()
            );
            Ok(())
        }
        CorpusAction::BuildHarnessV98 {
            out_dir,
            provenance_out,
            learner_snapshots,
            seed,
        } => {
            let repo_root = std::env::current_dir()?;
            let cfg = vox_corpus::corpus::harness_v98::HarnessV98Config {
                repo_root,
                out_dir,
                learner_snapshot_paths: learner_snapshots,
                seed,
                ..Default::default()
            };
            let prov = vox_corpus::corpus::harness_v98::build_harness_v98_corpus(&cfg)?;
            if let Some(parent) = provenance_out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&provenance_out, serde_json::to_string_pretty(&prov)?)?;
            println!(
                "Built harness v98 corpus: total={} (thinking={}, live={}, core={}, skill_dispatch={}, patch_edit={}, injection_resist={}, condense={}, vox_native={}, heldout_overlaps={}) -> {} (provenance: {})",
                prov.total_rows,
                prov.thinking_mode_rows,
                prov.live_session_rows,
                prov.agent_episodes_core_rows,
                prov.skill_dispatch_rows,
                prov.patch_edit_rows,
                prov.injection_resist_rows,
                prov.condense_rows,
                prov.vox_native_rows,
                prov.heldout_overlaps,
                prov.output_path,
                provenance_out.display()
            );
            Ok(())
        }
        CorpusAction::DistillRustRft(args) => distill_rust_rft::run_distill_rust_rft_cli(args),
        CorpusAction::BuildRustSpokeMix(args) => rust_spoke_mix::run_build_rust_spoke_mix_cli(args),
        CorpusAction::BuildSpokeDataset(args) => {
            build_spoke_dataset::run_build_spoke_dataset_cli(args)
        }
    }
}

/// Default (min_rows, min_ast_diversity) thresholds for each B2 spoke.
///
/// These mirror the B2.5 spike thresholds.  The caller may override either
/// value via CLI flags.
pub(crate) fn spoke_readiness_defaults(spoke: &str) -> (usize, f64) {
    match spoke {
        "tool-selection" | "argument-generation" => (500, 0.30),
        "vox-lang" => (1000, 0.50),
        "rust" => (800, 0.40),
        "agents" => (500, 0.30),
        _ => (500, 0.30), // safe default for unknown spokes
    }
}

/// Synchronous readiness check that can be called from tests without async.
///
/// Accepts pre-loaded rows and explicit thresholds so tests don't need I/O.
pub fn run_readiness_check(
    _spoke: &str,
    rows: &[serde_json::Value],
    min_rows: usize,
    min_ast_diversity: f64,
) -> vox_corpus::corpus::corpus_readiness::ReadinessReport {
    vox_corpus::corpus::corpus_readiness::assess_corpus_readiness(
        rows,
        &vox_corpus::corpus::corpus_readiness::MinReadiness {
            min_rows,
            min_ast_diversity,
        },
    )
}

#[cfg(test)]
mod readiness_tests {
    use super::*;

    #[test]
    fn readiness_command_exits_nonzero_when_not_ready() {
        // Empty corpus should never be ready.
        let report = run_readiness_check("vox-lang", &[], 1000, 0.5);
        assert!(!report.ready, "empty corpus should not be ready");
        assert_eq!(report.rows, 0);
    }

    #[test]
    fn spoke_defaults_vox_lang() {
        let (rows, div) = spoke_readiness_defaults("vox-lang");
        assert_eq!(rows, 1000);
        assert!((div - 0.50).abs() < f64::EPSILON);
    }

    #[test]
    fn spoke_defaults_rust() {
        let (rows, div) = spoke_readiness_defaults("rust");
        assert_eq!(rows, 800);
        assert!((div - 0.40).abs() < f64::EPSILON);
    }

    #[test]
    fn spoke_defaults_tool_selection() {
        let (rows, div) = spoke_readiness_defaults("tool-selection");
        assert_eq!(rows, 500);
        assert!((div - 0.30).abs() < f64::EPSILON);
    }
}
