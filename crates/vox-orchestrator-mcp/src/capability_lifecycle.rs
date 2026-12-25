//! 3-tier context-width governance, GSD-primary precedence routing, `BrainstormHandoff`
//! contract, and dynamic leased lifecycle for skills, MCP servers, and `VoxMens` spokes
//! (Milestone `v12.6`, Phase 713 / Slice 1).
//!
//! Keeps the static Tier-0 manifest byte-stable across turns for KV prefix caching while
//! tracking Tier-1 hydrated leases that fold to 1-line turn-local checkpoints when TTL
//! expires, a phase finishes, token pressure crosses threshold, or an operator unloads them.

use serde::{Deserialize, Serialize};

use crate::chat_tools::skill_catalog::CatalogEntry;

/// Maximum description length per line in the Tier-0 compact manifest.
pub const TIER0_DESC_MAX_CHARS: usize = 80;

/// Estimated tokens for a folded 1-line summary checkpoint.
const FOLDED_CHECKPOINT_TOKENS_FALLBACK: usize = 16;

/// Deterministic precedence tier enforcing `GSD > superpowers` while preserving
/// `brainstorming` as a first-class pre-GSD upstream skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillPrecedenceTier {
    /// Primary execution spine (`gsd-*`).
    GsdPrimary = 0,
    /// Preserved pre-GSD Socratic design skill (`brainstorming`).
    BrainstormUpstream = 1,
    /// Non-overlapping domain/utility skill.
    Standard = 2,
    /// Overlapping `superpowers` planning/execution skill shadowed by GSD.
    ShadowedByGsd = 3,
}

/// Overlapping `superpowers` skills deterministically shadowed by GSD so agents
/// do not split-brain between competing planning/execution workflows.
const SHADOWED_BY_GSD: &[&str] = &[
    "writing-plans",
    "executing-plans",
    "subagent-driven-development",
    "dispatching-parallel-agents",
    "verification-before-completion",
    "requesting-code-review",
    "finishing-a-development-branch",
];

fn normalize_skill_id(skill_id: &str) -> String {
    let trimmed = skill_id.trim();
    let stripped = trimmed
        .strip_prefix("superpowers:")
        .or_else(|| trimmed.strip_prefix("gsd:"))
        .unwrap_or(trimmed);
    stripped.to_ascii_lowercase()
}

/// Classify a skill id/name into its deterministic precedence tier.
#[must_use]
pub fn classify_skill_precedence(skill_id: &str) -> SkillPrecedenceTier {
    let norm = normalize_skill_id(skill_id);
    if norm.starts_with("gsd-") {
        SkillPrecedenceTier::GsdPrimary
    } else if norm == "brainstorming" {
        SkillPrecedenceTier::BrainstormUpstream
    } else if SHADOWED_BY_GSD.contains(&norm.as_str()) {
        SkillPrecedenceTier::ShadowedByGsd
    } else {
        SkillPrecedenceTier::Standard
    }
}

