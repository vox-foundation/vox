use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use std::collections::HashSet;
use std::path::Path;

fn has_local_model_prefix(clean: &str) -> bool {
    const LOCAL_PREFIXES: &[&str] = &[
        "ollama/",
        "voxlocal/",
        "vox_local/",
        "vox-local/",
        "populi_local/",
        "populimesh/",
        "omlx/",
        "omlx_local/",
        "omlx-local/",
        "mens/",
        "local/",
    ];
    LOCAL_PREFIXES.iter().any(|p| clean.starts_with(p))
}

fn normalize_digit_separators(slug: &str) -> String {
    let chars: Vec<char> = slug.chars().collect();
    let mut out = String::with_capacity(slug.len());
    for (i, ch) in chars.iter().copied().enumerate() {
        if i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_digit()
            && chars[i + 1].is_ascii_digit()
            && ch == '.'
        {
            out.push('-');
        } else {
            out.push(ch);
        }
    }
    out
}

fn clean_model_slug(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    trimmed.strip_prefix('~').unwrap_or(&trimmed).to_string()
}

fn bare_model_slug(raw: &str) -> String {
    let clean = clean_model_slug(raw);
    let clean = clean.strip_prefix("models/").unwrap_or(&clean);
    match clean.split_once('/') {
        Some((_, rest)) => rest.to_string(),
        None => clean.to_string(),
    }
}

fn is_retired_against_pins(raw: &str, pins: &vox_config::ModelPinsConfig) -> bool {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return false;
    }
    let clean = clean_model_slug(&normalized);
    if has_local_model_prefix(&clean) {
        return false;
    }
    let norm_clean = normalize_digit_separators(&clean);
    let bare = bare_model_slug(&normalized);
    let norm_bare = normalize_digit_separators(&bare);
    let matches_entry = |r: &str| {
        let rl = r.trim().to_ascii_lowercase();
        if rl.is_empty() {
            return false;
        }
        let r_clean = clean_model_slug(&rl);
        let r_norm_clean = normalize_digit_separators(&r_clean);
        let r_bare = bare_model_slug(&rl);
        let r_norm_bare = normalize_digit_separators(&r_bare);
        rl == normalized
            || r_clean == clean
            || r_norm_clean == norm_clean
            || r_bare == bare
            || r_norm_bare == norm_bare
    };
    pins.retired_ids.iter().any(|r| matches_entry(r))
        || pins.retired_migrations.keys().any(|r| matches_entry(r))
}

fn has_migration_against_pins(raw: &str, pins: &vox_config::ModelPinsConfig) -> bool {
    let normalized = raw.trim().to_ascii_lowercase();
    let clean = clean_model_slug(&normalized);
    if clean.is_empty() || has_local_model_prefix(&clean) {
        return false;
    }
    let norm_clean = normalize_digit_separators(&clean);
    let bare = bare_model_slug(&normalized);
    let norm_bare = normalize_digit_separators(&bare);
    pins.retired_migrations.keys().any(|r| {
        let rl = r.trim().to_ascii_lowercase();
        let r_clean = clean_model_slug(&rl);
        let r_norm_clean = normalize_digit_separators(&r_clean);
        let r_bare = bare_model_slug(&rl);
        let r_norm_bare = normalize_digit_separators(&r_bare);
        rl == normalized
            || r_clean == clean
            || r_norm_clean == norm_clean
            || r_bare == bare
            || r_norm_bare == norm_bare
    })
}

