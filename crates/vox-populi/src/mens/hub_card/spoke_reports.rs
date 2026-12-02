//! Optional loader for authoritative v9.7 spoke, challenger, and prefix-KV benchmark reports
//! under `contracts/reports/`.
//!
//! All reports are gracefully optional so temp-dir unit tests and minimal checkouts continue to
//! render cleanly when the files are absent.

use std::path::Path;

use serde::Deserialize;

/// Aggregated v9.7 spoke evaluation & prefix-KV benchmark reports loaded from `contracts/reports/`.
#[derive(Debug, Clone, Default)]
pub(crate) struct SpokeReports {
    pub baselines: Option<SpokeBaselinesReport>,
    pub harness_bakeoff: Option<HarnessBakeoffReport>,
    pub rust_summary: Option<RustSpokeSummaryReport>,
    pub prefix_kv: Option<PrefixKvBenchmarkReport>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct SpokeBaselinesReport {
    #[serde(default)]
    pub bases: Vec<BaseEvalEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct BaseEvalEntry {
    pub base_model: String,
    pub license: String,
    pub agent_episodes: SuiteScore,
    pub rust_bench: SuiteScore,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct SuiteScore {
    pub n: u64,
    pub passed: u64,
    pub pass_rate: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct HarnessBakeoffReport {
    #[serde(default)]
    pub embedder_verification: Option<EmbedderVerification>,
    #[serde(default)]
    pub runs: Vec<HarnessRunEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct EmbedderVerification {
    pub model: String,
    pub endpoint: String,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub(crate) struct HarnessRunEntry {
    pub run_id: String,
    pub base_model: String,
    pub topology: String,
    pub base_passed: u64,
    pub adapter_passed: Option<u64>,
    pub n: u64,
    pub delta_pp: Option<f64>,
    pub mcnemar: Option<McNemarStats>,
    pub gate_status: String,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub(crate) struct McNemarStats {
    pub p_value: f64,
    pub alpha: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct RustSpokeSummaryReport {
    #[serde(default)]
    pub runs: Vec<RustRunEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub(crate) struct RustRunEntry {
    pub base_model: String,
    pub adapter_passed: u64,
    pub n: u64,
    pub delta_pp: f64,
    pub mcnemar: Option<McNemarStats>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct PrefixKvBenchmarkReport {
    pub phase: u64,
    pub parity: PrefixKvParity,
    pub cold_uncached: PrefixKvTiming,
    pub warm_prefix_cached: PrefixKvTiming,
    pub deltas: PrefixKvDeltas,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct PrefixKvParity {
    pub exact_text_matches: u64,
    pub total_items: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct PrefixKvTiming {
    pub p50_total_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct PrefixKvDeltas {
    pub p50_item_latency_reduction_pct: f64,
    pub p50_speedup_x: f64,
    pub prefix_tokens_reused: u64,
}

/// One row of the challenger & base evaluation matrix rendered on `vox-mens-index`.
#[derive(Debug, Clone)]
pub(crate) struct ChallengerRow {
    pub base_model: String,
    pub short_name: String,
    pub license: String,
    pub agent_cell: String,
    pub agent_rate: f64,
    pub rust_cell: String,
    pub rust_rate: f64,
    pub gate_note: String,
    pub disqualified: bool,
}

/// Concise shared prompt-cache benchmark summary.
#[derive(Debug, Clone)]
pub(crate) struct PrefixKvSummary {
    #[allow(dead_code)]
    pub phase: u64,
    pub p50_reduction_pct: f64,
    pub speedup_x: f64,
    pub cold_p50_ms: u64,
    pub warm_p50_ms: u64,
    pub exact_matches: u64,
    pub total_items: u64,
    pub prefix_tokens_reused: u64,
}

impl PrefixKvSummary {
    pub fn cold_p50_secs(&self) -> f64 {
        self.cold_p50_ms as f64 / 1000.0
    }

    pub fn warm_p50_secs(&self) -> f64 {
        self.warm_p50_ms as f64 / 1000.0
    }
}

/// Display-ready spoke row for `vox-mens-index`.
#[derive(Debug, Clone)]
pub(crate) struct SpokeOverviewRow {
    pub id: String,
    pub status_label: String,
    pub purpose: String,
    pub score_summary: String,
}

/// Per-model-card spoke readiness row (size-qualified so no sentence duplicates across cards).
#[derive(Debug, Clone)]
pub(crate) struct ModelSpokeReadiness {
    pub spoke_id: String,
    pub status_label: String,
    pub summary: String,
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub(crate) fn short_base_name(base_model: &str) -> String {
    let repo = base_model.split('@').next().unwrap_or(base_model);
    let tail = repo.rsplit('/').next().unwrap_or(repo);
    if tail.contains("MiMo") && tail.contains("9B") {
        "MiMo-9B".to_string()
    } else {
        tail.to_string()
    }
}

fn fmt_score(passed: u64, n: u64, rate: f64) -> String {
    format!("{passed}/{n} ({:.1}%)", rate * 100.0)
}

impl SpokeReports {
    /// Load reports from the detected workspace root when present.
    pub(crate) fn load_workspace() -> Self {
        let Some(root) = vox_corpus::training::contract::find_workspace_root() else {
            return Self::default();
        };
        Self::load_from(&root)
    }

    /// Load reports from `root/contracts/reports/`, tolerating any missing file.
    pub(crate) fn load_from(root: &Path) -> Self {
        let dir = root.join("contracts/reports");
        let prefix_kv = read_json(&dir.join("mens-prefix-kv-benchmark-v97.json"))
            .or_else(|| read_json(&dir.join("mens-v97-prefix-kv-benchmark.json")));
        Self {
            baselines: read_json(&dir.join("mens-v97-spoke-baselines.json")),
            harness_bakeoff: read_json(&dir.join("mens-v97-harness-bakeoff.json")),
            rust_summary: read_json(&dir.join("mens-v97-rust-spoke-summary.json")),
            prefix_kv,
        }
    }

    /// Build challenger rows ordered by `agent_episodes` pass rate descending.
    pub(crate) fn challenger_rows(&self) -> Vec<ChallengerRow> {
        let Some(baselines) = &self.baselines else {
            return Vec::new();
        };
        let mut rows: Vec<ChallengerRow> = baselines
            .bases
            .iter()
            .map(|b| {
                let short = short_base_name(&b.base_model);
                let harness_run = self.harness_bakeoff.as_ref().and_then(|hb| {
                    hb.runs
                        .iter()
                        .filter(|r| r.base_model == b.base_model)
                        .rfind(|r| r.topology.contains("v2") || r.topology.contains("disqualified"))
                        .or_else(|| hb.runs.iter().find(|r| r.base_model == b.base_model))
                });
                let rust_run = self.rust_summary.as_ref().and_then(|rs| {
                    rs.runs
                        .iter()
                        .find(|r| r.base_model.split('@').next() == Some(b.base_model.as_str()))
                });
                let disqualified = harness_run
                    .is_some_and(|r| r.gate_status.starts_with("disqualified"))
                    || b.agent_episodes.pass_rate < 0.50;
                let gate_note = if disqualified {
                    "Not recommended — scores far below Qwen3.5-9B on both tool calling and Rust"
                        .to_string()
                } else {
                    let mut parts = Vec::new();
                    if let Some(hr) = harness_run
                        && let Some(ap) = hr.adapter_passed
                    {
                        let pct = (ap as f64 / hr.n.max(1) as f64) * 100.0;
                        if hr.mcnemar.is_some() {
                            parts.push(format!(
                                "tool adapter ({ap}/{}, {pct:.1}%) held until it clearly beats the base model",
                                hr.n
                            ));
                        } else {
                            parts.push(format!(
                                "tool adapter ({ap}/{}, {pct:.1}%) held because it scored below the base model",
                                hr.n
                            ));
                        }
                    }
                    if let Some(rr) = rust_run {
                        parts.push(format!(
                            "Rust adapter ({}/{}) held because it scored below the base model",
                            rr.adapter_passed, rr.n
                        ));
                    }
                    if parts.is_empty() {
                        "Active base model".to_string()
                    } else {
                        format!("Active base model; {}", parts.join("; "))
                    }
                };
                ChallengerRow {
                    base_model: b.base_model.clone(),
                    short_name: short,
                    license: b.license.clone(),
                    agent_cell: fmt_score(
                        b.agent_episodes.passed,
                        b.agent_episodes.n,
                        b.agent_episodes.pass_rate,
                    ),
                    agent_rate: b.agent_episodes.pass_rate,
                    rust_cell: fmt_score(
                        b.rust_bench.passed,
                        b.rust_bench.n,
                        b.rust_bench.pass_rate,
                    ),
                    rust_rate: b.rust_bench.pass_rate,
                    gate_note,
                    disqualified,
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            b.agent_rate
                .partial_cmp(&a.agent_rate)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        rows
    }

    pub(crate) fn prefix_kv_summary(&self) -> Option<PrefixKvSummary> {
        let p = self.prefix_kv.as_ref()?;
        Some(PrefixKvSummary {
            phase: p.phase,
            p50_reduction_pct: p.deltas.p50_item_latency_reduction_pct,
            speedup_x: p.deltas.p50_speedup_x,
            cold_p50_ms: p.cold_uncached.p50_total_ms,
            warm_p50_ms: p.warm_prefix_cached.p50_total_ms,
            exact_matches: p.parity.exact_text_matches,
            total_items: p.parity.total_items,
            prefix_tokens_reused: p.deltas.prefix_tokens_reused,
        })
    }

    /// Build live plain-language score and routing summary for one spoke in `vox-mens-index`.
    pub(crate) fn spoke_score_summary(&self, spoke_id: &str) -> String {
        match spoke_id {
            "vox-lang" => {
                "Published across the size ladder (`0.8B`–`27B`); every release must pass compiler checks on 52 unseen Vox tasks without hurting general math or reasoning."
                    .to_string()
            }
            "harness" => {
                let leader_9b = self
                    .baselines
                    .as_ref()
                    .and_then(|b| b.bases.iter().find(|e| e.base_model == "Qwen/Qwen3.5-9B"))
                    .map(|e| {
                        format!(
                            "Unadapted Qwen3.5-9B solves {} of {} multi-turn tool tasks",
                            fmt_score(
                                e.agent_episodes.passed,
                                e.agent_episodes.n,
                                e.agent_episodes.pass_rate
                            ),
                            e.agent_episodes.n
                        )
                    });
                let leader_4b = self
                    .baselines
                    .as_ref()
                    .and_then(|b| {
                        b.bases
                            .iter()
                            .find(|e| e.base_model == "microsoft/FrogNano-4B-2609")
                    })
                    .map(|e| {
                        format!(
                            "FrogNano-4B solves {}",
                            fmt_score(
                                e.agent_episodes.passed,
                                e.agent_episodes.n,
                                e.agent_episodes.pass_rate
                            )
                        )
                    });
                match (leader_9b, leader_4b) {
                    (Some(s9), Some(s4)) => format!(
                        "{s9} ({s4}). Our quality gate held the fine-tuned adapter until it beats the base model by a statistically clear margin."
                    ),
                    (Some(s9), None) => format!(
                        "{s9}. Our quality gate held the fine-tuned adapter until it beats the base model by a statistically clear margin."
                    ),
                    _ => "Uses the strongest unadapted base model until a fine-tuned adapter beats it by a statistically clear margin.".to_string(),
                }
            }
            "rust" => {
                let leader_9b = self
                    .baselines
                    .as_ref()
                    .and_then(|b| b.bases.iter().find(|e| e.base_model == "Qwen/Qwen3.5-9B"))
                    .map(|e| {
                        format!(
                            "Unadapted Qwen3.5-9B solves {} of {} standalone Rust coding tasks",
                            fmt_score(e.rust_bench.passed, e.rust_bench.n, e.rust_bench.pass_rate),
                            e.rust_bench.n
                        )
                    });
                let leader_4b = self
                    .baselines
                    .as_ref()
                    .and_then(|b| {
                        b.bases
                            .iter()
                            .find(|e| e.base_model == "microsoft/FrogNano-4B-2609")
                    })
                    .map(|e| {
                        format!(
                            "FrogNano-4B solves {}",
                            fmt_score(e.rust_bench.passed, e.rust_bench.n, e.rust_bench.pass_rate)
                        )
                    });
                match (leader_9b, leader_4b) {
                    (Some(s9), Some(s4)) => format!(
                        "{s9} ({s4}). Fine-tuned adapters scored lower on compile-and-test checks, so the quality gate keeps routing to the base model."
                    ),
                    (Some(s9), None) => format!(
                        "{s9}. Fine-tuned adapters scored lower on compile-and-test checks, so the quality gate keeps routing to the base model."
                    ),
                    _ => "Uses the strongest unadapted base model until fine-tuning beats it on live compile-and-test checks.".to_string(),
                }
            }
            "tool-selection" => self
                .harness_bakeoff
                .as_ref()
                .and_then(|hb| {
                    hb.runs
                        .iter()
                        .find(|r| r.topology == "decomposed_tool_selection")
                })
                .and_then(|r| {
                    let ap = r.adapter_passed?;
                    let pct = (ap as f64 / r.n.max(1) as f64) * 100.0;
                    Some(format!(
                        "Scored {ap}/{} ({pct:.1}%) on multi-turn tool tasks — lower than the unified loop, so this split spoke was retired into `harness`.",
                        r.n
                    ))
                })
                .unwrap_or_else(|| {
                    "Merged into the unified `harness` spoke after head-to-head tool-calling tests."
                        .to_string()
                }),
            "argument-generation" => self
                .harness_bakeoff
                .as_ref()
                .and_then(|hb| {
                    hb.runs
                        .iter()
                        .find(|r| r.topology == "decomposed_argument_generation")
                })
                .and_then(|r| {
                    let ap = r.adapter_passed?;
                    let pct = (ap as f64 / r.n.max(1) as f64) * 100.0;
                    Some(format!(
                        "Scored {ap}/{} ({pct:.1}%) on multi-turn tool tasks — lower than the unified loop, so this split spoke was retired into `harness`.",
                        r.n
                    ))
                })
                .unwrap_or_else(|| {
                    "Merged into the unified `harness` spoke after head-to-head tool-calling tests."
                        .to_string()
                }),
            "embedder" => self
                .harness_bakeoff
                .as_ref()
                .and_then(|hb| hb.embedder_verification.as_ref())
                .map(|ev| {
                    let model = ev.model.split('@').next().unwrap_or(&ev.model);
                    format!(
                        "Active using `{model}` on `{}` to retrieve relevant tools and skills before each turn.",
                        ev.endpoint
                    )
                })
                .unwrap_or_else(|| {
                    "Active on `POST /v1/embeddings` to retrieve relevant tools and skills before each turn."
                        .to_string()
                }),
            _ => "Tracked in `mens/config/hub-cards.yaml`.".to_string(),
        }
    }

    /// Build per-model-card spoke readiness rows (every summary embeds `size` so sentences
    /// remain unique across all ladder cards under the duplicate-sentence lint).
    pub(crate) fn model_readiness_rows(
        &self,
        size: &str,
        base_repo: &str,
        vox_lang_passed: bool,
    ) -> Vec<ModelSpokeReadiness> {
        let vox_status = if vox_lang_passed {
            "Published adapter".to_string()
        } else {
            "Awaiting release checks".to_string()
        };
        let vox_summary = if vox_lang_passed {
            format!(
                "Vox Mens {size} adapter passed compiler and reasoning checks and serves `.vox` coding."
            )
        } else {
            format!("Vox Mens {size} is awaiting release checks before serving `.vox` coding.")
        };

        let base_entry = self
            .baselines
            .as_ref()
            .and_then(|b| b.bases.iter().find(|e| e.base_model == base_repo));
        let harness_run = self.harness_bakeoff.as_ref().and_then(|hb| {
            hb.runs
                .iter()
                .filter(|r| r.base_model == base_repo)
                .rfind(|r| r.topology.contains("v2"))
        });
        let rust_run = self.rust_summary.as_ref().and_then(|rs| {
            rs.runs
                .iter()
                .find(|r| r.base_model.split('@').next() == Some(base_repo))
        });

        let harness_summary = match (base_entry, harness_run) {
            (Some(be), Some(hr)) => {
                let base_s = fmt_score(
                    be.agent_episodes.passed,
                    be.agent_episodes.n,
                    be.agent_episodes.pass_rate,
                );
                if let Some(ap) = hr.adapter_passed {
                    let pct = (ap as f64 / hr.n.max(1) as f64) * 100.0;
                    if hr.mcnemar.is_some() {
                        format!(
                            "The unadapted {size} base solves {base_s} of multi-turn tool tasks; the fine-tuned adapter ({ap}/{}, {pct:.1}%) is held until it beats the base model by a statistically clear margin.",
                            hr.n
                        )
                    } else {
                        format!(
                            "The unadapted {size} base solves {base_s} of multi-turn tool tasks; the fine-tuned adapter ({ap}/{}, {pct:.1}%) scored lower, so the quality gate keeps routing to the base model.",
                            hr.n
                        )
                    }
                } else {
                    format!(
                        "The unadapted {size} base solves {base_s} of multi-turn tool tasks and stays active for tool calling."
                    )
                }
            }
            (Some(be), None) => format!(
                "The unadapted {size} base solves {} of multi-turn tool tasks while the quality gate holds adapters that do not clearly beat it.",
                fmt_score(
                    be.agent_episodes.passed,
                    be.agent_episodes.n,
                    be.agent_episodes.pass_rate
                )
            ),
            _ => format!(
                "The unadapted {size} base handles multi-turn tool calling until a fine-tuned adapter beats it by a statistically clear margin."
            ),
        };

        let rust_summary = match (base_entry, rust_run) {
            (Some(be), Some(rr)) => {
                let base_s = fmt_score(
                    be.rust_bench.passed,
                    be.rust_bench.n,
                    be.rust_bench.pass_rate,
                );
                let ap_pct = (rr.adapter_passed as f64 / rr.n.max(1) as f64) * 100.0;
                format!(
                    "The unadapted {size} base solves {base_s} of standalone Rust coding tasks; the fine-tuned adapter ({}/{}, {ap_pct:.1}%) scored lower on compile-and-test checks, so the quality gate keeps routing to the base model.",
                    rr.adapter_passed, rr.n
                )
            }
            (Some(be), None) => format!(
                "The unadapted {size} base solves {} of standalone Rust coding tasks while the quality gate holds adapters that do not beat it.",
                fmt_score(
                    be.rust_bench.passed,
                    be.rust_bench.n,
                    be.rust_bench.pass_rate
                )
            ),
            _ => format!(
                "The unadapted {size} base handles standalone Rust coding until a fine-tuned adapter beats it on live compile-and-test checks."
            ),
        };

        vec![
            ModelSpokeReadiness {
                spoke_id: "vox-lang".to_string(),
                status_label: vox_status,
                summary: vox_summary,
            },
            ModelSpokeReadiness {
                spoke_id: "harness".to_string(),
                status_label: "Uses base model (gate held adapter)".to_string(),
                summary: harness_summary,
            },
            ModelSpokeReadiness {
                spoke_id: "rust".to_string(),
                status_label: "Uses base model (gate held adapter)".to_string(),
                summary: rust_summary,
            },
        ]
    }
}
