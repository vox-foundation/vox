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

/// Concise Phase 570 Prefix-KV inference cache summary line.
#[derive(Debug, Clone)]
pub(crate) struct PrefixKvSummary {
    pub phase: u64,
    pub p50_reduction_pct: f64,
    pub speedup_x: f64,
    pub cold_p50_ms: u64,
    pub warm_p50_ms: u64,
    pub exact_matches: u64,
    pub total_items: u64,
    pub prefix_tokens_reused: u64,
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
                    "Disqualified baseline (underperforms Qwen3.5-9B)".to_string()
                } else {
                    let mut parts = Vec::new();
                    if let Some(hr) = harness_run
                        && let Some(ap) = hr.adapter_passed
                    {
                        let pct = (ap as f64 / hr.n.max(1) as f64) * 100.0;
                        if let Some(mc) = &hr.mcnemar {
                            parts.push(format!(
                                "harness mono v2 {}/{} -> {ap}/{} ({pct:.1}%) held (p={:.2})",
                                hr.base_passed, hr.n, hr.n, mc.p_value
                            ));
                        } else {
                            parts.push(format!(
                                "harness {ap}/{} blocked ({:+.1} pp)",
                                hr.n,
                                hr.delta_pp.unwrap_or(0.0)
                            ));
                        }
                    }
                    if let Some(rr) = rust_run {
                        parts.push(format!(
                            "rust {}/{} blocked ({:+.1} pp)",
                            rr.adapter_passed, rr.n, rr.delta_pp
                        ));
                    }
                    if parts.is_empty() {
                        "Unadapted base active".to_string()
                    } else {
                        format!("Unadapted base active; {}", parts.join("; "))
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

    /// Build live score/gate summary string for one spoke in `vox-mens-index`.
    pub(crate) fn spoke_score_summary(&self, spoke_id: &str) -> String {
        match spoke_id {
            "vox-lang" => {
                "Primary published ladder spoke (`0.8B`–`27B`); release-gated on 52-task held-out + 3x128 collateral."
                    .to_string()
            }
            "harness" => {
                let leader_9b = self
                    .baselines
                    .as_ref()
                    .and_then(|b| b.bases.iter().find(|e| e.base_model == "Qwen/Qwen3.5-9B"))
                    .map(|e| {
                        format!(
                            "Qwen3.5-9B {}",
                            fmt_score(
                                e.agent_episodes.passed,
                                e.agent_episodes.n,
                                e.agent_episodes.pass_rate
                            )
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
                            "FrogNano-4B-2609 {}",
                            fmt_score(
                                e.agent_episodes.passed,
                                e.agent_episodes.n,
                                e.agent_episodes.pass_rate
                            )
                        )
                    });
                let mono_v2 = self
                    .harness_bakeoff
                    .as_ref()
                    .and_then(|hb| hb.runs.iter().find(|r| r.run_id == "v97-harness-mono-v2-4b"))
                    .and_then(|r| {
                        let ap = r.adapter_passed?;
                        let pct = (ap as f64 / r.n.max(1) as f64) * 100.0;
                        let p = r.mcnemar.as_ref().map(|m| m.p_value).unwrap_or(0.5);
                        Some(format!(
                            "Qwen3.5-4B mono v2 {}/{} -> {ap}/{} ({pct:.1}%) held at McNemar p={p:.2}",
                            r.base_passed, r.n, r.n
                        ))
                    });
                let mut parts = Vec::new();
                if let Some(s) = leader_9b {
                    parts.push(s);
                }
                if let Some(s) = leader_4b {
                    parts.push(s);
                }
                if let Some(s) = mono_v2 {
                    parts.push(s);
                }
                if parts.is_empty() {
                    "Unadapted base active pending McNemar p < 0.05 lift.".to_string()
                } else {
                    parts.join("; ")
                }
            }
            "rust" => {
                let leader_9b = self
                    .baselines
                    .as_ref()
                    .and_then(|b| b.bases.iter().find(|e| e.base_model == "Qwen/Qwen3.5-9B"))
                    .map(|e| {
                        format!(
                            "Qwen3.5-9B {}",
                            fmt_score(e.rust_bench.passed, e.rust_bench.n, e.rust_bench.pass_rate)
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
                            "FrogNano-4B-2609 {}",
                            fmt_score(e.rust_bench.passed, e.rust_bench.n, e.rust_bench.pass_rate)
                        )
                    });
                let blocked = self.rust_summary.as_ref().map(|rs| {
                    rs.runs
                        .iter()
                        .map(|r| {
                            format!(
                                "{} {}/{} blocked",
                                short_base_name(&r.base_model),
                                r.adapter_passed,
                                r.n
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                });
                let mut parts = Vec::new();
                if let Some(s) = leader_9b {
                    parts.push(s);
                }
                if let Some(s) = leader_4b {
                    parts.push(s);
                }
                if let Some(s) = blocked
                    && !s.is_empty()
                {
                    parts.push(s);
                }
                if parts.is_empty() {
                    "Unadapted base active pending exec-verified standalone Rust SFT.".to_string()
                } else {
                    parts.join("; ")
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
                    Some(format!(
                        "{}/{} ({:+.1} pp vs base) — retired in favor of mono harness",
                        r.adapter_passed?,
                        r.n,
                        r.delta_pp?
                    ))
                })
                .unwrap_or_else(|| "Retired after mono-vs-decomposed bake-off.".to_string()),
            "argument-generation" => self
                .harness_bakeoff
                .as_ref()
                .and_then(|hb| {
                    hb.runs
                        .iter()
                        .find(|r| r.topology == "decomposed_argument_generation")
                })
                .and_then(|r| {
                    Some(format!(
                        "{}/{} ({:+.1} pp vs base) — retired in favor of mono harness",
                        r.adapter_passed?,
                        r.n,
                        r.delta_pp?
                    ))
                })
                .unwrap_or_else(|| "Retired after mono-vs-decomposed bake-off.".to_string()),
            "embedder" => self
                .harness_bakeoff
                .as_ref()
                .and_then(|hb| hb.embedder_verification.as_ref())
                .map(|ev| {
                    let model = ev.model.split('@').next().unwrap_or(&ev.model);
                    format!("`{model}` wired on `{}`", ev.endpoint)
                })
                .unwrap_or_else(|| "Wired on `POST /v1/embeddings`.".to_string()),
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
            "Published".to_string()
        } else {
            "Gated".to_string()
        };
        let vox_summary = if vox_lang_passed {
            format!("Vox Mens {size} adapter passed release checks and serves `.vox` codegen.")
        } else {
            format!("Vox Mens {size} is awaiting release-gate verification for `.vox` codegen.")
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
                    if let Some(mc) = &hr.mcnemar {
                        format!(
                            "Unadapted {size} base active at {base_s}; mono v2 adapter ({ap}/{} = {pct:.1}%) held by blocking McNemar gate (p={:.2} >= {:.2}).",
                            hr.n, mc.p_value, mc.alpha
                        )
                    } else {
                        format!(
                            "Unadapted {size} base active at {base_s}; synthetic mono adapter ({ap}/{} = {pct:.1}%, {:+.1} pp) blocked by regression gate.",
                            hr.n,
                            hr.delta_pp.unwrap_or(0.0)
                        )
                    }
                } else {
                    format!("Unadapted {size} base active at {base_s} on `agent_episodes`.")
                }
            }
            (Some(be), None) => format!(
                "Unadapted {size} base active at {} on `agent_episodes` while blocking McNemar gates hold adapters.",
                fmt_score(
                    be.agent_episodes.passed,
                    be.agent_episodes.n,
                    be.agent_episodes.pass_rate
                )
            ),
            _ => format!(
                "Unadapted {size} base served for agentic `harness` until an adapter clears blocking McNemar significance."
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
                let p_note = rr
                    .mcnemar
                    .as_ref()
                    .map(|m| format!("p={:.3}", m.p_value))
                    .unwrap_or_else(|| "blocked".to_string());
                format!(
                    "Unadapted {size} base active at {base_s}; adapter ({}/{} = {ap_pct:.1}%, {:+.1} pp, {p_note}) held by blocking compile/test gate.",
                    rr.adapter_passed, rr.n, rr.delta_pp
                )
            }
            (Some(be), None) => format!(
                "Unadapted {size} base active at {} on `rust_bench` while blocking compile/test gates hold adapters.",
                fmt_score(
                    be.rust_bench.passed,
                    be.rust_bench.n,
                    be.rust_bench.pass_rate
                )
            ),
            _ => format!(
                "Unadapted {size} base served for `rust` until standalone execution-verified Rust fine-tuning clears blocking gates."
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
                status_label: "Gated (Unadapted Base Active)".to_string(),
                summary: harness_summary,
            },
            ModelSpokeReadiness {
                spoke_id: "rust".to_string(),
                status_label: "Gated (Unadapted Base Active)".to_string(),
                summary: rust_summary,
            },
        ]
    }
}
