//! `vox mens predict-eval`: run one frozen prediction set against a loopback `vox mens serve`
//! endpoint, score it under the pre-registered rule, write the report and (with `--record`) the
//! hash-bound offline result the engine's gate reads (664-07, PRED-06).
//!
//! The command evaluates only what this build embeds: the prompts file and the set it reads from
//! disk must have the digests the binary carries, so a stale binary cannot record a result for
//! newer files. Requests are built and outputs filtered by the same
//! `vox_populi::mens::predict_core` functions the engine uses. The base pin comes from the
//! snapshot directory path, never from a flag, and only synthetic set text leaves the process,
//! to the loopback endpoint. Any failed request aborts the run: no report, no record.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use vox_actor_runtime::llm::{LlmChatMessage, LlmConfig, llm_stream_measured};
use vox_eval::suite_report::{SuiteItem, SuiteReport};
use vox_populi::mens::frozen_baselines::file_blake3;
use vox_populi::mens::predict_base::{PREDICT_BASE_PIN, served_model_name_of};
use vox_populi::mens::predict_core::{
    Kind, LOGIC_VERSION, apply_filter, build_messages, caps_blake3, prompts_blake3,
};
use vox_populi::mens::predict_offline::{
    Baseline, Baselines, OFFLINE_REL, OfflineEntry, OfflineFile, parse_offline, set_text,
    upsert_entry,
};
use vox_populi::mens::predict_score::{SCORER_ID, echo_passed, score_item};
use vox_populi::mens::predict_set::{SetFile, SetTier, parse_set, validate_set};
use vox_populi::mens::predict_tier::base_pin_from_snapshot;

use super::predict_bench::check_loopback;

const REQUEST_TIMEOUT_MS: u64 = 60_000;
const PROMPTS_REL: &str = "contracts/mens/predict-prompts.v1.json";

fn parse_kind(s: &str) -> Result<Kind, String> {
    Kind::parse(s)
        .ok_or_else(|| format!("unknown kind {s:?} (next_prompt, live_ghost, reply_chips)"))
}

fn parse_tier(s: &str) -> Result<SetTier, String> {
    SetTier::parse(s).ok_or_else(|| format!("unknown set {s:?} (dev, gate)"))
}

#[derive(Debug, clap::Args)]
pub struct PredictEvalArgs {
    /// Which prediction kind to evaluate: next_prompt, live_ghost or reply_chips.
    #[arg(long, value_parser = parse_kind)]
    pub kind: Kind,
    /// Which frozen set: `dev` (tuning only, never recorded) or `gate`.
    #[arg(long = "set", value_parser = parse_tier)]
    pub set: SetTier,
    /// Loopback serve endpoint (e.g. `http://127.0.0.1:11436`).
    #[arg(long)]
    pub endpoint: String,
    /// The snapshot directory the endpoint serves; the base pin is derived from it.
    #[arg(long)]
    pub model_dir: PathBuf,
    /// Where to write the suite report (default: a gitignored run directory, or the tracked
    /// report path with `--record`).
    #[arg(long)]
    pub report_out: Option<PathBuf>,
    /// Record the result in the tracked offline file (gate set only).
    #[arg(long)]
    pub record: bool,
    /// Workspace root holding `contracts/` (default: the current directory).
    #[arg(long)]
    pub repo_root: Option<PathBuf>,
}

/// `models--Org--Repo/snapshots/<rev>` tail of a model directory, as a pin.
fn pin_of(model_dir: &Path) -> Result<String, String> {
    base_pin_from_snapshot(&model_dir.to_string_lossy())
}

fn set_rel(kind: Kind, tier: SetTier) -> String {
    format!(
        "contracts/mens/predict-suites/{}.{}.v1.json",
        kind.slug(),
        tier.slug()
    )
}

