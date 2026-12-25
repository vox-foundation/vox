//! `VoxMens` spoke hot-swap coordinator, unified `(Skill + Spoke + MCP)` routing
//! manifests, distillation candidate classification, empirical skill usefulness telemetry,
//! shadow A/B evaluation, and tweak-surfacing engine (Milestone `v12.6`, Phase 714 / Slice 2).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Canonical active MENS spokes permitted by `contracts/mens/spoke-scope-policy.v1.yaml`.
pub const CANONICAL_ACTIVE_SPOKES: &[&str] = &["vox-lang", "harness", "vox-arch", "oratio"];

/// Experimental gated MENS spokes permitted only behind bake-off gates.
pub const EXPERIMENTAL_GATED_SPOKES: &[&str] = &["ui-interop", "predict"];

/// Forbidden spokes owned deterministically by compiler/codegen/VUV validators.
pub const FORBIDDEN_SPOKES: &[&str] = &[
    "css",
    "tailwind",
    "sql",
    "openapi",
    "dockerfile",
    "tauri-json",
    "mermaid",
    "visus-vlm",
];

/// Unified manifest binding `(Skill + Optional VoxMens LoRA Spoke + Required MCP Servers)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillRoutingManifest {
    pub skill_id: String,
    pub optional_spoke: Option<String>,
    pub required_mcp_servers: Vec<String>,
    pub fallback_to_base_model: bool,
}

/// Validate a [`SkillRoutingManifest`] against `contracts/mens/spoke-scope-policy.v1.yaml`.
pub fn validate_routing_manifest(manifest: &SkillRoutingManifest) -> Result<(), String> {
    if manifest.skill_id.trim().is_empty() {
        return Err("skill_id must not be empty".to_string());
    }
    if let Some(raw_spoke) = manifest.optional_spoke.as_deref() {
        let spoke = raw_spoke.trim().to_ascii_lowercase();
        if FORBIDDEN_SPOKES.contains(&spoke.as_str()) {
            return Err(format!(
                "spoke '{spoke}' is forbidden by spoke-scope-policy.v1.yaml (compiler/codegen owned)"
            ));
        }
        if !CANONICAL_ACTIVE_SPOKES.contains(&spoke.as_str())
            && !EXPERIMENTAL_GATED_SPOKES.contains(&spoke.as_str())
        {
            return Err(format!(
                "unknown spoke '{spoke}'; expected canonical active or experimental gated spoke"
            ));
        }
    }
    Ok(())
}

/// Residency entry for one `VoxMens` LoRA spoke inside unified memory / VRAM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpokeResidency {
    pub spoke_id: String,
    pub estimated_vram_mb: usize,
    pub last_used_turn: u64,
    pub loaded_at_turn: u64,
    pub pinned: bool,
    pub prewarmed: bool,
}

/// Outcome returned by [`SpokeCoordinator::request_spoke`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum SpokeSwapDecision {
    AlreadyResident {
        spoke_id: String,
    },
    Loaded {
        spoke_id: String,
        evicted: Vec<String>,
    },
    DeferredAntiThrash {
        requested_spoke: String,
        active_spoke: String,
        turns_remaining: u64,
    },
    RejectedForbidden {
        spoke_id: String,
        reason: String,
    },
    FallbackBaseModel {
        spoke_id: String,
        reason: String,
    },
}

/// VRAM/unified-memory-aware spoke hot-swap coordinator with LRU eviction,
/// predicted spoke pre-warming, and anti-thrash dwell hysteresis.
#[derive(Debug, Clone)]
pub struct SpokeCoordinator {
    vram_budget_mb: usize,
    min_dwell_turns: u64,
    active_spoke: Option<String>,
    resident: BTreeMap<String, SpokeResidency>,
}

