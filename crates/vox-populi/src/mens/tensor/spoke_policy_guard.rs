//! Machine-enforced MENS spoke boundary guard (`SPOKE-01`).
//!
//! Validates `contracts/mens/spoke-scope-policy.v1.yaml` and ensures no active
//! training profile (`mens/config/domain-profiles.yaml`), training preset
//! (`contracts/mens/training-presets.v1.yaml`), mix config (`mens/config/mix-*.yaml`),
//! HF hub card (`mens/config/hub-cards.yaml`), or corpus extractor targets a
//! `forbidden` compiler/codegen-owned spoke (`css`, `tailwind`, `sql`, `openapi`,
//! `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::mens::tensor::domain_profiles::{DomainProfilesFile, TrainMethod};
use crate::mens::tensor::spoke_validate::SpokeViolation;

/// Required `forbidden` spokes from `contracts/mens/spoke-scope-policy.v1.yaml` (`SPOKE-01`).
pub const REQUIRED_FORBIDDEN_SPOKES: [&str; 8] = [
    "css",
    "tailwind",
    "sql",
    "openapi",
    "dockerfile",
    "tauri-json",
    "mermaid",
    "visus-vlm",
];

/// Corpus extractor identifiers audited against `spoke-scope-policy.v1.yaml`.
pub const REGISTERED_CORPUS_EXTRACTOR_SPOKES: [&str; 8] = [
    "vox_lang",
    "rust_workspace",
    "structured_shell",
    "mcp_tool_chain",
    "agent_harness",
    "speech_to_code",
    "populi_mesh",
    "skill_creation",
];

/// Spoke lifecycle disposition in `contracts/mens/spoke-scope-policy.v1.yaml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpokeDisposition {
    CanonicalActive,
    ExperimentalGated,
    Forbidden,
}

/// Serving backend invariants in `contracts/mens/spoke-scope-policy.v1.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServingBackendsSpec {
    pub training: Vec<String>,
    pub local_serving: Vec<String>,
    pub gpu_mutual_exclusion: String,
}

/// One spoke entry inside `contracts/mens/spoke-scope-policy.v1.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpokeScopeRule {
    pub id: String,
    pub disposition: SpokeDisposition,
    pub rationale: String,
    #[serde(default)]
    pub owned_by_compiler_or_codegen: Vec<String>,
    #[serde(default)]
    pub eval_suite: Option<String>,
    #[serde(default)]
    pub gate_p_value_max: Option<f64>,
}

/// Typed representation of `contracts/mens/spoke-scope-policy.v1.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpokeScopePolicyFile {
    #[serde(rename = "x-vox-version")]
    pub x_vox_version: u32,
    pub schema_version: u32,
    pub serving_backends: ServingBackendsSpec,
    pub spokes: Vec<SpokeScopeRule>,
}

#[derive(Debug, Deserialize)]
struct TrainingPresetsFile {
    #[serde(default)]
    presets: Vec<TrainingPresetIdEntry>,
}

#[derive(Debug, Deserialize)]
struct TrainingPresetIdEntry {
    id: String,
}

#[derive(Debug, Deserialize)]
struct HubCardsSpokesFile {
    #[serde(default)]
    spokes: Vec<HubCardSpokeEntry>,
}

#[derive(Debug, Deserialize)]
struct HubCardSpokeEntry {
    id: String,
    status: String,
}

#[derive(Debug, Default, Deserialize)]
struct MixConfigYamlInspection {
    #[serde(default)]
    include_lanes: Vec<String>,
    #[serde(default)]
    output: Option<String>,
    #[serde(default)]
    sources: Vec<MixSourceYamlEntry>,
}

#[derive(Debug, Default, Deserialize)]
struct MixSourceYamlEntry {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    lane: Option<String>,
}

