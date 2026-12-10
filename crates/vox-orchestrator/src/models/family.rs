//! Model families: the version-free identity of a model line (e.g. every
//! `anthropic/claude-opus-*` or codename lineage `google/gemini-4-carbon` → `google/gemini-pro`),
//! so routing can prefer the newest empirically healthy member across providers.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::models::{ModelRegistry, ModelSpec, ProviderType};

/// Qualifier tokens that mark a release stage, not a different family.
const QUALIFIERS: &[&str] = &["preview", "beta", "exp", "experimental", "latest"];

/// Score boost awarded to the latest generation leader of a canonical family when empirical
/// performance metrics (`EndpointHealth::ProvenHealthy`) confirm it is healthy.
pub const LATEST_MEASURED_ENDPOINT_BONUS: f64 = 0.06;

/// Score penalty applied to an endpoint whose empirical reliability or benchmark verdict is
/// regressed (`EndpointHealth::Regressed`), ensuring proven healthy endpoints always beat it.
pub const REGRESSED_ENDPOINT_PENALTY: f64 = -0.25;

fn is_size_token(tok: &str) -> bool {
    let body = tok.strip_suffix('b').unwrap_or("").trim_start_matches('a');
    !body.is_empty()
        && body.chars().all(|c| c.is_ascii_digit() || c == '.')
        && body.chars().any(|c| c.is_ascii_digit())
}

fn family_continuity_rules() -> &'static [vox_config::FamilyContinuityRule] {
    static RULES: OnceLock<Vec<vox_config::FamilyContinuityRule>> = OnceLock::new();
    RULES.get_or_init(|| vox_config::load_model_routing_config().family_continuities)
}

fn normalize_vendor_org<'a>(raw_org: &'a str, name: &str) -> &'a str {
    match raw_org {
        "google-direct" => "google",
        "models" if name.starts_with("gemini") => "google",
        "anthropic-direct" => "anthropic",
        "openai-direct" => "openai",
        "" if name.starts_with("gemini-") => "google",
        "" if name.starts_with("claude-") => "anthropic",
        "" if name.starts_with("gpt-")
            || name.starts_with("o1-")
            || name.starts_with("o3-")
            || name.starts_with("o4-") =>
        {
            "openai"
        }
        other => other,
    }
}

fn split_slug_words(slug: &str) -> (String, Vec<String>, bool) {
    let lower = slug.trim().to_ascii_lowercase();
    let clean = lower.strip_prefix('~').unwrap_or(lower.as_str());
    let (base, variant) = clean.split_once(':').unwrap_or((clean, ""));
    let (raw_org, name) = base.split_once('/').unwrap_or(("", base));
    let org = normalize_vendor_org(raw_org, name).to_string();
    let words: Vec<String> = name
        .split('-')
        .filter_map(|tok| {
            if tok.is_empty() || QUALIFIERS.contains(&tok) {
                return None;
            }
            if !tok.chars().any(|c| c.is_ascii_digit()) || is_size_token(tok) {
                return Some(tok.to_string());
            }
            let is_version = tok.chars().all(|c| c.is_ascii_digit() || c == '.');
            let is_v_marker = tok.strip_prefix('v').is_some_and(|r| {
                !r.is_empty() && r.chars().all(|c| c.is_ascii_digit() || c == '.')
            });
            if is_version || is_v_marker {
                return None;
            }
            let letters: String = tok.chars().filter(|c| c.is_ascii_alphabetic()).collect();
            (!letters.is_empty()).then_some(letters)
        })
        .collect();
    (org, words, variant == "free")
}

fn match_continuity_rule<'a>(
    org: &str,
    words: &[String],
) -> Option<&'a vox_config::FamilyContinuityRule> {
    if org.is_empty() || words.is_empty() {
        return None;
    }
    family_continuity_rules().iter().find(|rule| {
        if !rule.vendor.eq_ignore_ascii_case(org) || rule.match_tokens.is_empty() {
            return false;
        }
        let all_required_present = rule
            .match_tokens
            .iter()
            .all(|req| words.iter().any(|w| w.eq_ignore_ascii_case(req)));
        if !all_required_present {
            return false;
        }
        // Reject matches if the slug carries distinct tier/modality/parameter-size tokens
        // (e.g. `lite`, `mini`, `nano`, `image`, `audio`, `8b`, `27b`) outside `match_tokens`.
        words.iter().all(|w| {
            rule.match_tokens
                .iter()
                .any(|req| w.eq_ignore_ascii_case(req))
                || matches!(w.as_str(), "pro" | "flash" | "sonnet" | "opus" | "thinking")
        })
    })
}

/// Version-free family id: `org/name-words[:free]`, lowercased, with declarative codename
/// continuity rules from `contracts/orchestration/model-routing.v1.yaml` applied so vendor
/// codename releases (`google/gemini-4-carbon` → `google/gemini-pro`, `google/gemini-4-neon` →
/// `google/gemini-flash`, `openai/gpt-6-astra` & `openai/gpt-5.5-pro` → `openai/gpt-astra`, etc.)
/// join their canonical `~vendor/family-latest` lineages across OpenRouter and direct providers.
#[must_use]
pub fn family_key(slug: &str) -> String {
    let (org, words, is_free) = split_slug_words(slug);
    let joined_name = if let Some(rule) = match_continuity_rule(&org, &words) {
        rule.target_family_name.to_ascii_lowercase()
    } else {
        words.join("-")
    };
    let mut key = if org.is_empty() {
        joined_name
    } else {
        format!("{org}/{joined_name}")
    };
    if is_free {
        key.push_str(":free");
    }
    key
}