impl SpokeCoordinator {
    #[must_use]
    pub fn new(vram_budget_mb: usize, min_dwell_turns: u64) -> Self {
        Self {
            vram_budget_mb,
            min_dwell_turns,
            active_spoke: None,
            resident: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn used_vram_mb(&self) -> usize {
        self.resident.values().map(|r| r.estimated_vram_mb).sum()
    }

    #[must_use]
    pub fn active_spoke(&self) -> Option<&str> {
        self.active_spoke.as_deref()
    }

    #[must_use]
    pub fn resident_spokes(&self) -> Vec<&SpokeResidency> {
        self.resident.values().collect()
    }

    /// Pre-warm a predicted spoke if valid and VRAM permits without evicting pinned spokes.
    pub fn prewarm(
        &mut self,
        spoke_id: &str,
        estimated_vram_mb: usize,
        current_turn: u64,
    ) -> Result<bool, String> {
        let probe = SkillRoutingManifest {
            skill_id: "prewarm".into(),
            optional_spoke: Some(spoke_id.to_string()),
            required_mcp_servers: Vec::new(),
            fallback_to_base_model: true,
        };
        validate_routing_manifest(&probe)?;
        if self.resident.contains_key(spoke_id) {
            return Ok(false);
        }
        if self.used_vram_mb().saturating_add(estimated_vram_mb) > self.vram_budget_mb {
            return Ok(false);
        }
        self.resident.insert(
            spoke_id.to_string(),
            SpokeResidency {
                spoke_id: spoke_id.to_string(),
                estimated_vram_mb,
                last_used_turn: current_turn,
                loaded_at_turn: current_turn,
                pinned: false,
                prewarmed: true,
            },
        );
        Ok(true)
    }

    /// Request a spoke for the active turn, honoring policy, anti-thrash hysteresis,
    /// and LRU eviction to stay within `vram_budget_mb`.
    pub fn request_spoke(
        &mut self,
        spoke_id: &str,
        estimated_vram_mb: usize,
        current_turn: u64,
    ) -> SpokeSwapDecision {
        let probe = SkillRoutingManifest {
            skill_id: "request".into(),
            optional_spoke: Some(spoke_id.to_string()),
            required_mcp_servers: Vec::new(),
            fallback_to_base_model: true,
        };
        if let Err(reason) = validate_routing_manifest(&probe) {
            return SpokeSwapDecision::RejectedForbidden {
                spoke_id: spoke_id.to_string(),
                reason,
            };
        }

        if let Some(entry) = self.resident.get_mut(spoke_id) {
            entry.last_used_turn = current_turn;
            entry.prewarmed = false;
            self.active_spoke = Some(spoke_id.to_string());
            return SpokeSwapDecision::AlreadyResident {
                spoke_id: spoke_id.to_string(),
            };
        }

        if let Some(active_id) = self.active_spoke.clone()
            && active_id != spoke_id
            && let Some(active_entry) = self.resident.get(&active_id)
        {
            let elapsed = current_turn.saturating_sub(active_entry.loaded_at_turn);
            if elapsed < self.min_dwell_turns {
                return SpokeSwapDecision::DeferredAntiThrash {
                    requested_spoke: spoke_id.to_string(),
                    active_spoke: active_id,
                    turns_remaining: self.min_dwell_turns - elapsed,
                };
            }
        }

        let mut evicted = Vec::new();
        while self.used_vram_mb().saturating_add(estimated_vram_mb) > self.vram_budget_mb {
            let victim = self
                .resident
                .values()
                .filter(|r| !r.pinned)
                .min_by_key(|r| (r.last_used_turn, r.spoke_id.clone()))
                .map(|r| r.spoke_id.clone());
            let Some(victim_id) = victim else {
                return SpokeSwapDecision::FallbackBaseModel {
                    spoke_id: spoke_id.to_string(),
                    reason: "insufficient VRAM budget after checking evictable spokes".into(),
                };
            };
            self.resident.remove(&victim_id);
            if self.active_spoke.as_deref() == Some(victim_id.as_str()) {
                self.active_spoke = None;
            }
            evicted.push(victim_id);
        }

        self.resident.insert(
            spoke_id.to_string(),
            SpokeResidency {
                spoke_id: spoke_id.to_string(),
                estimated_vram_mb,
                last_used_turn: current_turn,
                loaded_at_turn: current_turn,
                pinned: false,
                prewarmed: false,
            },
        );
        self.active_spoke = Some(spoke_id.to_string());
        SpokeSwapDecision::Loaded {
            spoke_id: spoke_id.to_string(),
            evicted,
        }
    }

    /// Manually evict a spoke from residency.
    pub fn evict_spoke(&mut self, spoke_id: &str) -> bool {
        let removed = self.resident.remove(spoke_id).is_some();
        if removed && self.active_spoke.as_deref() == Some(spoke_id) {
            self.active_spoke = None;
        }
        removed
    }
}

/// Recommendation for whether a prompt skill should be distilled into a `VoxMens` LoRA spoke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistillationVerdict {
    DistillCandidate,
    PromptOnly,
    DeterministicCode,
}

/// Aggregated trajectory statistics for deciding skill -> `VoxMens` distillation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillTrajectoryStats {
    pub skill_id: String,
    pub avg_prompt_tokens: usize,
    pub invocations: usize,
    pub first_try_pass_rate: f64,
    pub is_deterministic_transform: bool,
}