/// Normalize spoke / profile / manifest aliases to policy canonical kebab-case IDs.
#[must_use]
pub fn canonicalize_spoke_id(raw: &str) -> String {
    let norm = raw.trim().to_ascii_lowercase().replace('_', "-");
    match norm.as_str() {
        "vox-lang" | "vox-gen" => "vox-lang".to_string(),
        "rust" | "rust-workspace" | "vox-arch" => "vox-arch".to_string(),
        "harness" | "agent-harness" => "harness".to_string(),
        "oratio" | "speech-to-code" => "oratio".to_string(),
        "ui-interop" | "svelte5-tsx-tauri2-mjs" => "ui-interop".to_string(),
        _ => norm,
    }
}

fn matches_forbidden_identifier(
    candidate: &str,
    forbidden_ids: &BTreeSet<String>,
) -> Option<String> {
    let norm = canonicalize_spoke_id(candidate);
    for f in forbidden_ids {
        if norm == *f
            || norm.starts_with(&format!("{f}-"))
            || norm.ends_with(&format!("-{f}"))
            || norm.contains(&format!("-{f}-"))
        {
            return Some(f.clone());
        }
    }
    None
}

fn matches_forbidden_path_or_token(raw: &str, forbidden_ids: &BTreeSet<String>) -> Option<String> {
    for part in raw.split(['/', '\\']) {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let stem = trimmed
            .trim_end_matches(".jsonl")
            .trim_end_matches(".json")
            .trim_end_matches(".yaml")
            .trim_end_matches(".yml");
        if let Some(hit) = matches_forbidden_identifier(stem, forbidden_ids) {
            return Some(hit);
        }
    }
    None
}

fn is_safe_workspace_relative_owner_path(owner: &str) -> bool {
    let trimmed = owner.trim();
    if trimmed.is_empty() {
        return false;
    }
    let p = Path::new(trimmed);
    if p.is_absolute() || trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return false;
    }
    !p.components().any(|c| {
        matches!(
            c,
            std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_)
        )
    })
}

fn inspect_mix_yaml_str(
    mix_filename: &str,
    yaml_raw: &str,
    forbidden_spokes: &BTreeSet<String>,
    violations: &mut Vec<SpokeViolation>,
) {
    let parsed: MixConfigYamlInspection = match serde_yaml::from_str(yaml_raw) {
        Ok(m) => m,
        Err(err) => {
            violations.push(SpokeViolation(format!(
                "mix config '{mix_filename}' failed YAML parse during spoke policy inspection: {err}"
            )));
            return;
        }
    };
    if let Some(ref out) = parsed.output
        && let Some(hit) = matches_forbidden_path_or_token(out, forbidden_spokes)
    {
        violations.push(SpokeViolation(format!(
            "mix config '{mix_filename}' output '{out}' targets forbidden spoke '{hit}'"
        )));
    }
    for lane in &parsed.include_lanes {
        if let Some(hit) = matches_forbidden_path_or_token(lane, forbidden_spokes) {
            violations.push(SpokeViolation(format!(
                "mix config '{mix_filename}' include_lanes '{lane}' targets forbidden spoke '{hit}'"
            )));
        }
    }
    for src in &parsed.sources {
        for (field_label, val_opt) in [
            ("sources[].path", src.path.as_deref()),
            ("sources[].name", src.name.as_deref()),
            ("sources[].id", src.id.as_deref()),
            ("sources[].lane", src.lane.as_deref()),
        ] {
            if let Some(val) = val_opt
                && let Some(hit) = matches_forbidden_path_or_token(val, forbidden_spokes)
            {
                violations.push(SpokeViolation(format!(
                    "mix config '{mix_filename}' {field_label} '{val}' targets forbidden spoke '{hit}'"
                )));
            }
        }
    }
}