/// Canonical family key for a [`ModelSpec`], honoring explicit `capabilities.alias_of` lineage
/// first (for zero-code-change future codename releases), then `canonical_slug` / provider prefix
/// normalization for bare direct-provider slugs.
#[must_use]
pub fn family_key_for_spec(m: &ModelSpec) -> String {
    if let Some(alias_of) = m
        .capabilities
        .alias_of
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let mut key = family_key(alias_of);
        if (m.is_free && m.id.to_ascii_lowercase().ends_with(":free")) && !key.ends_with(":free") {
            key.push_str(":free");
        }
        return key;
    }
    if !m.id.contains('/') && !m.canonical_slug.is_empty() && m.canonical_slug.contains('/') {
        return family_key(&m.canonical_slug);
    }
    let key = family_key(&m.id);
    if !key.contains('/') {
        let inferred_vendor = match m.provider_type {
            ProviderType::GoogleDirect => Some("google"),
            ProviderType::Anthropic => Some("anthropic"),
            ProviderType::DeepSeek => Some("deepseek"),
            ProviderType::Mistral => Some("mistralai"),
            _ => None,
        };
        if let Some(v) = inferred_vendor {
            return format!("{v}/{key}");
        }
    }
    key
}

fn is_param_count_token(tok: &str) -> bool {
    let Some(body) = tok.strip_suffix('b') else {
        return false;
    };
    let body = body.trim_start_matches('a');
    !body.is_empty()
        && body.bytes().any(|b| b.is_ascii_digit())
        && body
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'x'))
}

fn is_valid_mm_dd(mm: &str, dd: &str) -> bool {
    mm.len() == 2
        && dd.len() == 2
        && mm.parse::<u32>().is_ok_and(|m| (1..=12).contains(&m))
        && dd.parse::<u32>().is_ok_and(|d| (1..=31).contains(&d))
}

fn is_calendar_snapshot_token(tok: &str) -> bool {
    if tok.len() == 8 && tok.starts_with("20") && tok.bytes().all(|b| b.is_ascii_digit()) {
        return is_valid_mm_dd(&tok[4..6], &tok[6..8]);
    }
    if tok.len() == 4 && tok.bytes().all(|b| b.is_ascii_digit()) {
        return is_valid_mm_dd(&tok[0..2], &tok[2..4]);
    }
    false
}

/// Semantic version components in the model name (`claude-opus-4.8` → `[4, 8]`), excluding
/// parameter-size tokens (`27b`, `8b`, `0.8b`, `35b-a3b`, `8x7b`) and calendar snapshot suffixes
/// (`-20250514`, `-0731`, `-2024-08-06`, `-05-20`), and augmented by
/// `family_continuities.codename_generation` when a codename release carries only a major digit
/// or codename (`google/gemini-4-carbon` → `[4, 2]` > `google/gemini-4-argon` `[4, 0]` >
/// `google/gemini-3.1-pro` `[3, 1]`).
#[must_use]
pub fn version_tuple(slug: &str) -> Vec<u32> {
    let lower = slug.trim().to_ascii_lowercase();
    let clean = lower.strip_prefix('~').unwrap_or(lower.as_str());
    let (base, _) = clean.split_once(':').unwrap_or((clean, ""));
    let (_, name) = base.split_once('/').unwrap_or(("", base));

    let segs: Vec<&str> = name.split('-').filter(|s| !s.is_empty()).collect();
    let mut raw_nums: Vec<u32> = Vec::new();
    let mut i = 0;
    while i < segs.len() {
        let tok = segs[i];
        // Skip 3-token `YYYY-MM-DD` date snapshots (e.g. `2024-08-06`).
        if i + 2 < segs.len()
            && tok.len() == 4
            && tok.starts_with("20")
            && tok.bytes().all(|b| b.is_ascii_digit())
            && is_valid_mm_dd(segs[i + 1], segs[i + 2])
        {
            i += 3;
            continue;
        }
        // Skip 2-token `MM-DD` date snapshots (e.g. `preview-05-20`, `exp-02-05`).
        if i + 1 < segs.len()
            && is_valid_mm_dd(tok, segs[i + 1])
            && (!raw_nums.is_empty() || (i > 0 && QUALIFIERS.contains(&segs[i - 1])))
        {
            i += 2;
            continue;
        }
        if !is_param_count_token(tok) && !is_calendar_snapshot_token(tok) {
            for part in tok.split(|c: char| !c.is_ascii_digit()) {
                if !part.is_empty()
                    && let Ok(n) = part.parse::<u32>()
                {
                    raw_nums.push(n);
                }
            }
        }
        i += 1;
    }

    let (org, words, _) = split_slug_words(slug);
    if let Some(rule) = match_continuity_rule(&org, &words)
        && !rule.codename_generation.is_empty()
    {
        if raw_nums.is_empty()
            || (raw_nums[0] == rule.codename_generation[0] && raw_nums < rule.codename_generation)
        {
            return rule.codename_generation.clone();
        }
    }
    raw_nums
}

/// Version tuple for a [`ModelSpec`], falling back to `canonical_slug` when `id` carries no digits.
#[must_use]
pub fn version_tuple_for_spec(m: &ModelSpec) -> Vec<u32> {
    let v = version_tuple(&m.id);
    if !v.is_empty() || m.canonical_slug.is_empty() {
        v
    } else {
        version_tuple(&m.canonical_slug)
    }
}

/// Empirical health and measurement status of a model endpoint in [`ModelRegistry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointHealth {
    /// Endpoint is `Operational` and has empirical performance metrics (`ModelScore`,
    /// `BenchEvidence::Confirmed`, or `QualitySource::Measured`) meeting reliability thresholds (`>= 0.70`).
    ProvenHealthy,
    /// Endpoint is `Operational` with no disqualifying regression and no empirical telemetry yet.
    Unmeasured,
    /// Endpoint is retired, non-operational (`Outage` or `Degraded`), failed `vox models bench`
    /// (`Shadowed`), or exhibits degraded empirical reliability (`n_calls >= 3 && success_rate < 0.50`).
    Regressed,
}