/// Classify whether a skill belongs in a QLoRA spoke, stays prompt-only, or should be deterministic code.
#[must_use]
pub fn classify_distillation_candidate(stats: &SkillTrajectoryStats) -> DistillationVerdict {
    if stats.is_deterministic_transform {
        return DistillationVerdict::DeterministicCode;
    }
    if stats.avg_prompt_tokens >= 1200
        && stats.invocations >= 25
        && stats.first_try_pass_rate >= 0.7
    {
        DistillationVerdict::DistillCandidate
    } else {
        DistillationVerdict::PromptOnly
    }
}

/// Single observed turn outcome attributed to an activated (or missed) skill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillOutcomeRecord {
    pub skill_id: String,
    pub triggered: bool,
    pub false_trigger: bool,
    pub missed_trigger: bool,
    pub token_overhead: usize,
    pub first_try_pass: bool,
    pub retries: u32,
    pub reverted: bool,
    pub wall_clock_ms: u64,
}

/// Aggregated empirical usefulness summary surfaced in CLI and the Chat-Tab Capabilities Panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillUsefulnessMetrics {
    pub skill_id: String,
    pub observations: usize,
    pub first_try_pass_rate: f64,
    pub false_trigger_rate: f64,
    pub missed_trigger_rate: f64,
    pub revert_rate: f64,
    pub avg_token_overhead: f64,
    pub avg_retries: f64,
    pub avg_wall_clock_ms: f64,
}

/// Aggregate raw [`SkillOutcomeRecord`] entries into per-skill empirical usefulness metrics.
#[must_use]
pub fn summarize_outcomes(records: &[SkillOutcomeRecord]) -> Vec<SkillUsefulnessMetrics> {
    let mut grouped: BTreeMap<&str, Vec<&SkillOutcomeRecord>> = BTreeMap::new();
    for rec in records {
        grouped.entry(rec.skill_id.as_str()).or_default().push(rec);
    }
    grouped
        .into_iter()
        .map(|(skill_id, items)| {
            let n = items.len().max(1) as f64;
            let pass_sum = items.iter().filter(|r| r.first_try_pass).count() as f64;
            let false_sum = items.iter().filter(|r| r.false_trigger).count() as f64;
            let missed_sum = items.iter().filter(|r| r.missed_trigger).count() as f64;
            let revert_sum = items.iter().filter(|r| r.reverted).count() as f64;
            let tok_sum = items.iter().map(|r| r.token_overhead as f64).sum::<f64>();
            let retry_sum = items.iter().map(|r| r.retries as f64).sum::<f64>();
            let time_sum = items.iter().map(|r| r.wall_clock_ms as f64).sum::<f64>();
            SkillUsefulnessMetrics {
                skill_id: skill_id.to_string(),
                observations: items.len(),
                first_try_pass_rate: pass_sum / n,
                false_trigger_rate: false_sum / n,
                missed_trigger_rate: missed_sum / n,
                revert_rate: revert_sum / n,
                avg_token_overhead: tok_sum / n,
                avg_retries: retry_sum / n,
                avg_wall_clock_ms: time_sum / n,
            }
        })
        .collect()
}