/// Drop `ShadowedByGsd` entries and sort remaining skills deterministically by
/// precedence tier (`GsdPrimary` -> `BrainstormUpstream` -> `Standard`), then
/// reliability score descending (`Some` before `None`), then `name` ascending.
///
/// Returns `(active_sorted, shadowed_names)`.
#[must_use]
pub fn filter_and_prioritize_skills(
    entries: Vec<CatalogEntry>,
) -> (Vec<CatalogEntry>, Vec<String>) {
    let mut active = Vec::with_capacity(entries.len());
    let mut shadowed = Vec::new();
    for entry in entries {
        if classify_skill_precedence(&entry.name) == SkillPrecedenceTier::ShadowedByGsd {
            shadowed.push(entry.name);
        } else {
            active.push(entry);
        }
    }
    shadowed.sort();
    active.sort_by(|a, b| {
        let ta = classify_skill_precedence(&a.name);
        let tb = classify_skill_precedence(&b.name);
        ta.cmp(&tb)
            .then_with(|| match (a.reliability, b.reliability) {
                (Some(ra), Some(rb)) => rb.partial_cmp(&ra).unwrap_or(std::cmp::Ordering::Equal),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
            .then_with(|| a.name.cmp(&b.name))
    });
    (active, shadowed)
}

/// Structured handoff emitted when `brainstorming` finishes so downstream GSD
/// initialization/planning consumes decided context without re-interviewing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrainstormHandoff {
    pub topic: String,
    pub decision_summary: String,
    pub chosen_option: String,
    pub rejected_options: Vec<String>,
    pub constraints: Vec<String>,
    pub target_gsd_stage: String,
}

impl BrainstormHandoff {
    /// Render a deterministic markdown handoff block ready for `gsd-new-milestone`,
    /// `gsd-spec-phase`, or `gsd-plan-phase`.
    #[must_use]
    pub fn to_gsd_context_markdown(&self) -> String {
        let mut out = format!(
            "## Brainstorm Handoff -> `{}`\n\n- **Topic:** {}\n- **Decision Summary:** {}\n- **Chosen Option:** {}\n",
            self.target_gsd_stage.trim(),
            self.topic.trim(),
            self.decision_summary.trim(),
            self.chosen_option.trim(),
        );
        if !self.rejected_options.is_empty() {
            out.push_str("- **Rejected Options:**\n");
            for opt in &self.rejected_options {
                out.push_str(&format!("  - {}\n", opt.trim()));
            }
        }
        if !self.constraints.is_empty() {
            out.push_str("- **Constraints:**\n");
            for c in &self.constraints {
                out.push_str(&format!("  - {}\n", c.trim()));
            }
        }
        out
    }
}

fn compact_desc(raw: &str, max_chars: usize) -> String {
    let single_line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.chars().count() <= max_chars {
        return single_line;
    }
    let take_n = max_chars.saturating_sub(1);
    let mut s: String = single_line.chars().take(take_n).collect();
    s.push('…');
    s
}

/// Render the ultra-compact, KV-prefix-safe Tier-0 skill manifest.
///
/// Unlike the legacy 24-skill alphabetical cap, every non-shadowed skill is listed
/// with a compact <= 80-char single-line description and precedence badge (`[GSD]`,
/// `[PRE-GSD]`) so core GSD skills never silently fall off when reliability data is empty.
#[must_use]
pub fn render_tier0_compact_manifest(entries: &[CatalogEntry]) -> String {
    let (active, shadowed) = filter_and_prioritize_skills(entries.to_vec());
    if active.is_empty() {
        return String::new();
    }
    if !shadowed.is_empty() {
        tracing::debug!(
            shadowed_count = shadowed.len(),
            shadowed = %shadowed.join(", "),
            "shadowed overlapping superpowers skills under GSD-primary precedence"
        );
    }
    let mut out = String::from(
        "\n\n## Skills (Tier-0 Manifest · GSD Primary)\n\
         Call `vox_skill_use` with a skill name to hydrate full instructions on demand.\n",
    );
    for e in active {
        let badge = match classify_skill_precedence(&e.name) {
            SkillPrecedenceTier::GsdPrimary => " [GSD]",
            SkillPrecedenceTier::BrainstormUpstream => " [PRE-GSD]",
            SkillPrecedenceTier::Standard | SkillPrecedenceTier::ShadowedByGsd => "",
        };
        let desc = compact_desc(&e.description, TIER0_DESC_MAX_CHARS);
        out.push_str(&format!("- {}{}: {}\n", e.name, badge, desc));
    }
    out
}

/// Kind of capability held by a Tier-1 active lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityLeaseKind {
    Skill,
    McpServer,
    VoxMensSpoke,
}

/// Trigger policy controlling whether a capability auto-activates, stays pinned,
/// requires explicit slash/manual invocation, or is disabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerMode {
    AutoTrigger,
    PinnedOn,
    ManualSlashOnly,
    Disabled,
}

/// Active or folded Tier-1 capability lease.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityLease {
    pub id: String,
    pub kind: CapabilityLeaseKind,
    pub trigger_mode: TriggerMode,
    pub acquired_turn: u64,
    pub ttl_turns: u64,
    pub estimated_tokens: usize,
    pub phase_tag: Option<String>,
    pub summary_checkpoint: String,
    pub folded: bool,
}