/// Validate parsed policy contract and workspace training/serving surfaces.
pub fn validate_policy_surfaces(
    policy: &SpokeScopePolicyFile,
    profiles: &DomainProfilesFile,
    preset_ids: &[String],
    mix_stems: &[String],
    hub_spokes: &[(String, String)],
    extractor_spokes: &[String],
    workspace_root: &Path,
) -> Vec<SpokeViolation> {
    let mut violations = Vec::new();

    if policy.x_vox_version < 1 {
        violations.push(SpokeViolation(format!(
            "spoke-scope-policy x-vox-version must be >= 1, got {}",
            policy.x_vox_version
        )));
    }
    if policy.schema_version != 1 {
        violations.push(SpokeViolation(format!(
            "spoke-scope-policy schema_version must be 1, got {}",
            policy.schema_version
        )));
    }
    if policy.serving_backends.training.is_empty()
        || policy.serving_backends.local_serving.is_empty()
        || policy
            .serving_backends
            .gpu_mutual_exclusion
            .trim()
            .is_empty()
    {
        violations.push(SpokeViolation(
            "spoke-scope-policy serving_backends must define non-empty training, local_serving, and gpu_mutual_exclusion".to_string(),
        ));
    }

    let mut rules_by_id: BTreeMap<String, &SpokeScopeRule> = BTreeMap::new();
    let mut allowed_finetune_spokes: BTreeSet<String> = BTreeSet::new();
    let mut forbidden_spokes: BTreeSet<String> = BTreeSet::new();

    for rule in &policy.spokes {
        let id = canonicalize_spoke_id(&rule.id);
        if rules_by_id.insert(id.clone(), rule).is_some() {
            violations.push(SpokeViolation(format!(
                "duplicate spoke id '{}' in contracts/mens/spoke-scope-policy.v1.yaml",
                rule.id
            )));
        }
        for owner in &rule.owned_by_compiler_or_codegen {
            if !is_safe_workspace_relative_owner_path(owner) {
                violations.push(SpokeViolation(format!(
                    "spoke '{}' owner path '{}' must be workspace-relative without '..' or root prefix",
                    rule.id, owner
                )));
                continue;
            }
            if workspace_root.exists() && !workspace_root.join(owner.trim()).exists() {
                violations.push(SpokeViolation(format!(
                    "spoke '{}' owner path '{}' does not exist",
                    rule.id, owner
                )));
            }
        }
        match rule.disposition {
            SpokeDisposition::CanonicalActive | SpokeDisposition::ExperimentalGated => {
                allowed_finetune_spokes.insert(id.clone());
                if rule
                    .eval_suite
                    .as_deref()
                    .is_none_or(|s| s.trim().is_empty())
                {
                    violations.push(SpokeViolation(format!(
                        "active/experimental spoke '{}' must specify a non-empty eval_suite",
                        rule.id
                    )));
                }
                match rule.gate_p_value_max {
                    Some(p) if p.is_finite() && p > 0.0 && p <= 0.05 => {}
                    other => violations.push(SpokeViolation(format!(
                        "active/experimental spoke '{}' must specify gate_p_value_max in (0.0, 0.05], got {other:?}",
                        rule.id
                    ))),
                }
            }
            SpokeDisposition::Forbidden => {
                forbidden_spokes.insert(id.clone());
                if rule.eval_suite.is_some() || rule.gate_p_value_max.is_some() {
                    violations.push(SpokeViolation(format!(
                        "forbidden spoke '{}' must set eval_suite: null and gate_p_value_max: null",
                        rule.id
                    )));
                }
                if rule.owned_by_compiler_or_codegen.is_empty() {
                    violations.push(SpokeViolation(format!(
                        "forbidden spoke '{}' must name at least one compiler/codegen owner path",
                        rule.id
                    )));
                }
            }
        }
    }

    for required_forbidden in REQUIRED_FORBIDDEN_SPOKES {
        match rules_by_id.get(required_forbidden) {
            Some(rule) if rule.disposition == SpokeDisposition::Forbidden => {}
            Some(_) => violations.push(SpokeViolation(format!(
                "required forbidden spoke '{required_forbidden}' is not marked disposition: forbidden"
            ))),
            None => violations.push(SpokeViolation(format!(
                "required forbidden spoke '{required_forbidden}' missing from spoke-scope-policy.v1.yaml"
            ))),
        }
        forbidden_spokes.insert(required_forbidden.to_string());
    }

    for (profile_name, profile) in &profiles.profiles {
        if let Some(hit) = matches_forbidden_identifier(profile_name, &forbidden_spokes) {
            violations.push(SpokeViolation(format!(
                "domain-profiles profile '{profile_name}' targets forbidden spoke '{hit}'"
            )));
        }
        if let Some(mc) = &profile.mix_config {
            let stem = Path::new(mc)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(mc.as_str())
                .trim_start_matches("mix-");
            if let Some(hit) = matches_forbidden_identifier(stem, &forbidden_spokes) {
                violations.push(SpokeViolation(format!(
                    "domain-profiles profile '{profile_name}' mix_config '{mc}' targets forbidden spoke '{hit}'"
                )));
            }
        }
        let is_finetuned = profile.base.as_ref().is_some_and(|b| {
            matches!(
                b.method,
                TrainMethod::Qlora | TrainMethod::FullSft | TrainMethod::Dpo | TrainMethod::Orpo
            )
        });
        if is_finetuned {
            let canonical = canonicalize_spoke_id(profile_name);
            if !allowed_finetune_spokes.contains(&canonical) {
                violations.push(SpokeViolation(format!(
                    "domain-profiles fine-tune profile '{profile_name}' (canonical '{canonical}') is not in spoke-scope-policy active/experimental allowlist"
                )));
            }
        }
    }

    for preset_id in preset_ids {
        if let Some(hit) = matches_forbidden_identifier(preset_id, &forbidden_spokes) {
            violations.push(SpokeViolation(format!(
                "training preset '{preset_id}' targets forbidden spoke '{hit}'"
            )));
        }
    }

    for mix_stem in mix_stems {
        let stem = mix_stem.trim_start_matches("mix-");
        if let Some(hit) = matches_forbidden_identifier(stem, &forbidden_spokes) {
            violations.push(SpokeViolation(format!(
                "mix config 'mix-{stem}.yaml' targets forbidden spoke '{hit}'"
            )));
        }
    }

    let mix_dir = workspace_root.join("mens/config");
    if mix_dir.is_dir()
        && let Ok(entries) = std::fs::read_dir(&mix_dir)
    {
        let mut mix_paths = Vec::new();
        for entry in entries.flatten() {
            let fname = entry.file_name();
            let s = fname.to_string_lossy();
            if s.starts_with("mix-") && (s.ends_with(".yaml") || s.ends_with(".yml")) {
                mix_paths.push((s.into_owned(), entry.path()));
            }
        }
        mix_paths.sort_by(|a, b| a.0.cmp(&b.0));
        for (fname, path) in mix_paths {
            match vox_bounded_fs::read_utf8_path_capped(&path) {
                Ok(yaml_raw) => {
                    inspect_mix_yaml_str(&fname, &yaml_raw, &forbidden_spokes, &mut violations);
                }
                Err(err) => {
                    violations.push(SpokeViolation(format!(
                        "mix config '{fname}' could not be read via bounded fs: {err}"
                    )));
                }
            }
        }
    }

    for (spoke_id, status) in hub_spokes {
        if let Some(hit) = matches_forbidden_identifier(spoke_id, &forbidden_spokes) {
            violations.push(SpokeViolation(format!(
                "HF hub-cards spoke '{spoke_id}' (status '{status}') targets forbidden spoke '{hit}'"
            )));
        }
        if matches!(status.as_str(), "trained" | "active" | "gated_baseline") {
            let canonical = canonicalize_spoke_id(spoke_id);
            if !allowed_finetune_spokes.contains(&canonical) {
                violations.push(SpokeViolation(format!(
                    "HF hub-cards active/trained spoke '{spoke_id}' (canonical '{canonical}') is not allowed by spoke-scope-policy"
                )));
            }
        }
    }

    for extractor in extractor_spokes {
        if let Some(hit) = matches_forbidden_identifier(extractor, &forbidden_spokes) {
            violations.push(SpokeViolation(format!(
                "corpus extractor spoke '{extractor}' targets forbidden spoke '{hit}'"
            )));
        }
    }

    violations
}