/// Evaluate the empirical health of `m` from registry status, `BenchEvidence`, `QualityPrior`,
/// and `ModelScore` telemetry.
#[must_use]
pub fn endpoint_health_for_spec(m: &ModelSpec, registry: &ModelRegistry) -> EndpointHealth {
    if vox_config::is_retired_model_id(&m.id)
        || !registry.operational_status(&m.id).is_operational()
        || registry
            .bench_evidence(&m.id)
            .and_then(crate::models::bench_evidence::BenchEvidence::verdict)
            == Some(crate::models::autonomic::ModelConfidence::Shadowed)
        || registry
            .get_score(&m.id)
            .is_some_and(|s| s.n_calls >= 3 && s.success_rate < 0.50)
    {
        return EndpointHealth::Regressed;
    }

    // Virtual `~vendor/family-latest` aliases without their own recorded calls remain `Unmeasured`
    // so concrete measured endpoints (`google/gemini-4-carbon`, `google-direct/gemini-4-carbon`)
    // win whenever performance metrics exist on the concrete endpoint.
    if m.id.starts_with('~') && registry.get_score(&m.id).is_none_or(|s| s.n_calls <= 0) {
        return EndpointHealth::Unmeasured;
    }

    let bench_confirmed = registry
        .bench_evidence(&m.id)
        .and_then(crate::models::bench_evidence::BenchEvidence::verdict)
        == Some(crate::models::autonomic::ModelConfidence::Confirmed);
    let prior_measured = matches!(
        m.capabilities.quality_prior.as_ref().map(|p| &p.source),
        Some(crate::models::spec::QualitySource::Measured { cases, score, .. })
            if *cases >= 3 && *score >= 0.70
    );
    let score_healthy = registry.get_score(&m.id).is_some_and(|s| {
        s.success_rate >= 0.70
            && (s.n_calls >= 3
                || (s.n_calls > 0
                    && (s.p50_latency_ms.is_some()
                        || s.p95_ttft_ms.is_some()
                        || s.goodput_tokens_per_sec.is_some()
                        || s.response_quality_ema.is_some()
                        || s.benchmark_prior.is_some())))
    });

    if bench_confirmed || prior_measured || score_healthy {
        EndpointHealth::ProvenHealthy
    } else {
        EndpointHealth::Unmeasured
    }
}

fn is_local_provider_type(pt: &ProviderType) -> bool {
    matches!(
        pt,
        ProviderType::Ollama
            | ProviderType::PopuliMesh
            | ProviderType::VoxLocal
            | ProviderType::OmlxLocal
    )
}

#[derive(Debug, Clone)]
struct LeaderEntry {
    id: String,
    provider_type: ProviderType,
    released_at: Option<u64>,
    version: Vec<u32>,
}

/// Health-aware per-family leader index used by [`ModelRegistry::rank_pass`] and
/// [`ModelRegistry::is_superseded_in_registry`].
///
/// Guarantees:
/// 1. `EndpointHealth::Regressed` (and retired) specs never lead a family or supersede anything.
/// 2. Undated live-discovered endpoints (`released_at: None`, e.g. `GoogleDirect` / `Anthropic`)
///    with a higher `version_tuple` enter the proven leader set when `EndpointHealth::ProvenHealthy`.
/// 3. An `EndpointHealth::ProvenHealthy` endpoint is NEVER superseded by an `Unmeasured` newer
///    release — only by a newer release that is also `ProvenHealthy`.
/// 4. Multi-provider routes of the exact same latest generation (`version_tuple`) do not
///    supersede one another, allowing head-to-head ranking on measured latency/reliability/cost.
#[derive(Debug, Clone, Default)]
pub struct FamilyLeaderSet {
    newest_dated_healthy_or_unmeasured: HashMap<String, LeaderEntry>,
    newest_proven: HashMap<String, LeaderEntry>,
}