/// Live token breakdown across active leases vs. folded 1-line checkpoints.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityTokenBreakdown {
    pub active_skill_tokens: usize,
    pub mcp_schema_tokens: usize,
    pub spoke_metadata_tokens: usize,
    pub folded_checkpoint_tokens: usize,
}

fn estimate_tokens(text: &str) -> usize {
    let chars = text.chars().count();
    if chars == 0 {
        FOLDED_CHECKPOINT_TOKENS_FALLBACK
    } else {
        chars.div_ceil(4)
    }
}

/// Tracks active Tier-1 skill, MCP server, and `VoxMens` spoke leases with
/// automatic folding on TTL expiry, phase completion, token pressure, or manual unload.
#[derive(Debug, Default, Clone)]
pub struct CapabilityLifecycleManager {
    leases: Vec<CapabilityLease>,
}

impl CapabilityLifecycleManager {
    #[must_use]
    pub fn new() -> Self {
        Self { leases: Vec::new() }
    }

    /// Acquire (or refresh/replace) a lease matching `(id, kind)`.
    pub fn acquire_lease(&mut self, lease: CapabilityLease) {
        if let Some(pos) = self
            .leases
            .iter()
            .position(|existing| existing.id == lease.id && existing.kind == lease.kind)
        {
            self.leases[pos] = lease;
        } else {
            self.leases.push(lease);
        }
    }

    /// Fold active non-pinned leases whose TTL expired or when token pressure meets threshold.
    /// Returns the IDs of leases folded during this pass.
    pub fn fold_expired_or_pressured(
        &mut self,
        current_turn: u64,
        token_pressure_ratio: f32,
        pressure_threshold: f32,
    ) -> Vec<String> {
        let pressured = token_pressure_ratio >= pressure_threshold;
        let mut folded_ids = Vec::new();
        for lease in &mut self.leases {
            if lease.folded || lease.trigger_mode == TriggerMode::PinnedOn {
                continue;
            }
            let expired = current_turn >= lease.acquired_turn.saturating_add(lease.ttl_turns);
            if expired || pressured {
                lease.folded = true;
                folded_ids.push(lease.id.clone());
            }
        }
        folded_ids
    }

    /// Fold all active leases attached to `phase_tag` (including non-pinned skills/MCPs).
    pub fn complete_phase(&mut self, phase_tag: &str) -> Vec<String> {
        let target = phase_tag.trim();
        let mut folded_ids = Vec::new();
        for lease in &mut self.leases {
            if !lease.folded && lease.phase_tag.as_deref() == Some(target) {
                lease.folded = true;
                folded_ids.push(lease.id.clone());
            }
        }
        folded_ids
    }

    /// Manually unload (remove) any lease matching `id`, including `PinnedOn` leases.
    pub fn unload(&mut self, id: &str) -> bool {
        let before = self.leases.len();
        self.leases.retain(|l| l.id != id);
        self.leases.len() < before
    }

    /// Read-only view of all tracked leases.
    #[must_use]
    pub fn leases(&self) -> &[CapabilityLease] {
        &self.leases
    }

    /// Render 1-line turn-local checkpoints for folded leases without mutating the static prefix.
    #[must_use]
    pub fn render_turn_local_checkpoints(&self) -> String {
        let mut lines: Vec<String> = self
            .leases
            .iter()
            .filter(|l| l.folded)
            .map(|l| {
                let kind_label = match l.kind {
                    CapabilityLeaseKind::Skill => "skill",
                    CapabilityLeaseKind::McpServer => "mcp",
                    CapabilityLeaseKind::VoxMensSpoke => "spoke",
                };
                format!(
                    "- [{kind_label}:{}] {}",
                    l.id,
                    compact_desc(&l.summary_checkpoint, TIER0_DESC_MAX_CHARS)
                )
            })
            .collect();
        if lines.is_empty() {
            return String::new();
        }
        lines.sort();
        format!(
            "\n\n### Folded Capability Checkpoints\n{}\n",
            lines.join("\n")
        )
    }