/// Load repository SSOT contracts and validate MENS spoke policy compliance (`vox ci spoke-policy-guard`).
pub fn validate_workspace_spoke_policy(
    workspace_root: &Path,
) -> anyhow::Result<Vec<SpokeViolation>> {
    let policy_path = workspace_root.join("contracts/mens/spoke-scope-policy.v1.yaml");
    let policy_raw = vox_bounded_fs::read_utf8_path_capped(&policy_path)
        .with_context(|| format!("read {}", policy_path.display()))?;
    let policy: SpokeScopePolicyFile = serde_yaml::from_str(&policy_raw)
        .with_context(|| format!("parse {}", policy_path.display()))?;

    let profiles = DomainProfilesFile::load(Some(workspace_root))
        .context("load mens/config/domain-profiles.yaml")?;

    let presets_path = workspace_root.join("contracts/mens/training-presets.v1.yaml");
    let presets_raw = vox_bounded_fs::read_utf8_path_capped(&presets_path)
        .with_context(|| format!("read {}", presets_path.display()))?;
    let presets_file: TrainingPresetsFile = serde_yaml::from_str(&presets_raw)
        .with_context(|| format!("parse {}", presets_path.display()))?;
    let preset_ids: Vec<String> = presets_file.presets.into_iter().map(|p| p.id).collect();

    let mut mix_stems = Vec::new();
    let mix_dir = workspace_root.join("mens/config");
    if mix_dir.is_dir() {
        for entry in
            std::fs::read_dir(&mix_dir).with_context(|| format!("read {}", mix_dir.display()))?
        {
            let entry = entry?;
            let fname = entry.file_name();
            let s = fname.to_string_lossy();
            if s.starts_with("mix-") && (s.ends_with(".yaml") || s.ends_with(".yml")) {
                let stem = s
                    .trim_end_matches(".yaml")
                    .trim_end_matches(".yml")
                    .to_string();
                mix_stems.push(stem);
            }
        }
    }
    mix_stems.sort();

    let hub_path = workspace_root.join("mens/config/hub-cards.yaml");
    let hub_raw = vox_bounded_fs::read_utf8_path_capped(&hub_path)
        .with_context(|| format!("read {}", hub_path.display()))?;
    let hub_file: HubCardsSpokesFile =
        serde_yaml::from_str(&hub_raw).with_context(|| format!("parse {}", hub_path.display()))?;
    let hub_spokes: Vec<(String, String)> = hub_file
        .spokes
        .into_iter()
        .map(|s| (s.id, s.status))
        .collect();

    let extractor_spokes: Vec<String> = REGISTERED_CORPUS_EXTRACTOR_SPOKES
        .iter()
        .map(|s| (*s).to_string())
        .collect();

    Ok(validate_policy_surfaces(
        &policy,
        &profiles,
        &preset_ids,
        &mix_stems,
        &hub_spokes,
        &extractor_spokes,
        workspace_root,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    #[test]
    fn shipped_workspace_passes_spoke_policy_guard() {
        let root = repo_root();
        let violations =
            validate_workspace_spoke_policy(&root).expect("load workspace spoke policy");
        assert!(
            violations.is_empty(),
            "shipped workspace has spoke-policy violations: {violations:?}"
        );
    }

    #[test]
    fn rejects_every_forbidden_spoke_across_profiles_presets_mixes_hub_and_extractors() {
        let root = repo_root();
        let policy_raw =
            std::fs::read_to_string(root.join("contracts/mens/spoke-scope-policy.v1.yaml"))
                .unwrap();
        let policy: SpokeScopePolicyFile = serde_yaml::from_str(&policy_raw).unwrap();
        let base_profiles = DomainProfilesFile::load(Some(&root)).unwrap();

        for forbidden in REQUIRED_FORBIDDEN_SPOKES {
            // 1. Domain profile targeting forbidden spoke
            let mut bad_profiles: DomainProfilesFile =
                serde_yaml::from_str(&format!(
                    "profiles:\n  {forbidden}:\n    description: bad\n    base:\n      model: small_code_default\n      method: qlora\n      preset: qwen3_16g\n    mix_config: mens/config/mix-{forbidden}.yaml\n"
                ))
                .unwrap();
            let v1 = validate_policy_surfaces(
                &policy,
                &bad_profiles,
                &[],
                &[],
                &[],
                &[],
                Path::new("/nonexistent"),
            );
            assert!(
                v1.iter().any(|v| v.0.contains(forbidden)),
                "profile targeting '{forbidden}' must be rejected, got {v1:?}"
            );

            // 2. Training preset targeting forbidden spoke
            bad_profiles.profiles.clear();
            let v2 = validate_policy_surfaces(
                &policy,
                &base_profiles,
                &[forbidden.to_string()],
                &[],
                &[],
                &[],
                Path::new("/nonexistent"),
            );
            assert!(
                v2.iter().any(|v| v.0.contains(forbidden)),
                "preset '{forbidden}' must be rejected, got {v2:?}"
            );

            // 3. Mix config targeting forbidden spoke
            let v3 = validate_policy_surfaces(
                &policy,
                &base_profiles,
                &[],
                &[format!("mix-{forbidden}")],
                &[],
                &[],
                Path::new("/nonexistent"),
            );
            assert!(
                v3.iter().any(|v| v.0.contains(forbidden)),
                "mix config 'mix-{forbidden}' must be rejected, got {v3:?}"
            );

            // 4. HF hub card targeting forbidden spoke
            let v4 = validate_policy_surfaces(
                &policy,
                &base_profiles,
                &[],
                &[],
                &[(forbidden.to_string(), "trained".to_string())],
                &[],
                Path::new("/nonexistent"),
            );
            assert!(
                v4.iter().any(|v| v.0.contains(forbidden)),
                "hub card '{forbidden}' must be rejected, got {v4:?}"
            );

            // 5. Corpus extractor targeting forbidden spoke
            let v5 = validate_policy_surfaces(
                &policy,
                &base_profiles,
                &[],
                &[],
                &[],
                &[forbidden.replace('-', "_")],
                Path::new("/nonexistent"),
            );
            assert!(
                v5.iter().any(|v| v.0.contains(forbidden)),
                "corpus extractor '{forbidden}' must be rejected, got {v5:?}"
            );
        }
    }

    #[test]
    fn rejects_owner_path_traversal_and_smuggled_forbidden_mix_sources() {
        let root = repo_root();
        let policy_raw = vox_bounded_fs::read_utf8_path_capped(
            &root.join("contracts/mens/spoke-scope-policy.v1.yaml"),
        )
        .unwrap();
        let mut bad_policy: SpokeScopePolicyFile = serde_yaml::from_str(&policy_raw).unwrap();
        let base_profiles = DomainProfilesFile::load(Some(&root)).unwrap();

        let css_rule = bad_policy
            .spokes
            .iter_mut()
            .find(|r| r.id == "css")
            .expect("css rule");
        css_rule.owned_by_compiler_or_codegen =
            vec!["/etc/hosts".to_string(), "../outside-repo".to_string()];

        let tmp = tempfile::tempdir().unwrap();
        let mix_dir = tmp.path().join("mens/config");
        std::fs::create_dir_all(&mix_dir).unwrap();
        std::fs::write(
            mix_dir.join("mix-vox-lang.yaml"),
            "include_lanes: [vox_codegen]\nsources:\n  - path: mens/data/mix_sources/tailwind_sft.jsonl\n  - name: visus-vlm-pairs\n",
        )
        .unwrap();

        let violations = validate_policy_surfaces(
            &bad_policy,
            &base_profiles,
            &[],
            &["mix-vox-lang".to_string()],
            &[],
            &[],
            tmp.path(),
        );
        assert!(
            violations.iter().any(|v| v.0.contains("/etc/hosts")),
            "absolute owner path must be rejected: {violations:?}"
        );
        assert!(
            violations.iter().any(|v| v.0.contains("../outside-repo")),
            "parent-dir traversal owner path must be rejected: {violations:?}"
        );
        assert!(
            violations.iter().any(|v| v.0.contains("tailwind")),
            "smuggled tailwind mix source path must be rejected: {violations:?}"
        );
        assert!(
            violations.iter().any(|v| v.0.contains("visus-vlm")),
            "smuggled visus-vlm mix source name must be rejected: {violations:?}"
        );
    }
}