impl FamilyLeaderSet {
    #[must_use]
    pub fn from_specs<'a>(
        specs: impl IntoIterator<Item = &'a ModelSpec>,
        registry: &ModelRegistry,
    ) -> Self {
        let mut set = Self::default();
        for m in specs {
            if m.id.starts_with('~') {
                continue;
            }
            let health = endpoint_health_for_spec(m, registry);
            if health == EndpointHealth::Regressed {
                continue;
            }
            let key = family_key_for_spec(m);
            let ver = version_tuple_for_spec(m);

            if let Some(at) = m.capabilities.released_at {
                let replace = match set.newest_dated_healthy_or_unmeasured.get(&key) {
                    Some(cur) => (at, &ver) > (cur.released_at.unwrap_or(0), &cur.version),
                    None => true,
                };
                if replace {
                    set.newest_dated_healthy_or_unmeasured.insert(
                        key.clone(),
                        LeaderEntry {
                            id: m.id.clone(),
                            provider_type: m.provider_type.clone(),
                            released_at: Some(at),
                            version: ver.clone(),
                        },
                    );
                }
            }

            if health == EndpointHealth::ProvenHealthy
                && (m.capabilities.released_at.is_some() || !ver.is_empty())
            {
                let replace = match set.newest_proven.get(&key) {
                    Some(cur) => {
                        if !ver.is_empty() && !cur.version.is_empty() && ver != cur.version {
                            ver > cur.version
                        } else {
                            (m.capabilities.released_at.unwrap_or(0), &ver)
                                > (cur.released_at.unwrap_or(0), &cur.version)
                        }
                    }
                    None => true,
                };
                if replace {
                    set.newest_proven.insert(
                        key,
                        LeaderEntry {
                            id: m.id.clone(),
                            provider_type: m.provider_type.clone(),
                            released_at: m.capabilities.released_at,
                            version: ver,
                        },
                    );
                }
            }
        }
        set
    }

    /// Returns `Some(superseding_model_id)` when `m` is superseded by a strictly newer healthy
    /// member of its canonical family.
    #[must_use]
    pub fn superseded_by(&self, m: &ModelSpec, health: EndpointHealth) -> Option<String> {
        if m.capabilities.is_alias_target {
            return None;
        }
        let key = family_key_for_spec(m);

        // Virtual unmeasured `~vendor/family-latest` yields to a concrete `ProvenHealthy` leader.
        if m.id.starts_with('~') {
            if health != EndpointHealth::ProvenHealthy
                && let Some(proven) = self.newest_proven.get(&key)
            {
                return Some(proven.id.clone());
            }
            return None;
        }

        let ver = version_tuple_for_spec(m);

        if health == EndpointHealth::ProvenHealthy {
            let leader = self.newest_proven.get(&key)?;
            if leader.id == m.id {
                return None;
            }
            // Same non-empty version across two providers (e.g. GoogleDirect vs OpenRouter on
            // `gemini-4-carbon`) is a transport route choice, not version supersession.
            if !ver.is_empty() && ver == leader.version && m.provider_type != leader.provider_type {
                return None;
            }
            if !ver.is_empty() && !leader.version.is_empty() && leader.version > ver {
                return Some(leader.id.clone());
            }
            if let (Some(at), Some(l_at)) = (m.capabilities.released_at, leader.released_at)
                && (l_at, &leader.version) > (at, &ver)
            {
                return Some(leader.id.clone());
            }
            return None;
        }

        // Unmeasured / Regressed candidate: superseded by either a newer `ProvenHealthy` leader
        // (dated or undated with higher version) or a newer dated member in `newest_dated`.
        if let Some(proven) = self.newest_proven.get(&key)
            && proven.id != m.id
        {
            if !ver.is_empty() && !proven.version.is_empty() {
                if proven.version > ver
                    || (proven.version == ver && health == EndpointHealth::Regressed)
                {
                    return Some(proven.id.clone());
                }
            } else if ver.is_empty()
                && !proven.version.is_empty()
                && !is_local_provider_type(&m.provider_type)
            {
                return Some(proven.id.clone());
            }
        }

        let leader = self.newest_dated_healthy_or_unmeasured.get(&key)?;
        if leader.id == m.id {
            return None;
        }
        if !ver.is_empty() && ver == leader.version && m.provider_type != leader.provider_type {
            return None;
        }
        match m.capabilities.released_at {
            Some(at) => ((leader.released_at.unwrap_or(0), &leader.version) > (at, &ver))
                .then(|| leader.id.clone()),
            None => (!is_local_provider_type(&m.provider_type) && leader.version > ver)
                .then(|| leader.id.clone()),
        }
    }

    /// True when `m` is a concrete endpoint at the latest healthy generation of its family.
    #[must_use]
    pub fn is_latest_healthy_family_leader(&self, m: &ModelSpec) -> bool {
        if m.id.starts_with('~') {
            return false;
        }
        let key = family_key_for_spec(m);
        let ver = version_tuple_for_spec(m);
        if let Some(proven) = self.newest_proven.get(&key) {
            if !ver.is_empty() && !proven.version.is_empty() {
                return ver >= proven.version;
            }
            return proven.id == m.id || m.capabilities.released_at >= proven.released_at;
        }
        if let Some(dated) = self.newest_dated_healthy_or_unmeasured.get(&key) {
            if !ver.is_empty() && !dated.version.is_empty() {
                return ver >= dated.version;
            }
            return dated.id == m.id;
        }
        true
    }
}

/// Score delta promoting the latest family endpoint when empirical performance metrics exist
/// (`+LATEST_MEASURED_ENDPOINT_BONUS`) and demoting empirically regressed endpoints
/// (`REGRESSED_ENDPOINT_PENALTY`). Returns `0.0` for unmeasured endpoints so cold-start
/// scoring weights remain untouched.
#[must_use]
pub fn latest_endpoint_metrics_bonus(
    m: &ModelSpec,
    health: EndpointHealth,
    leaders: &FamilyLeaderSet,
) -> f64 {
    match health {
        EndpointHealth::ProvenHealthy if leaders.is_latest_healthy_family_leader(m) => {
            LATEST_MEASURED_ENDPOINT_BONUS
        }
        EndpointHealth::Regressed => REGRESSED_ENDPOINT_PENALTY,
        _ => 0.0,
    }
}

/// Newest `(released_at, version)` per family, over dated specs only.
#[must_use]
pub fn newest_per_family<'a>(
    specs: impl IntoIterator<Item = &'a ModelSpec>,
) -> HashMap<String, (u64, Vec<u32>)> {
    let mut newest: HashMap<String, (u64, Vec<u32>)> = HashMap::new();
    for m in specs {
        let Some(at) = m.capabilities.released_at else {
            continue;
        };
        let key = family_key_for_spec(m);
        let cand = (at, version_tuple_for_spec(m));
        match newest.get(&key) {
            Some(cur) if *cur >= cand => {}
            _ => {
                newest.insert(key, cand);
            }
        }
    }
    newest
}