    /// Compute live token usage across active leases vs. folded checkpoints.
    #[must_use]
    pub fn token_breakdown(&self) -> CapabilityTokenBreakdown {
        let mut out = CapabilityTokenBreakdown::default();
        for lease in &self.leases {
            if lease.folded {
                out.folded_checkpoint_tokens += estimate_tokens(&lease.summary_checkpoint);
            } else {
                match lease.kind {
                    CapabilityLeaseKind::Skill => out.active_skill_tokens += lease.estimated_tokens,
                    CapabilityLeaseKind::McpServer => {
                        out.mcp_schema_tokens += lease.estimated_tokens;
                    }
                    CapabilityLeaseKind::VoxMensSpoke => {
                        out.spoke_metadata_tokens += lease.estimated_tokens;
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_tools::skill_catalog::render_skill_catalog;

    fn entry(name: &str, desc: &str) -> CatalogEntry {
        CatalogEntry {
            name: name.to_string(),
            description: desc.to_string(),
            reliability: None,
        }
    }

    #[test]
    fn gsd_precedence_shadows_overlapping_superpowers_and_preserves_brainstorming() {
        assert_eq!(
            classify_skill_precedence("gsd-plan-phase"),
            SkillPrecedenceTier::GsdPrimary
        );
        assert_eq!(
            classify_skill_precedence("superpowers:brainstorming"),
            SkillPrecedenceTier::BrainstormUpstream
        );
        assert_eq!(
            classify_skill_precedence("brainstorming"),
            SkillPrecedenceTier::BrainstormUpstream
        );
        assert_eq!(
            classify_skill_precedence("superpowers:writing-plans"),
            SkillPrecedenceTier::ShadowedByGsd
        );
        assert_eq!(
            classify_skill_precedence("executing-plans"),
            SkillPrecedenceTier::ShadowedByGsd
        );
        assert_eq!(
            classify_skill_precedence("vox-graph"),
            SkillPrecedenceTier::Standard
        );

        let (active, shadowed) = filter_and_prioritize_skills(vec![
            entry("vox-graph", "Query AST code graph"),
            entry("superpowers:writing-plans", "Competing plan writer"),
            entry("executing-plans", "Competing executor"),
            entry("brainstorming", "Pre-GSD design exploration"),
            entry("gsd-plan-phase", "Primary GSD planner"),
        ]);
        let names: Vec<&str> = active.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["gsd-plan-phase", "brainstorming", "vox-graph"]);
        assert_eq!(
            shadowed,
            vec!["executing-plans", "superpowers:writing-plans"]
        );
    }

    #[test]
    fn tier0_manifest_never_drops_gsd_skills_and_reduces_token_footprint() {
        let long_desc = "Use this skill whenever the user wants a detailed multi-step workflow covering design, verification, safety invariants, schema validation, and edge-case recovery across the entire monorepo workspace. ".repeat(3);
        let mut catalog = vec![
            entry("algorithmic-art", &long_desc),
            entry("brand-guidelines", &long_desc),
            entry("canvas-design", &long_desc),
            entry("claude-api", &long_desc),
            entry("frontend-design", &long_desc),
            entry("brainstorming", &long_desc),
            entry("superpowers:writing-plans", &long_desc),
        ];
        for i in 0..38 {
            catalog.push(entry(&format!("gsd-skill-{i:02}"), &long_desc));
        }
        catalog.push(entry("gsd-plan-phase", &long_desc));
        catalog.push(entry("gsd-verify-work", &long_desc));
        catalog.push(entry("vox-graph", &long_desc));

        let legacy = render_skill_catalog(&catalog, 24);
        let tier0_first = render_tier0_compact_manifest(&catalog);
        let tier0_second = render_tier0_compact_manifest(&catalog);

        assert_eq!(
            tier0_first, tier0_second,
            "Tier-0 must be byte-stable for KV cache"
        );
        assert!(tier0_first.contains("gsd-plan-phase [GSD]"));
        assert!(tier0_first.contains("gsd-verify-work [GSD]"));
        assert!(tier0_first.contains("brainstorming [PRE-GSD]"));
        assert!(tier0_first.contains("vox-graph:"));
        assert!(!tier0_first.contains("writing-plans"));
        assert!(
            !legacy.contains("gsd-verify-work"),
            "legacy 24-cap drops late alphabetical GSD skills"
        );
        assert!(
            tier0_first.len() < legacy.len(),
            "Tier-0 ({} B) must be smaller than legacy verbose 24-skill catalog ({} B) even with all {} skills",
            tier0_first.len(),
            legacy.len(),
            catalog.len()
        );
    }

    #[test]
    fn brainstorm_handoff_renders_gsd_context_markdown() {
        let handoff = BrainstormHandoff {
            topic: "Capabilities panel docking".into(),
            decision_summary: "Dock inside Chat Tab and fold into ChatExecutionRail".into(),
            chosen_option: "Dockable + collapsible rail section".into(),
            rejected_options: vec!["Modal-only settings page".into()],
            constraints: vec!["Zero spillover on narrow split widths".into()],
            target_gsd_stage: "gsd-plan-phase 716".into(),
        };
        let md = handoff.to_gsd_context_markdown();
        assert!(md.contains("Brainstorm Handoff -> `gsd-plan-phase 716`"));
        assert!(md.contains("Capabilities panel docking"));
        assert!(md.contains("Modal-only settings page"));
        assert!(md.contains("Zero spillover on narrow split widths"));
    }

    #[test]
    fn lease_lifecycle_folds_on_ttl_phase_completion_pressure_and_manual_unload() {
        let mut mgr = CapabilityLifecycleManager::new();
        mgr.acquire_lease(CapabilityLease {
            id: "gsd-plan-phase".into(),
            kind: CapabilityLeaseKind::Skill,
            trigger_mode: TriggerMode::AutoTrigger,
            acquired_turn: 1,
            ttl_turns: 2,
            estimated_tokens: 400,
            phase_tag: Some("713".into()),
            summary_checkpoint: "Plan 713 drafted with 4 tasks".into(),
            folded: false,
        });
        mgr.acquire_lease(CapabilityLease {
            id: "mcp__github".into(),
            kind: CapabilityLeaseKind::McpServer,
            trigger_mode: TriggerMode::AutoTrigger,
            acquired_turn: 2,
            ttl_turns: 10,
            estimated_tokens: 1200,
            phase_tag: Some("714".into()),
            summary_checkpoint: "GitHub MCP hydrated (PR #12 inspected)".into(),
            folded: false,
        });
        mgr.acquire_lease(CapabilityLease {
            id: "brainstorming".into(),
            kind: CapabilityLeaseKind::Skill,
            trigger_mode: TriggerMode::PinnedOn,
            acquired_turn: 1,
            ttl_turns: 1,
            estimated_tokens: 500,
            phase_tag: None,
            summary_checkpoint: "Pinned brainstorm session active".into(),
            folded: false,
        });

        let initial = mgr.token_breakdown();
        assert_eq!(initial.active_skill_tokens, 900);
        assert_eq!(initial.mcp_schema_tokens, 1200);
        assert_eq!(initial.folded_checkpoint_tokens, 0);

        // Turn 3 folds expired `gsd-plan-phase`, skips `PinnedOn` `brainstorming`, keeps `mcp__github`.
        let folded_ttl = mgr.fold_expired_or_pressured(3, 0.4, 0.8);
        assert_eq!(folded_ttl, vec!["gsd-plan-phase"]);

        // Token pressure folds `mcp__github`, still preserves `PinnedOn` `brainstorming`.
        let folded_pressure = mgr.fold_expired_or_pressured(3, 0.85, 0.8);
        assert_eq!(folded_pressure, vec!["mcp__github"]);

        let after_fold = mgr.token_breakdown();
        assert_eq!(after_fold.active_skill_tokens, 500);
        assert_eq!(after_fold.mcp_schema_tokens, 0);
        assert!(after_fold.folded_checkpoint_tokens > 0);

        let checkpoints = mgr.render_turn_local_checkpoints();
        assert!(checkpoints.contains("[skill:gsd-plan-phase]"));
        assert!(checkpoints.contains("[mcp:mcp__github]"));

        // Manual unload removes even `PinnedOn`.
        assert!(mgr.unload("brainstorming"));
        assert!(!mgr.unload("nonexistent"));
        assert_eq!(mgr.token_breakdown().active_skill_tokens, 0);
    }
}