/// Shadow A/B comparison result comparing baseline (without skill) vs. candidate (with skill).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbEvalDelta {
    pub skill_id: String,
    pub pass_rate_lift: f64,
    pub token_overhead_delta: f64,
    pub wall_clock_delta_ms: f64,
    pub recommend_keep: bool,
}

/// Compare baseline vs. candidate skill metrics for `vox skill eval` A/B shadow harnesses.
#[must_use]
pub fn compare_ab_shadow(
    baseline: &SkillUsefulnessMetrics,
    candidate: &SkillUsefulnessMetrics,
) -> AbEvalDelta {
    let pass_rate_lift = candidate.first_try_pass_rate - baseline.first_try_pass_rate;
    let token_overhead_delta = candidate.avg_token_overhead - baseline.avg_token_overhead;
    let wall_clock_delta_ms = candidate.avg_wall_clock_ms - baseline.avg_wall_clock_ms;
    let recommend_keep =
        pass_rate_lift > 0.0 || (pass_rate_lift >= 0.0 && wall_clock_delta_ms < 0.0);
    AbEvalDelta {
        skill_id: candidate.skill_id.clone(),
        pass_rate_lift,
        token_overhead_delta,
        wall_clock_delta_ms,
        recommend_keep,
    }
}

/// Concrete tweak/customization proposal surfaced from friction telemetry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillTweakProposal {
    pub skill_id: String,
    pub scope: String,
    pub reason: String,
    pub suggested_action: String,
}