#[inline(never)]
pub fn run(root: &Path) -> Result<()> {
    println!("{}", "Checking model-routing.v1.yaml contract...".cyan());

    let yaml_path = root.join("contracts/orchestration/model-routing.v1.yaml");
    if !yaml_path.exists() {
        anyhow::bail!("Missing model-routing.v1.yaml at {}", yaml_path.display());
    }

    let contents =
        std::fs::read_to_string(&yaml_path).context("Failed to read model-routing.v1.yaml")?;

    let config: vox_config::ModelRoutingConfig = serde_yaml::from_str(&contents)
        .context("Failed to parse model-routing.v1.yaml against the ModelRoutingConfig schema")?;

    println!("{} Parsed successfully.", "✓".green());

    if config.exploration.budget_usd_per_day <= 0.0 {
        anyhow::bail!("exploration.budget_usd_per_day must be > 0.0");
    }
    println!(
        "{} Exploration budget is sane: ${:.2}/day",
        "✓".green(),
        config.exploration.budget_usd_per_day
    );

    if config.latency_bands.excellent_ms >= config.latency_bands.poor_ms {
        anyhow::bail!("latency_bands.excellent_ms must be strictly less than poor_ms");
    }

    let qw = &config.quality_weights;
    let qw_sum = qw.socrates_factuality
        + qw.contradiction_inverse
        + qw.success_rate
        + qw.p50_latency_inverse
        + qw.cost_inverse;
    if qw_sum <= 0.0 {
        anyhow::bail!("quality_weights must sum to a positive value");
    }
    println!(
        "{} quality_weights present (sum={:.2})",
        "✓".green(),
        qw_sum
    );

    if config.safety.max_cost_usd_per_request <= 0.0 {
        anyhow::bail!("safety.max_cost_usd_per_request must be > 0.0");
    }

    // Task 14: premium_alias ids live only in model-defaults.v1.yaml (no second
    // copy here or in model-pins to drift), so check the loaded aliases.
    if !config.premium_alias.is_empty() {
        anyhow::bail!(
            "model-routing.v1.yaml must not define premium_alias ids; they live in model-defaults.v1.yaml"
        );
    }

    // 1. Validate model-pins.v1.yaml: retired_ids, retired_migrations, non-retired targets.
    let pins_path = root.join("contracts/orchestration/model-pins.v1.yaml");
    if !pins_path.exists() {
        anyhow::bail!("Missing model-pins.v1.yaml at {}", pins_path.display());
    }
    let pins_src =
        std::fs::read_to_string(&pins_path).context("Failed to read model-pins.v1.yaml")?;
    let pins: vox_config::ModelPinsConfig =
        serde_yaml::from_str(&pins_src).context("Failed to parse model-pins.v1.yaml")?;
    if pins.retired_ids.is_empty() {
        anyhow::bail!("model-pins.v1.yaml retired_ids must not be empty");
    }
    if pins.retired_migrations.is_empty() {
        anyhow::bail!("model-pins.v1.yaml retired_migrations must not be empty");
    }

    let retired_exact: HashSet<&str> = pins.retired_ids.iter().map(String::as_str).collect();
    for (retired_slug, replacement) in &pins.retired_migrations {
        let rep = replacement.trim();
        if rep.is_empty() {
            anyhow::bail!(
                "model-pins.v1.yaml retired_migrations[{retired_slug}] has an empty target"
            );
        }
        if retired_exact.contains(rep) || is_retired_against_pins(rep, &pins) {
            anyhow::bail!(
                "model-pins.v1.yaml retired_migrations[{retired_slug}] -> {rep} targets a retired model id"
            );
        }
    }
    for retired_id in &pins.retired_ids {
        if !has_migration_against_pins(retired_id, &pins) {
            anyhow::bail!(
                "model-pins.v1.yaml retired_ids entry '{retired_id}' has no migration target in retired_migrations"
            );
        }
    }
    println!(
        "{} model-pins.v1.yaml retired_ids ({}) & retired_migrations ({}) are cycle-free",
        "✓".green(),
        pins.retired_ids.len(),
        pins.retired_migrations.len()
    );

    // 2. Validate model-defaults.v1.yaml: zero retired slugs across all `defaults` role entries.
    let defaults_path = root.join("contracts/orchestration/model-defaults.v1.yaml");
    if !defaults_path.exists() {
        anyhow::bail!(
            "Missing model-defaults.v1.yaml at {}",
            defaults_path.display()
        );
    }
    let defaults_src =
        std::fs::read_to_string(&defaults_path).context("Failed to read model-defaults.v1.yaml")?;
    let defaults_doc: serde_yaml::Value =
        serde_yaml::from_str(&defaults_src).context("Failed to parse model-defaults.v1.yaml")?;
    let defaults_seq = defaults_doc
        .get("defaults")
        .and_then(serde_yaml::Value::as_sequence)
        .ok_or_else(|| anyhow::anyhow!("model-defaults.v1.yaml missing 'defaults' sequence"))?;
    if defaults_seq.is_empty() {
        anyhow::bail!("model-defaults.v1.yaml 'defaults' sequence must not be empty");
    }
    let mut saw_free_floor = false;
    for item in defaults_seq {
        let role_name = item
            .get("role")
            .and_then(serde_yaml::Value::as_str)
            .unwrap_or("<unnamed-role>");
        if let Some(slug) = item.get("model").and_then(serde_yaml::Value::as_str)
            && is_retired_against_pins(slug, &pins)
        {
            anyhow::bail!(
                "model-defaults.v1.yaml role '{role_name}' references retired model '{slug}'"
            );
        }
        if let Some(seq) = item.get("models").and_then(serde_yaml::Value::as_sequence) {
            if role_name == "free_floor" {
                if seq.is_empty() {
                    anyhow::bail!("model-defaults.v1.yaml free_floor must not be empty");
                }
                saw_free_floor = true;
            }
            for elem in seq {
                if let Some(slug) = elem.as_str()
                    && is_retired_against_pins(slug, &pins)
                {
                    anyhow::bail!(
                        "model-defaults.v1.yaml role '{role_name}' sequence references retired model '{slug}'"
                    );
                }
            }
        }
    }
    if !saw_free_floor {
        anyhow::bail!("model-defaults.v1.yaml missing non-empty 'free_floor' role entry");
    }

    for (idx, rule) in config.family_continuities.iter().enumerate() {
        let vendor = rule.vendor.trim();
        let target_fam = rule.target_family_name.trim();
        if vendor.is_empty() || target_fam.is_empty() || rule.match_tokens.is_empty() {
            anyhow::bail!(
                "model-routing.v1.yaml family_continuities[{idx}] must declare non-empty vendor, match_tokens, and target_family_name"
            );
        }
        if rule.match_tokens.iter().any(|t| t.trim().is_empty()) {
            anyhow::bail!(
                "model-routing.v1.yaml family_continuities[{idx}] contains an empty match_tokens entry"
            );
        }
        let target_slug = format!("{vendor}/{target_fam}");
        if retired_exact.contains(target_slug.as_str())
            || is_retired_against_pins(&target_slug, &pins)
        {
            anyhow::bail!(
                "model-routing.v1.yaml family_continuities[{idx}] targets retired family '{target_slug}'"
            );
        }
    }
    println!(
        "{} model-defaults.v1.yaml contains zero retired model ids",
        "✓".green()
    );

    // 3. Validate model-catalog.bootstrap.v1.json: zero retired models, preserves x-vox-version.
    let catalog_path = root.join("contracts/orchestration/model-catalog.bootstrap.v1.json");
    if !catalog_path.exists() {
        anyhow::bail!(
            "Missing model-catalog.bootstrap.v1.json at {}",
            catalog_path.display()
        );
    }
    let catalog_src = std::fs::read_to_string(&catalog_path)
        .context("Failed to read model-catalog.bootstrap.v1.json")?;
    let catalog_entries: Vec<serde_json::Value> = serde_json::from_str(&catalog_src)
        .context("Failed to parse model-catalog.bootstrap.v1.json")?;
    if catalog_entries.is_empty() {
        anyhow::bail!("model-catalog.bootstrap.v1.json must not be empty");
    }
    if catalog_entries[0].get("x-vox-version").is_none() {
        anyhow::bail!("model-catalog.bootstrap.v1.json entry 0 missing 'x-vox-version'");
    }
    for (idx, entry) in catalog_entries.iter().enumerate() {
        for field in ["id", "canonical_slug"] {
            if let Some(slug) = entry.get(field).and_then(serde_json::Value::as_str)
                && is_retired_against_pins(slug, &pins)
            {
                anyhow::bail!(
                    "model-catalog.bootstrap.v1.json entry {idx} field '{field}' references retired model '{slug}'"
                );
            }
        }
    }
    println!(
        "{} model-catalog.bootstrap.v1.json ({} entries) contains zero retired model ids",
        "✓".green(),
        catalog_entries.len()
    );

    // 4. Runtime wiring guards: scorer, ranker, and selector must preserve metrics-driven
    // latest-endpoint promotion and retired-ID exclusion.
    let scoring_rs = root.join("crates/vox-orchestrator/src/models/scoring.rs");
    let scoring_src = std::fs::read_to_string(&scoring_rs).with_context(|| {
        format!(
            "Failed to read {} for SSOT wiring guard",
            scoring_rs.display()
        )
    })?;
    if !scoring_src.contains("scoreboard_feedback_boost")
        || !scoring_src.contains("quality_weights")
    {
        anyhow::bail!(
            "scoring.rs missing quality_weights/scoreboard_feedback_boost wiring (SSOT drift)"
        );
    }

    let ranking_rs = root.join("crates/vox-orchestrator/src/models/ranking.rs");
    let ranking_src = std::fs::read_to_string(&ranking_rs).with_context(|| {
        format!(
            "Failed to read {} for SSOT wiring guard",
            ranking_rs.display()
        )
    })?;
    if !ranking_src.contains("FamilyLeaderSet")
        || !ranking_src.contains("endpoint_health_for_spec")
        || !ranking_src.contains("latest_endpoint_metrics_bonus")
    {
        anyhow::bail!(
            "ranking.rs missing FamilyLeaderSet/endpoint_health_for_spec/latest_endpoint_metrics_bonus wiring (SSOT drift)"
        );
    }

    let select_rs = root.join("crates/vox-orchestrator/src/models/select.rs");
    let select_src = std::fs::read_to_string(&select_rs).with_context(|| {
        format!(
            "Failed to read {} for SSOT wiring guard",
            select_rs.display()
        )
    })?;
    if !select_src.contains("endpoint_health_for_spec")
        || !select_src.contains("is_retired_model_id")
    {
        anyhow::bail!(
            "select.rs missing endpoint_health_for_spec/is_retired_model_id wiring (SSOT drift)"
        );
    }
    println!(
        "{} orchestrator scoring, ranking & selection reference metrics-driven latest-endpoint guards",
        "✓".green()
    );

    println!("{} Model routing contract is valid.", "PASS".green().bold());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn seed_temp_contract_root() -> tempfile::TempDir {
        let src_root = repo_root();
        let tmp = tempfile::tempdir().expect("tempdir");
        for rel in [
            "contracts/orchestration/model-routing.v1.yaml",
            "contracts/orchestration/model-pins.v1.yaml",
            "contracts/orchestration/model-defaults.v1.yaml",
            "contracts/orchestration/model-catalog.bootstrap.v1.json",
            "crates/vox-orchestrator/src/models/scoring.rs",
            "crates/vox-orchestrator/src/models/ranking.rs",
            "crates/vox-orchestrator/src/models/select.rs",
        ] {
            let dest = tmp.path().join(rel);
            std::fs::create_dir_all(dest.parent().expect("parent")).expect("mkdir");
            std::fs::copy(src_root.join(rel), &dest).expect("copy fixture");
        }
        tmp
    }

    #[test]
    fn model_routing_check_passes_on_repo_contract() {
        run(&repo_root()).expect("model routing SSOT check should pass");
    }

    #[test]
    fn model_routing_check_rejects_retired_slug_in_model_defaults() {
        let tmp = seed_temp_contract_root();
        let defaults_path = tmp
            .path()
            .join("contracts/orchestration/model-defaults.v1.yaml");
        let mutated = std::fs::read_to_string(&defaults_path)
            .expect("read defaults")
            .replacen(
                "defaults:\n",
                "defaults:\n  - role: legacy_bad_role\n    model: \"google/gemini-4-argon\"\n    rationale: \"test\"\n    verified_on: \"2026-12-09\"\n",
                1,
            );
        std::fs::write(&defaults_path, mutated).expect("write mutated defaults");

        let err = run(tmp.path()).expect_err("retired role slug must fail CI guard");
        assert!(
            err.to_string().contains("legacy_bad_role")
                && err.to_string().contains("gemini-4-argon"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn model_routing_check_rejects_retired_slug_in_bootstrap_catalog() {
        let tmp = seed_temp_contract_root();
        let catalog_path = tmp
            .path()
            .join("contracts/orchestration/model-catalog.bootstrap.v1.json");
        let mut entries: Vec<serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(&catalog_path).expect("read catalog"))
                .expect("parse catalog");
        entries[0]["id"] = serde_json::Value::String("google/gemini-2.0-flash-lite".to_string());
        std::fs::write(
            &catalog_path,
            serde_json::to_string_pretty(&entries).expect("serialize"),
        )
        .expect("write catalog");

        let err = run(tmp.path()).expect_err("retired bootstrap catalog slug must fail CI guard");
        assert!(
            err.to_string().contains("gemini-2.0-flash-lite"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn model_routing_check_rejects_retired_migration_target() {
        let tmp = seed_temp_contract_root();
        let pins_path = tmp
            .path()
            .join("contracts/orchestration/model-pins.v1.yaml");
        let mutated = std::fs::read_to_string(&pins_path)
            .expect("read pins")
            .replacen(
                "retired_migrations:\n",
                "retired_migrations:\n  synth/old-retired: google/gemini-2.5-pro\n",
                1,
            );
        std::fs::write(&pins_path, mutated).expect("write pins");

        let err = run(tmp.path()).expect_err("retired migration target must fail CI guard");
        assert!(
            err.to_string().contains("targets a retired model id"),
            "unexpected error: {err}"
        );
    }
}