fn safe_rel(rel: &str) -> bool {
    !rel.is_empty()
        && Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// Refusals that need no request. Returns the pin, the served name and the validated set.
fn preflight(args: &PredictEvalArgs, root: &Path) -> Result<(String, String, SetFile, String)> {
    check_loopback(&args.endpoint).map_err(anyhow::Error::msg)?;
    if args.record && args.set == SetTier::Dev {
        bail!(
            "--record is for the gate set only: the dev set is a tuning surface and is never recorded"
        );
    }
    let pin = pin_of(&args.model_dir).map_err(anyhow::Error::msg)?;
    if pin != PREDICT_BASE_PIN {
        bail!("model directory is {pin}, not the pinned base {PREDICT_BASE_PIN}");
    }
    let served = served_model_name_of(&pin).ok_or_else(|| anyhow!("no served name for {pin}"))?;
    if file_blake3(&root.join(PROMPTS_REL)).map_err(anyhow::Error::msg)? != prompts_blake3() {
        bail!("the prompts file differs from the one this build embeds: rebuild the binary first");
    }
    let rel = set_rel(args.kind, args.set);
    let set_path = root.join(&rel);
    let text = std::fs::read_to_string(&set_path)
        .with_context(|| format!("cannot read {rel} under {}", root.display()))?;
    if text != set_text(args.kind, args.set) {
        bail!("{rel} differs from the set this build embeds: rebuild the binary first");
    }
    let set = parse_set(&text).map_err(anyhow::Error::msg)?;
    validate_set(&set, args.kind, args.set)
        .map_err(|errs| anyhow!("{rel} fails validation: {}", errs.join("; ")))?;
    Ok((pin, served, set, rel))
}

/// The endpoint must list the model the pin names.
async fn verify_served(endpoint: &str, served: &str) -> Result<()> {
    let url = format!("{}/v1/models", endpoint.trim_end_matches('/'));
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;
    let body: serde_json::Value = http
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let listed = body["data"]
        .as_array()
        .map(|a| a.iter().any(|m| m["id"].as_str() == Some(served)))
        .unwrap_or(false);
    if !listed {
        bail!("the endpoint does not serve {served}: refusing to evaluate another model");
    }
    Ok(())
}

fn config(endpoint: &str, served: &str, kind: Kind) -> LlmConfig {
    LlmConfig {
        provider: "voxlocal".to_string(),
        model: served.to_string(),
        cost_per_1k: None,
        base_url: Some(format!(
            "{}/v1/chat/completions",
            endpoint.trim_end_matches('/')
        )),
        api_key: None,
        temperature: Some(0.0),
        top_p: None,
        seed: None,
        max_tokens: Some(kind.max_output_tokens()),
        reasoning_max_tokens: None,
        response_format: None,
        tools: None,
        tool_choice: None,
        timeout_ms: Some(REQUEST_TIMEOUT_MS),
        telemetry_session_id: None,
        telemetry_user_id: None,
        telemetry_task_category: None,
        telemetry_strength_tag: None,
        telemetry_trace_id: None,
        telemetry_attempt_number: None,
        telemetry_skip_interaction: true,
    }
}

fn wire(kind: Kind, item: &vox_populi::mens::predict_set::SetItem) -> Vec<LlmChatMessage> {
    build_messages(kind, &item.context, item.draft.as_deref())
        .into_iter()
        .map(|m| LlmChatMessage {
            role: m.role.to_string(),
            content: m.content,
            ..Default::default()
        })
        .collect()
}

/// Score every item against the endpoint. Any failure aborts: no partial result.
async fn run_items(args: &PredictEvalArgs, served: &str, set: &SetFile) -> Result<Vec<SuiteItem>> {
    let mut items = Vec::with_capacity(set.items.len());
    for item in &set.items {
        let done = llm_stream_measured(
            wire(args.kind, item),
            config(&args.endpoint, served, args.kind),
        )
        .await
        .map_err(|e| anyhow!("request for {} failed: {e}", item.id))?;
        let predictions = apply_filter(
            args.kind,
            &item.context,
            item.draft.as_deref(),
            &done.content,
        );
        let sc = score_item(&predictions, &item.references);
        let reason = if sc.empty {
            "empty filtered prediction".to_string()
        } else {
            format!("f1 {:.3}", sc.f1)
        };
        items.push(SuiteItem {
            id: item.id.clone(),
            group: item.group.clone(),
            passed: sc.passed,
            reason,
        });
    }
    Ok(items)
}

fn build_report(
    args: &PredictEvalArgs,
    pin: &str,
    served: &str,
    rel: &str,
    items: Vec<SuiteItem>,
    set_blake3: &str,
) -> SuiteReport {
    let decode = serde_json::json!({
        "temperature": 0.0,
        "max_tokens": args.kind.max_output_tokens(),
        "timeout_ms": REQUEST_TIMEOUT_MS,
    });
    let inputs: BTreeMap<String, String> = [
        ("set".to_string(), rel.to_string()),
        ("set_blake3".to_string(), set_blake3.to_string()),
        ("scorer".to_string(), SCORER_ID.to_string()),
        ("prompts_blake3".to_string(), prompts_blake3()),
        ("caps_blake3".to_string(), caps_blake3()),
        ("logic_version".to_string(), LOGIC_VERSION.to_string()),
    ]
    .into();
    SuiteReport::from_episode_scores(
        format!("predict_{}", args.kind.slug()),
        format!("{served} {pin}"),
        items,
        decode,
        inputs,
    )
}

/// Write `text` to `path` through a sibling temp file and a rename.
fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("out")
    ));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Where the report goes. Recording needs a plain path relative to the workspace root (the
/// entry names it); otherwise `--report-out` or a gitignored run directory.
fn report_target(args: &PredictEvalArgs, root: &Path) -> Result<(PathBuf, String)> {
    if args.record {
        let rel = match &args.report_out {
            Some(p) => p.to_string_lossy().into_owned(),
            None => format!(
                "contracts/reports/predict-offline/{}.{}.v1.json",
                args.kind.slug(),
                args.set.slug()
            ),
        };
        if !safe_rel(&rel) {
            bail!(
                "--report-out must be a plain path relative to the workspace root when recording"
            );
        }
        return Ok((root.join(&rel), rel));
    }
    let path = args.report_out.clone().unwrap_or_else(|| {
        root.join(format!(
            "mens/runs/predict-eval/{}.{}.report.json",
            args.kind.slug(),
            args.set.slug()
        ))
    });
    Ok((path, String::new()))
}

/// Evaluate, write the report and optionally record. Returns `(passed, n)`.
pub async fn evaluate(args: &PredictEvalArgs, root: &Path) -> Result<(usize, usize)> {
    let (pin, served, set, rel) = preflight(args, root)?;
    let (report_path, report_rel) = report_target(args, root)?;
    verify_served(&args.endpoint, &served).await?;
    let items = run_items(args, &served, &set).await?;
    let set_blake3 = file_blake3(&root.join(&rel)).map_err(anyhow::Error::msg)?;
    let report = build_report(args, &pin, &served, &rel, items, &set_blake3);
    write_atomic(
        &report_path,
        &(serde_json::to_string_pretty(&report)? + "\n"),
    )?;
    if args.record {
        record(
            args,
            root,
            &pin,
            (&rel, &set_blake3),
            &report_rel,
            &report,
            &set,
        )?;
    }
    Ok((report.passed, report.n))
}

/// Upsert the entry for this run: every digest is computed from the files as written.
fn record(
    args: &PredictEvalArgs,
    root: &Path,
    pin: &str,
    (rel, set_blake3): (&str, &str),
    report_rel: &str,
    report: &SuiteReport,
    set: &SetFile,
) -> Result<()> {
    let echo = echo_passed(args.kind, &set.items);
    let n = report.n;
    let entry = OfflineEntry {
        report: report_rel.to_string(),
        report_blake3: file_blake3(&root.join(report_rel)).map_err(anyhow::Error::msg)?,
        items: rel.to_string(),
        items_blake3: set_blake3.to_string(),
        prompt_blake3: prompts_blake3(),
        caps_blake3: caps_blake3(),
        logic_version: LOGIC_VERSION,
        scorer: SCORER_ID.to_string(),
        n,
        passed: report.passed,
        pass_rate: report.passed as f64 / n as f64,
        baselines: Baselines {
            last_message_echo: Baseline {
                n,
                passed: echo,
                pass_rate: echo as f64 / n as f64,
            },
        },
        recorded_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        hardware: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        build: format!("vox-ml-cli {}", env!("CARGO_PKG_VERSION")),
    };
    let offline_path = root.join(OFFLINE_REL);
    let mut file = match std::fs::read_to_string(&offline_path) {
        Ok(t) => parse_offline(&t).map_err(|e| anyhow!("cannot read {OFFLINE_REL}: {e:?}"))?,
        Err(_) => OfflineFile::empty(),
    };
    upsert_entry(&mut file, pin, args.kind, entry);
    write_atomic(
        &offline_path,
        &(serde_json::to_string_pretty(&file)? + "\n"),
    )
}

pub async fn run(args: PredictEvalArgs) -> Result<()> {
    let root = match &args.repo_root {
        Some(r) => r.clone(),
        None => std::env::current_dir()?,
    };
    let (passed, n) = evaluate(&args, &root).await?;
    println!(
        "predict-eval {} {}: {passed}/{n} passed",
        args.kind.slug(),
        args.set.slug()
    );
    Ok(())
}

#[cfg(all(test, feature = "execution-api"))]
#[path = "predict_eval_tests.rs"]
mod tests;