/// Generate concrete tweak proposals whenever telemetry reveals friction, verbosity, or loops.
#[must_use]
pub fn propose_tweaks(metrics: &[SkillUsefulnessMetrics]) -> Vec<SkillTweakProposal> {
    let mut proposals = Vec::new();
    for m in metrics {
        if m.observations == 0 {
            continue;
        }
        if m.false_trigger_rate >= 0.25 {
            proposals.push(SkillTweakProposal {
                skill_id: m.skill_id.clone(),
                scope: "upstream_brprompts".into(),
                reason: format!("false trigger rate {:.0}%", m.false_trigger_rate * 100.0),
                suggested_action: "Tighten `do_not_use_when` anti-triggers in frontmatter.".into(),
            });
        }
        if m.avg_token_overhead >= 2000.0 {
            proposals.push(SkillTweakProposal {
                skill_id: m.skill_id.clone(),
                scope: "vox_overlay".into(),
                reason: format!("high avg token overhead ({:.0} tok)", m.avg_token_overhead),
                suggested_action:
                    "Trim verbose prose or split auxiliary references behind Tier-1 lazy loading."
                        .into(),
            });
        }
        if m.revert_rate >= 0.20 || m.avg_retries >= 1.5 {
            proposals.push(SkillTweakProposal {
                skill_id: m.skill_id.clone(),
                scope: "vox_overlay".into(),
                reason: format!(
                    "elevated friction (revert {:.0}%, avg retries {:.2})",
                    m.revert_rate * 100.0,
                    m.avg_retries
                ),
                suggested_action:
                    "Review conflicting instructions against GSD rules and shadow A/B before keeping."
                        .into(),
            });
        }
    }
    proposals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routing_manifest_rejects_forbidden_spokes_and_accepts_canonical_active() {
        for forbidden in FORBIDDEN_SPOKES {
            let m = SkillRoutingManifest {
                skill_id: "test".into(),
                optional_spoke: Some((*forbidden).into()),
                required_mcp_servers: vec![],
                fallback_to_base_model: true,
            };
            assert!(
                validate_routing_manifest(&m).is_err(),
                "forbidden spoke {forbidden} must be rejected"
            );
        }
        for active in CANONICAL_ACTIVE_SPOKES {
            let m = SkillRoutingManifest {
                skill_id: "test".into(),
                optional_spoke: Some((*active).into()),
                required_mcp_servers: vec!["mcp__vox".into()],
                fallback_to_base_model: true,
            };
            assert!(validate_routing_manifest(&m).is_ok());
        }
    }

    #[test]
    fn spoke_coordinator_enforces_anti_thrash_hysteresis_and_lru_eviction() {
        let mut coord = SpokeCoordinator::new(6000, 3);
        let d1 = coord.request_spoke("vox-lang", 3000, 1);
        assert!(matches!(d1, SpokeSwapDecision::Loaded { .. }));

        // Turn 2 (< 3 dwell turns): deferred anti-thrash.
        let d2 = coord.request_spoke("vox-arch", 3000, 2);
        assert!(matches!(
            d2,
            SpokeSwapDecision::DeferredAntiThrash {
                turns_remaining: 2,
                ..
            }
        ));

        // Turn 4 (>= 3 dwell turns): fits alongside vox-lang (6000 MB total).
        let d3 = coord.request_spoke("vox-arch", 3000, 4);
        assert!(matches!(
            d3,
            SpokeSwapDecision::Loaded { evicted, .. } if evicted.is_empty()
        ));

        // Turn 8: loading harness (3000 MB) must LRU-evict vox-lang (last used turn 1).
        let d4 = coord.request_spoke("harness", 3000, 8);
        assert!(matches!(
            d4,
            SpokeSwapDecision::Loaded { evicted, .. } if evicted == vec!["vox-lang"]
        ));
        assert_eq!(coord.used_vram_mb(), 6000);
        assert!(coord.evict_spoke("harness"));
        assert_eq!(coord.used_vram_mb(), 3000);
    }

    #[test]
    fn distillation_classifier_separates_deterministic_prompt_and_qlora_candidates() {
        assert_eq!(
            classify_distillation_candidate(&SkillTrajectoryStats {
                skill_id: "css-gen".into(),
                avg_prompt_tokens: 3000,
                invocations: 100,
                first_try_pass_rate: 0.99,
                is_deterministic_transform: true,
            }),
            DistillationVerdict::DeterministicCode
        );
        assert_eq!(
            classify_distillation_candidate(&SkillTrajectoryStats {
                skill_id: "vox-idioms".into(),
                avg_prompt_tokens: 1800,
                invocations: 40,
                first_try_pass_rate: 0.85,
                is_deterministic_transform: false,
            }),
            DistillationVerdict::DistillCandidate
        );
        assert_eq!(
            classify_distillation_candidate(&SkillTrajectoryStats {
                skill_id: "rare-helper".into(),
                avg_prompt_tokens: 300,
                invocations: 5,
                first_try_pass_rate: 0.9,
                is_deterministic_transform: false,
            }),
            DistillationVerdict::PromptOnly
        );
    }

    #[test]
    fn telemetry_ab_eval_and_tweak_proposals_surface_real_friction() {
        let records = vec![
            SkillOutcomeRecord {
                skill_id: "noisy-skill".into(),
                triggered: true,
                false_trigger: true,
                missed_trigger: false,
                token_overhead: 2500,
                first_try_pass: false,
                retries: 2,
                reverted: true,
                wall_clock_ms: 4000,
            },
            SkillOutcomeRecord {
                skill_id: "noisy-skill".into(),
                triggered: true,
                false_trigger: false,
                missed_trigger: false,
                token_overhead: 2100,
                first_try_pass: true,
                retries: 1,
                reverted: false,
                wall_clock_ms: 3000,
            },
        ];
        let summaries = summarize_outcomes(&records);
        assert_eq!(summaries.len(), 1);
        let m = &summaries[0];
        assert!((m.first_try_pass_rate - 0.5).abs() < 1e-6);
        assert!((m.false_trigger_rate - 0.5).abs() < 1e-6);

        let baseline = SkillUsefulnessMetrics {
            skill_id: "baseline".into(),
            observations: 10,
            first_try_pass_rate: 0.7,
            false_trigger_rate: 0.0,
            missed_trigger_rate: 0.0,
            revert_rate: 0.1,
            avg_token_overhead: 0.0,
            avg_retries: 0.4,
            avg_wall_clock_ms: 2500.0,
        };
        let delta = compare_ab_shadow(&baseline, m);
        assert!(!delta.recommend_keep);
        assert!(delta.pass_rate_lift < 0.0);

        let tweaks = propose_tweaks(&summaries);
        assert_eq!(tweaks.len(), 3);
    }
}