/// True when a newer dated member of the same family is in `newest`. An undated hosted
/// spec (a bootstrap entry the live catalog no longer lists) yields to a dated member with
/// a higher version; undated local specs (Ollama, MENS) are never superseded.
#[must_use]
pub fn is_superseded(m: &ModelSpec, newest: &HashMap<String, (u64, Vec<u32>)>) -> bool {
    if m.capabilities.is_alias_target {
        return false;
    }
    let Some(best) = newest.get(&family_key_for_spec(m)) else {
        return false;
    };
    let ver = version_tuple_for_spec(m);
    match m.capabilities.released_at {
        Some(at) => *best > (at, ver),
        None => !is_local_provider_type(&m.provider_type) && best.1 > ver,
    }
}

/// Family key for joining a model to its family's benchmark: a direct-provider id has no `org/`
/// prefix (`widget-5-5-…`), so its dated `canonical_slug` (or `alias_of` lineage) is used; a
/// `:free` variant is the same weights as its paid sibling, so it shares the paid family's benchmark.
#[must_use]
pub fn join_key(m: &ModelSpec) -> String {
    family_key_for_spec(m).trim_end_matches(":free").to_string()
}

/// The newest benchmarked member of each family (by [`join_key`]): `(index, id)`.
#[must_use]
pub fn family_benchmarks<'a>(
    specs: impl IntoIterator<Item = &'a ModelSpec>,
) -> HashMap<String, (f32, String)> {
    let mut best: HashMap<String, ((u64, Vec<u32>), f32, String)> = HashMap::new();
    for m in specs {
        let Some(index) = m.capabilities.intelligence_index.filter(|i| i.is_finite()) else {
            continue;
        };
        let key = join_key(m);
        let rank = (
            m.capabilities.released_at.unwrap_or(0),
            version_tuple_for_spec(m),
        );
        match best.get(&key) {
            Some((cur, _, _)) if *cur >= rank => {}
            _ => {
                best.insert(key, (rank, index, m.id.clone()));
            }
        }
    }
    best.into_iter()
        .map(|(k, (_, index, id))| (k, (index, id)))
        .collect()
}

impl crate::models::ModelRegistry {
    /// True when the registry holds a newer healthy member of `m`'s canonical family.
    #[must_use]
    pub fn is_superseded_in_registry(&self, m: &ModelSpec) -> bool {
        let leaders = FamilyLeaderSet::from_specs(self.models_iter(), self);
        let health = endpoint_health_for_spec(m, self);
        leaders.superseded_by(m, health).is_some()
    }

    /// A live `~vendor/family-latest` OpenRouter alias: OpenRouter resolves it server-side
    /// to the family's current model, so locally it takes the newest healthy registered
    /// member's spec, keeps the alias as its id (dispatch sends the live alias), and routes
    /// over OpenRouter. `None` when no member of the family is registered.
    pub(crate) fn resolve_live_alias(&self, alias: &str) -> Option<ModelSpec> {
        let family = family_key(alias.strip_prefix('~')?);
        let newest = self
            .models_iter()
            .filter(|m| !m.id.starts_with('~') && family_key_for_spec(m) == family)
            .max_by_key(|m| {
                let health_rank = match endpoint_health_for_spec(m, self) {
                    EndpointHealth::ProvenHealthy => 2u8,
                    EndpointHealth::Unmeasured => 1u8,
                    EndpointHealth::Regressed => 0u8,
                };
                (
                    health_rank,
                    version_tuple_for_spec(m),
                    m.capabilities.released_at.unwrap_or(0),
                    m.id.clone(),
                )
            })?;
        let mut spec = newest.clone();
        spec.id = alias.to_string();
        spec.canonical_slug = alias.to_string();
        spec.provider = "openrouter".into();
        spec.provider_type = crate::models::ProviderType::OpenRouter;
        Some(spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ModelCapabilities, ModelSpec, ProviderType};

    fn dated(slug: &str, released_at: Option<u64>) -> ModelSpec {
        ModelSpec {
            id: slug.into(),
            canonical_slug: slug.into(),
            provider: "test".into(),
            provider_type: ProviderType::OpenRouter,
            max_tokens: 8192,
            cost_per_1k: 1.0,
            cost_per_1k_input: 1.0,
            cost_per_1k_output: 1.0,
            is_free: false,
            observed_cost_per_1k: None,
            strengths: vec![],
            capabilities: ModelCapabilities {
                released_at,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: crate::models::spec::PricingSource::Bootstrap,
            supported_parameters: vec![],
        }
    }

    #[test]
    fn live_alias_resolves_to_newest_family_member_over_openrouter() {
        let mut reg = crate::models::ModelRegistry::default();
        reg.register(dated("acme/widget-pro-4.1", None));
        let mut newest = dated("acme/widget-pro-5.2", None);
        newest.provider_type = ProviderType::Ollama;
        newest.max_tokens = 4242;
        reg.register(newest);
        reg.register(dated("acme/widget-mini-9", None));
        let spec = reg.get("~acme/widget-pro-latest").expect("alias resolves");
        assert_eq!(spec.id, "~acme/widget-pro-latest");
        assert_eq!(spec.max_tokens, 4242, "takes the newest member's spec");
        assert_eq!(spec.provider_type, ProviderType::OpenRouter);
        assert!(reg.get("~acme/gadget-latest").is_none());
    }

    #[test]
    fn family_key_strips_versions_across_naming_shapes() {
        assert_eq!(
            family_key("anthropic/claude-opus-4.8"),
            "anthropic/claude-opus"
        );
        assert_eq!(
            family_key("anthropic/claude-sonnet-4.6"),
            "anthropic/claude-sonnet"
        );
        assert_eq!(
            family_key("anthropic/claude-3-7-sonnet"),
            "anthropic/claude-sonnet"
        );
        assert_eq!(
            family_key("deepseek/deepseek-v4-flash"),
            "deepseek/deepseek-flash"
        );
        assert_eq!(
            family_key("deepseek/deepseek-v4.1-flash"),
            "deepseek/deepseek-flash"
        );
        assert_eq!(
            family_key("deepseek/deepseek-v4-flash-0731"),
            "deepseek/deepseek-flash"
        );
        assert_eq!(family_key("openai/gpt-6-luna"), "openai/gpt-luna");
        assert_eq!(family_key("openai/gpt-5.6-luna"), "openai/gpt-luna");
        assert_eq!(family_key("google/gemini-3.8-flash"), "google/gemini-flash");
        assert_eq!(
            family_key("google/gemini-3.1-flash-lite-preview"),
            "google/gemini-flash-lite"
        );
        assert_eq!(
            family_key("Anthropic/Claude-Opus-5.5"),
            "anthropic/claude-opus"
        );
    }

    #[test]
    fn family_key_keeps_free_variants_and_sizes_apart() {
        // :free and parameter sizes are distinct families
        assert_eq!(family_key("qwen/qwen3.8-27b:free"), "qwen/qwen-27b:free");
        assert_eq!(family_key("qwen/qwen3.8-27b"), "qwen/qwen-27b");
        assert_eq!(family_key("qwen/qwen3.8-max-0902"), "qwen/qwen-max");
        assert_eq!(family_key("qwen/qwen3.8-max-prime"), "qwen/qwen-max-prime");
        assert_ne!(
            family_key("meta-llama/llama-3.1-8b"),
            family_key("meta-llama/llama-3.1-70b")
        );
        assert_eq!(family_key("qwen/qwen3-235b-a22b"), "qwen/qwen-235b-a22b");
        assert_eq!(family_key("z-ai/glm-5.3-flash"), "z-ai/glm-flash");
        assert_eq!(family_key("z-ai/glm-5.3"), "z-ai/glm");
    }

    #[test]
    fn version_tuple_orders_numeric_parts() {
        assert_eq!(version_tuple("anthropic/claude-opus-4.8"), vec![4, 8]);
        assert!(
            version_tuple("anthropic/claude-opus-5.5") > version_tuple("anthropic/claude-opus-4.8")
        );
        assert_eq!(version_tuple("acme/plain-model"), Vec::<u32>::new());

        // Snapshot dates (`-0731`, `-20250514`, `-2024-08-06`, `-05-20`) and parameter sizes
        // (`27b`, `8b`, `35b-a3b`, `8x7b`) must never pollute semantic version comparisons.
        assert!(
            version_tuple("deepseek/deepseek-v4.1-flash")
                > version_tuple("deepseek/deepseek-v4-flash-0731"),
            "v4.1 must outrank v4-0731 snapshot"
        );
        assert!(
            version_tuple("anthropic/claude-sonnet-4.6")
                > version_tuple("anthropic/claude-sonnet-4-20250514"),
            "4.6 must outrank 4-20250514 snapshot"
        );
        assert!(
            version_tuple("qwen/qwen3.8-27b") > version_tuple("qwen/qwen3-27b"),
            "qwen3.8-27b must outrank qwen3-27b"
        );
        assert!(
            version_tuple("qwen/qwen3.5-8b") > version_tuple("qwen/qwen3-8b"),
            "qwen3.5-8b must outrank qwen3-8b"
        );
        assert!(
            version_tuple("qwen/qwen3.5-35b-a3b") > version_tuple("qwen/qwen3-35b-a3b"),
            "qwen3.5-35b-a3b must outrank qwen3-35b-a3b"
        );
        assert_eq!(
            version_tuple("google/gemini-2.5-flash-preview-05-20"),
            vec![2, 5]
        );
        assert_eq!(version_tuple("openai/gpt-4o-2024-08-06"), vec![4]);
        assert_eq!(
            version_tuple("mistralai/mixtral-8x7b-instruct-v0.1"),
            vec![0, 1]
        );
    }

    #[test]
    fn older_dated_member_is_superseded_newest_is_not() {
        let old = dated("anthropic/claude-opus-4.8", Some(1_700_000_000));
        let new = dated("anthropic/claude-opus-5.5", Some(1_760_000_000));
        let other = dated("deepseek/deepseek-v4-flash", Some(1_650_000_000));
        let newest = newest_per_family([&old, &new, &other]);
        assert!(is_superseded(&old, &newest));
        assert!(!is_superseded(&new, &newest));
        assert!(
            !is_superseded(&other, &newest),
            "sole member of its family is never superseded"
        );
    }

    #[test]
    fn free_variant_is_not_superseded_by_a_newer_paid_member() {
        let free = dated("qwen/qwen3.8-27b:free", Some(1_700_000_000));
        let paid = dated("qwen/qwen3.9-27b", Some(1_760_000_000));
        let newest = newest_per_family([&free, &paid]);
        assert!(!is_superseded(&free, &newest));
    }

    #[test]
    fn an_undated_hosted_spec_yields_to_a_newer_version_but_never_supersedes() {
        let bootstrap_old = dated("anthropic/claude-3-7-sonnet", None);
        let dated_new = dated("anthropic/claude-sonnet-5.5", Some(1_760_000_000));
        let newest = newest_per_family([&bootstrap_old, &dated_new]);
        assert!(is_superseded(&bootstrap_old, &newest), "3.7 < 5.5");
        let bootstrap_newer = dated("anthropic/claude-sonnet-6", None);
        assert!(!is_superseded(&bootstrap_newer, &newest), "6 > 5.5");
        assert!(newest_per_family([&bootstrap_old]).is_empty());

        let mut local = dated("anthropic/claude-3-7-sonnet", None);
        local.provider_type = ProviderType::Ollama;
        assert!(!is_superseded(&local, &newest), "local copies stay");
    }

    #[test]
    fn same_date_tie_breaks_on_version() {
        let a = dated("google/gemini-3-flash", Some(1_750_000_000));
        let b = dated("google/gemini-3.1-flash", Some(1_750_000_000));
        let newest = newest_per_family([&a, &b]);
        assert!(is_superseded(&a, &newest));
        assert!(!is_superseded(&b, &newest));
    }

    #[test]
    fn registry_reports_a_superseded_member() {
        use crate::models::ModelRegistry;
        let mut r = ModelRegistry::default();
        r.register(dated("acme/widget-4.8", Some(1_700_000_000)));
        r.register(dated("acme/widget-5.5", Some(1_760_000_000)));
        assert!(r.is_superseded_in_registry(&dated("acme/widget-4.8", Some(1_700_000_000))));
        assert!(!r.is_superseded_in_registry(&dated("acme/widget-5.5", Some(1_760_000_000))));
    }

    #[test]
    fn an_alias_target_is_never_superseded() {
        let mut old = dated("acme/widget-4.8", Some(1_700_000_000));
        old.capabilities.is_alias_target = true;
        let new = dated("acme/widget-5.5", Some(1_760_000_000));
        let newest = newest_per_family([&old, &new]);
        assert!(!is_superseded(&old, &newest));
    }

    #[test]
    fn join_key_uses_the_canonical_slug_for_direct_ids_and_ignores_free() {
        let mut direct = dated("widget-5-5-20260101", Some(1));
        direct.canonical_slug = "acme/widget-5-5-20260101".into();
        assert_eq!(join_key(&direct), "acme/widget");
        assert_eq!(
            join_key(&dated("acme/widget-5.5:free", None)),
            "acme/widget"
        );
        assert_eq!(join_key(&dated("acme/widget-4.8", None)), "acme/widget");
    }

    #[test]
    fn family_benchmarks_pick_the_newest_benchmarked_member() {
        let mut a = dated("acme/widget-4.8", Some(1_700_000_000));
        a.capabilities.intelligence_index = Some(30.0);
        let mut b = dated("acme/widget-5.0", Some(1_750_000_000));
        b.capabilities.intelligence_index = Some(38.0);
        let c = dated("acme/widget-5.5", Some(1_760_000_000));
        let fb = family_benchmarks([&a, &b, &c]);
        assert_eq!(
            fb.get("acme/widget"),
            Some(&(38.0, "acme/widget-5.0".to_string()))
        );
    }

    #[test]
    fn codename_continuities_and_provider_prefixes_join_canonical_family() {
        for slug in [
            "google/gemini-4-carbon",
            "models/gemini-4-carbon",
            "google-direct/gemini-4-carbon",
            "gemini-4-carbon",
            "google/gemini-4-argon",
            "google/gemini-3.1-pro",
            "~google/gemini-pro-latest",
        ] {
            let normalized = slug.strip_prefix('~').unwrap_or(slug);
            assert_eq!(
                family_key(normalized),
                "google/gemini-pro",
                "slug '{slug}' must map to canonical google/gemini-pro family"
            );
        }
        assert!(
            version_tuple("google/gemini-4-carbon") > version_tuple("google/gemini-4-argon"),
            "4-carbon must outrank retired 4-argon within gemini-pro"
        );
        assert!(
            version_tuple("google/gemini-4-argon") > version_tuple("google/gemini-3.1-pro"),
            "4-argon must outrank 3.1-pro"
        );

        for slug in [
            "google/gemini-4-neon",
            "models/gemini-4-neon",
            "google-direct/gemini-4-neon",
            "gemini-4-neon",
            "google/gemini-3.8-flash",
            "gemini-3.8-flash",
        ] {
            assert_eq!(
                family_key(slug),
                "google/gemini-flash",
                "slug '{slug}' must map to canonical google/gemini-flash family"
            );
        }
        assert!(version_tuple("google/gemini-4-neon") > version_tuple("google/gemini-3.8-flash"));

        assert_eq!(family_key("openai/gpt-6-astra"), "openai/gpt-astra");
        assert_eq!(family_key("openai/gpt-5.5-pro"), "openai/gpt-astra");
        assert!(version_tuple("openai/gpt-6-astra") > version_tuple("openai/gpt-5.5-pro"));
        assert_eq!(family_key("openai/gpt-6-sol"), "openai/gpt-sol");
        assert_eq!(family_key("openai/gpt-5.4-mini"), "openai/gpt-mini");
        assert_eq!(
            family_key("anthropic/claude-fable-6.0"),
            "anthropic/claude-fable"
        );

        // Brand-new unseen vendor codename joins canonical family via `alias_of` without code/YAML edits.
        let mut future_codename = dated("google/gemini-5-xenon", Some(1_850_000_000));
        future_codename.capabilities.alias_of = Some("~google/gemini-pro-latest".to_string());
        assert_eq!(family_key_for_spec(&future_codename), "google/gemini-pro");
        assert!(version_tuple_for_spec(&future_codename) > version_tuple("google/gemini-4-carbon"));
    }

    #[test]
    fn family_leader_set_enforces_health_gated_supersession_and_multi_provider_coexistence() {
        use crate::models::{ModelRegistry, ModelScore};
        let mut reg = ModelRegistry::default();

        let proven_v3 = dated("google/gemini-3.1-pro", Some(1_760_000_000));
        let regressed_v4 = dated("google/gemini-4-carbon", Some(1_790_000_000));
        reg.register(proven_v3.clone());
        reg.register(regressed_v4.clone());

        let mut scores = HashMap::new();
        scores.insert(
            "google/gemini-3.1-pro".to_string(),
            ModelScore {
                success_rate: 0.98,
                quality_score: 0.95,
                p50_latency_ms: Some(620),
                n_calls: 20,
                success_count: 19,
                ..Default::default()
            },
        );
        scores.insert(
            "google/gemini-4-carbon".to_string(),
            ModelScore {
                success_rate: 0.20,
                quality_score: 0.20,
                p50_latency_ms: Some(900),
                n_calls: 10,
                success_count: 2,
                ..Default::default()
            },
        );
        reg.inject_scoreboard(scores);

        assert_eq!(
            endpoint_health_for_spec(&proven_v3, &reg),
            EndpointHealth::ProvenHealthy
        );
        assert_eq!(
            endpoint_health_for_spec(&regressed_v4, &reg),
            EndpointHealth::Regressed
        );

        let leaders = FamilyLeaderSet::from_specs([&proven_v3, &regressed_v4], &reg);
        assert_eq!(
            leaders.superseded_by(&proven_v3, EndpointHealth::ProvenHealthy),
            None,
            "regressed newer release must NEVER supersede a ProvenHealthy release"
        );
        assert!(
            latest_endpoint_metrics_bonus(&regressed_v4, EndpointHealth::Regressed, &leaders) < 0.0,
            "regressed endpoint must receive a negative metrics penalty"
        );

        // Undated GoogleDirect ProvenHealthy endpoint DOES supersede older release,
        // and coexists head-to-head with healthy OpenRouter sibling of the same version.
        let mut reg2 = ModelRegistry::default();
        let old_or = dated("google/gemini-3.1-pro", Some(1_760_000_000));
        let mut direct_carbon = dated("models/gemini-4-carbon", None);
        direct_carbon.provider_type = ProviderType::GoogleDirect;
        let or_carbon = dated("google/gemini-4-carbon", Some(1_790_000_000));
        reg2.register(old_or.clone());
        reg2.register(direct_carbon.clone());
        reg2.register(or_carbon.clone());

        let mut scores2 = HashMap::new();
        for id in [
            "google/gemini-3.1-pro",
            "models/gemini-4-carbon",
            "google/gemini-4-carbon",
        ] {
            scores2.insert(
                id.to_string(),
                ModelScore {
                    success_rate: 0.99,
                    quality_score: 0.96,
                    p50_latency_ms: Some(380),
                    n_calls: 12,
                    success_count: 12,
                    ..Default::default()
                },
            );
        }
        reg2.inject_scoreboard(scores2);

        let leaders2 = FamilyLeaderSet::from_specs([&old_or, &direct_carbon, &or_carbon], &reg2);
        assert!(
            leaders2
                .superseded_by(&old_or, EndpointHealth::ProvenHealthy)
                .is_some(),
            "older 3.1-pro must yield to healthy 4-carbon"
        );
        assert_eq!(
            leaders2.superseded_by(&direct_carbon, EndpointHealth::ProvenHealthy),
            None,
            "GoogleDirect 4-carbon must NOT be superseded by OpenRouter 4-carbon"
        );
        assert_eq!(
            leaders2.superseded_by(&or_carbon, EndpointHealth::ProvenHealthy),
            None,
            "OpenRouter 4-carbon must NOT be superseded by GoogleDirect 4-carbon"
        );
        assert_eq!(
            latest_endpoint_metrics_bonus(&direct_carbon, EndpointHealth::ProvenHealthy, &leaders2),
            LATEST_MEASURED_ENDPOINT_BONUS
        );
    }

    #[test]
    fn degraded_newer_endpoint_never_supersedes_operational_or_gets_latest_bonus() {
        use crate::models::{ModelOperationalStatus, ModelRegistry, ModelScore};
        let mut reg = ModelRegistry::default();

        let operational_prev = dated("google/gemini-3.1-pro", Some(1_760_000_000));
        let degraded_latest = dated("google/gemini-4-carbon", Some(1_790_000_000));
        reg.register(operational_prev.clone());
        reg.register(degraded_latest.clone());
        reg.set_operational_status("google/gemini-4-carbon", ModelOperationalStatus::Degraded);

        let mut scores = HashMap::new();
        for id in ["google/gemini-3.1-pro", "google/gemini-4-carbon"] {
            scores.insert(
                id.to_string(),
                ModelScore {
                    success_rate: 0.99,
                    quality_score: 0.96,
                    p50_latency_ms: Some(360),
                    n_calls: 20,
                    success_count: 20,
                    ..Default::default()
                },
            );
        }
        reg.inject_scoreboard(scores);

        let prev_health = endpoint_health_for_spec(&operational_prev, &reg);
        let degraded_health = endpoint_health_for_spec(&degraded_latest, &reg);
        assert_eq!(prev_health, EndpointHealth::ProvenHealthy);
        assert_eq!(
            degraded_health,
            EndpointHealth::Regressed,
            "Degraded operational status must classify as Regressed despite historical score"
        );

        let leaders = FamilyLeaderSet::from_specs([&operational_prev, &degraded_latest], &reg);
        assert_eq!(
            leaders.superseded_by(&operational_prev, prev_health),
            None,
            "Degraded newer endpoint must NEVER supersede an Operational prior endpoint"
        );
        assert_ne!(
            latest_endpoint_metrics_bonus(&degraded_latest, degraded_health, &leaders),
            LATEST_MEASURED_ENDPOINT_BONUS,
            "Degraded endpoint must never receive LATEST_MEASURED_ENDPOINT_BONUS"
        );
        assert!(
            latest_endpoint_metrics_bonus(&degraded_latest, degraded_health, &leaders) < 0.0,
            "Degraded endpoint must receive regression penalty"
        );
    }
}
