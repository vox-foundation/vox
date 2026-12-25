//! `vox l10n {status, sync}` CLI surface backed strictly by `vox_actor_runtime::llm::llm_chat`.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use anyhow::{Context, bail};
use clap::Subcommand;
use serde::Serialize;
use tempfile::NamedTempFile;
use vox_actor_runtime::llm::{LlmChatMessage, LlmConfig, llm_chat};

use crate::l10n_engine::check::NAMESPACES;
use crate::l10n_engine::delta::{
    DeltaItem, DeltaPlan, TranslationBackend, build_catalog_delta, enforce_token_budget,
    estimate_tokens_pair, execute_delta_concurrent,
};
use crate::l10n_engine::hash::{
    compute_glossary_hash, compute_source_hash, compute_target_hash, is_entry_fresh,
};
use crate::l10n_engine::markdown_blocks::{
    BlockKind, clean_frontmatter_value, parse_markdown_blocks, reassemble_markdown,
};
use crate::l10n_engine::types::{
    DocsTierAV1, GlossaryV1, LockfileV1, load_glossary, load_locale_registry, load_lockfile,
    lock_entry_key, normalize_locale, save_lockfile, validate_tier_a_page,
};

/// Subcommands under `vox l10n`.
#[derive(Subcommand, Debug, Clone)]
pub enum L10nCmd {
    /// Report per-namespace and per-locale key coverage and lockfile freshness.
    Status,
    /// Delta-translate stale or missing keys/blocks through `vox_actor_runtime::llm`.
    Sync {
        /// Surface scope: `cli`, `compiler`, `lsp`, `rust`, `axis`, `vuv`, `docs_ui`, `ui`, `docs`, `all`.
        #[arg(long, default_value = "all")]
        surface: String,
        /// Comma-separated target locales (defaults to all 7 non-English Tier-1 locales).
        #[arg(long)]
        locales: Option<String>,
        /// Print exact delta counts and token estimate without calling any LLM.
        #[arg(long)]
        dry_run: bool,
        /// Hard ceiling on estimated total tokens; aborts before the first LLM call.
        #[arg(long)]
        max_tokens: Option<usize>,
        /// Optional provider override (defaults to `openrouter` or local `omlx`).
        #[arg(long)]
        provider: Option<String>,
        /// Optional model override.
        #[arg(long)]
        model: Option<String>,
        /// Maximum concurrent LLM requests.
        #[arg(long, default_value_t = 24)]
        concurrency: usize,
    },
}

#[derive(Debug, Serialize)]
struct StatusRow {
    namespace: String,
    locale: String,
    total_keys: usize,
    present_keys: usize,
    fresh_keys: usize,
    stale_or_missing: usize,
}

#[derive(Debug, Serialize)]
struct DryRunReport {
    dry_run: bool,
    surface: String,
    locales: Vec<String>,
    delta_items: usize,
    skipped_fresh: usize,
    estimated_tokens: usize,
}

fn load_raw_json(path: &Path) -> anyhow::Result<BTreeMap<String, String>> {
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let raw = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))
}

fn load_flat_json(path: &Path) -> anyhow::Result<BTreeMap<String, String>> {
    Ok(load_raw_json(path)?
        .into_iter()
        .filter(|(k, _)| !k.starts_with('$'))
        .collect())
}

fn write_atomic_text(path: &Path, content: &str) -> anyhow::Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("path has no parent: {}", path.display()))?;
    std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    let mut tmp = NamedTempFile::new_in(parent).context("create temp file")?;
    tmp.write_all(content.as_bytes()).context("write temp")?;
    tmp.as_file().sync_all().context("sync temp")?;
    tmp.persist(path)
        .map_err(|e| e.error)
        .with_context(|| format!("persist {}", path.display()))?;
    Ok(())
}

fn build_system_prompt(glossary: &GlossaryV1, target_locale: &str) -> String {
    let mut out = format!(
        "Translate developer-facing Vox documentation/UI text accurately into locale `{target_locale}`. \
Return ONLY the translated text with no commentary or wrapping quotes. \
Preserve every {{placeholder}}, ICU plural/select block, inline backtick span, CLI flag (--...), and error code (E0xxx) verbatim. \
Never translate these Do-Not-Translate terms: {}.",
        glossary.dnt_terms.join(", ")
    );
    if let Some(pins) = glossary.locale_term_pins.get(target_locale) {
        if !pins.is_empty() {
            let pairs: Vec<String> = pins.iter().map(|(k, v)| format!("{k}={v}")).collect();
            out.push_str(" Preferred technical terms: ");
            out.push_str(&pairs.join(", "));
            out.push('.');
        }
    }
    out
}

struct VoxRuntimeTranslator {
    config: LlmConfig,
}

impl TranslationBackend for VoxRuntimeTranslator {
    fn translate_one<'a>(
        &'a self,
        item: &'a DeltaItem,
        system_prompt: &'a str,
        retry_feedback: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<String>> + Send + 'a>> {
        let mut messages = vec![
            LlmChatMessage {
                role: "system".to_string(),
                content: system_prompt.to_string(),
                ..Default::default()
            },
            LlmChatMessage {
                role: "user".to_string(),
                content: item.source_text.clone(),
                ..Default::default()
            },
        ];
        if let Some(fb) = retry_feedback {
            messages.push(LlmChatMessage {
                role: "user".to_string(),
                content: fb.to_string(),
                ..Default::default()
            });
        }
        let cfg = self.config.clone();
        Box::pin(async move {
            let opts = vox_actor_runtime::ActivityOptions::default();
            match llm_chat(&opts, messages, cfg).await {
                vox_actor_runtime::ActivityResult::Ok(Ok(resp)) => {
                    Ok(resp.content.trim().to_string())
                }
                vox_actor_runtime::ActivityResult::Ok(Err(e)) => bail!("llm_chat error: {e}"),
                vox_actor_runtime::ActivityResult::Failed(e) => bail!("llm_chat failed: {e}"),
                vox_actor_runtime::ActivityResult::Cancelled => bail!("llm_chat cancelled"),
            }
        })
    }
}

fn resolve_namespaces(surface: &str) -> anyhow::Result<(Vec<&'static str>, bool)> {
    match surface {
        "cli" => Ok((vec!["cli"], false)),
        "compiler" => Ok((vec!["compiler"], false)),
        "lsp" => Ok((vec!["lsp"], false)),
        "rust" => Ok((vec!["cli", "compiler", "lsp"], false)),
        "axis" => Ok((vec!["axis"], false)),
        "vuv" => Ok((vec!["vuv"], false)),
        "docs_ui" => Ok((vec!["docs_ui"], false)),
        "ui" => Ok((vec!["axis", "vuv", "docs_ui"], false)),
        "docs" => Ok((vec![], true)),
        "all" => Ok((NAMESPACES.to_vec(), true)),
        other => bail!("unknown --surface `{other}`"),
    }
}

fn resolve_target_locales(
    registry: &crate::l10n_engine::types::LocaleRegistryV1,
    locales_arg: Option<&str>,
) -> anyhow::Result<Vec<String>> {
    let Some(raw) = locales_arg else {
        return Ok(registry
            .locales
            .iter()
            .filter(|l| l.code != "en")
            .map(|l| l.code.clone())
            .collect());
    };
    let mut out = Vec::new();
    for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let Some(norm) = normalize_locale(registry, part) else {
            bail!("unknown locale `{part}` in --locales");
        };
        if norm != "en" && !out.contains(&norm) {
            out.push(norm);
        }
    }
    Ok(out)
}

fn resolve_llm_config(provider: Option<&str>, model: Option<&str>) -> LlmConfig {
    let resolved_model = model
        .unwrap_or(vox_config::model_defaults::CLASSIFIER_FALLBACK)
        .to_string();
    let mut cfg = match provider.unwrap_or("openrouter") {
        "openrouter" | "" => LlmConfig::openrouter(resolved_model),
        "ollama" => LlmConfig::ollama(resolved_model),
        "openai" => LlmConfig::openai(resolved_model),
        other => LlmConfig::direct(other.to_string(), resolved_model),
    };
    cfg.temperature = Some(0.1);
    cfg.max_tokens = Some(2048);
    cfg
}

fn load_docs_tier_a(repo_root: &Path) -> anyhow::Result<Option<DocsTierAV1>> {
    let path = repo_root.join("contracts/l10n/docs-tier-a.v1.yaml");
    if !path.is_file() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let parsed: DocsTierAV1 =
        serde_yaml::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
    for page in &parsed.pages {
        if let Err(reason) = validate_tier_a_page(repo_root, page, &parsed.forbidden_prefixes) {
            bail!("docs-tier-a.v1.yaml: {reason}");
        }
    }
    Ok(Some(parsed))
}

fn plan_docs_delta(
    repo_root: &Path,
    tier_a: &DocsTierAV1,
    target_locales: &[String],
    glossary: &GlossaryV1,
    lockfile: &LockfileV1,
    slug_map: &BTreeMap<String, String>,
) -> anyhow::Result<DeltaPlan> {
    let mut plan = DeltaPlan::default();
    for rel_path in &tier_a.pages {
        let src_file = repo_root.join("docs/src").join(rel_path);
        if !src_file.is_file() {
            bail!("missing Tier-A source doc {}", src_file.display());
        }
        let content = std::fs::read_to_string(&src_file)
            .with_context(|| format!("read {}", src_file.display()))?;
        let blocks = parse_markdown_blocks(rel_path, &content);
        for locale in target_locales {
            let Some(slug) = slug_map.get(locale) else {
                continue;
            };
            let existing_target = repo_root.join("docs/i18n").join(slug).join(rel_path);
            let existing_blocks = if existing_target.is_file() {
                let raw_t = std::fs::read_to_string(&existing_target).unwrap_or_default();
                parse_markdown_blocks(rel_path, &raw_t)
            } else {
                Vec::new()
            };
            let existing_by_id: BTreeMap<String, String> =
                existing_blocks.into_iter().map(|b| (b.id, b.raw)).collect();
            let glossary_hash = compute_glossary_hash(glossary, locale);
            let sys_prompt = build_system_prompt(glossary, locale);

            for block in &blocks {
                if !block.translatable {
                    continue;
                }
                let src_hash = compute_source_hash(&block.raw);
                let lkey = lock_entry_key("docs", &block.id, locale);
                if let Some(existing_raw) = existing_by_id.get(&block.id) {
                    let trimmed = existing_raw.trim();
                    let entry = lockfile.entries.get(&lkey);
                    let tgt_hash = compute_target_hash(trimmed);
                    let fm_fresh = match &block.kind {
                        BlockKind::FrontmatterTranslatable { key } => {
                            let val = clean_frontmatter_value(key, trimmed);
                            let val_hash = compute_target_hash(&val);
                            !val.is_empty()
                                && (is_entry_fresh(entry, &src_hash, &glossary_hash, &val_hash)
                                    || is_entry_fresh(entry, &src_hash, &glossary_hash, &tgt_hash)
                                    || entry.is_some_and(|e| {
                                        (e.status == "synced" || e.status == "manual_override")
                                            && e.source_hash == src_hash
                                            && e.glossary_hash == glossary_hash
                                    }))
                        }
                        _ => false,
                    };
                    if fm_fresh || is_entry_fresh(entry, &src_hash, &glossary_hash, &tgt_hash) {
                        plan.skipped_fresh += 1;
                        continue;
                    }
                }
                let (est_input_tokens, est_output_tokens) =
                    estimate_tokens_pair(&block.raw, &sys_prompt, locale);
                plan.total_est_tokens += est_input_tokens + est_output_tokens;
                plan.items.push(DeltaItem {
                    namespace: "docs".to_string(),
                    key_or_block_id: block.id.clone(),
                    locale: locale.clone(),
                    source_text: block.raw.clone(),
                    source_hash: src_hash,
                    glossary_hash: glossary_hash.clone(),
                    est_input_tokens,
                    est_output_tokens,
                });
            }
        }
    }
    Ok(plan)
}

/// Dispatch `vox l10n` subcommands.
pub async fn run(cmd: L10nCmd, global_json: bool) -> anyhow::Result<()> {
    let repo_root = PathBuf::from(std::env::current_dir()?);
    match cmd {
        L10nCmd::Status => run_status(&repo_root, global_json),
        L10nCmd::Sync {
            surface,
            locales,
            dry_run,
            max_tokens,
            provider,
            model,
            concurrency,
        } => {
            run_sync(
                &repo_root,
                &surface,
                locales.as_deref(),
                dry_run,
                max_tokens,
                provider.as_deref(),
                model.as_deref(),
                concurrency,
                global_json,
            )
            .await
        }
    }
}

fn run_status(repo_root: &Path, json: bool) -> anyhow::Result<()> {
    let registry = load_locale_registry(repo_root)?;
    let glossary = load_glossary(repo_root)?;
    let lockfile = load_lockfile(repo_root)?;
    let mut rows = Vec::new();
    for ns in NAMESPACES {
        let en_map = load_flat_json(
            &repo_root
                .join("contracts/l10n/messages")
                .join(ns)
                .join("en.json"),
        )?;
        for entry in registry.locales.iter().filter(|l| l.code != "en") {
            let tgt_map = load_flat_json(
                &repo_root
                    .join("contracts/l10n/messages")
                    .join(ns)
                    .join(format!("{}.json", entry.code)),
            )?;
            let glossary_hash = compute_glossary_hash(&glossary, &entry.code);
            let mut present = 0usize;
            let mut fresh = 0usize;
            for (k, src) in &en_map {
                if let Some(tgt) = tgt_map.get(k) {
                    present += 1;
                    let lkey = lock_entry_key(ns, k, &entry.code);
                    if is_entry_fresh(
                        lockfile.entries.get(&lkey),
                        &compute_source_hash(src),
                        &glossary_hash,
                        &compute_target_hash(tgt),
                    ) {
                        fresh += 1;
                    }
                }
            }
            rows.push(StatusRow {
                namespace: (*ns).to_string(),
                locale: entry.code.clone(),
                total_keys: en_map.len(),
                present_keys: present,
                fresh_keys: fresh,
                stale_or_missing: en_map.len().saturating_sub(fresh),
            });
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&rows)?);
    } else {
        for r in &rows {
            println!(
                "{:<10} {:<8} fresh={}/{} present={} stale={}",
                r.namespace,
                r.locale,
                r.fresh_keys,
                r.total_keys,
                r.present_keys,
                r.stale_or_missing
            );
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_sync(
    repo_root: &Path,
    surface: &str,
    locales_arg: Option<&str>,
    dry_run: bool,
    max_tokens: Option<usize>,
    provider: Option<&str>,
    model: Option<&str>,
    concurrency: usize,
    json: bool,
) -> anyhow::Result<()> {
    let registry = load_locale_registry(repo_root)?;
    let glossary = load_glossary(repo_root)?;
    let mut lockfile = load_lockfile(repo_root)?;
    let target_locales = resolve_target_locales(&registry, locales_arg)?;
    let slug_map: BTreeMap<String, String> = registry
        .locales
        .iter()
        .map(|l| (l.code.clone(), l.starlight_slug.clone()))
        .collect();
    let (namespaces, include_docs) = resolve_namespaces(surface)?;

    let mut combined = DeltaPlan::default();
    let mut target_maps_cache: BTreeMap<(String, String), BTreeMap<String, String>> =
        BTreeMap::new();

    for ns in &namespaces {
        let src_map = load_flat_json(
            &repo_root
                .join("contracts/l10n/messages")
                .join(ns)
                .join("en.json"),
        )?;
        let mut tgt_maps = BTreeMap::new();
        for loc in &target_locales {
            let raw_map = load_raw_json(
                &repo_root
                    .join("contracts/l10n/messages")
                    .join(ns)
                    .join(format!("{loc}.json")),
            )?;
            let flat_map: BTreeMap<String, String> = raw_map
                .iter()
                .filter(|(k, _)| !k.starts_with('$'))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            target_maps_cache.insert(((*ns).to_string(), loc.clone()), raw_map);
            tgt_maps.insert(loc.clone(), flat_map);
        }
        let sys_prompt = target_locales
            .first()
            .map(|l| build_system_prompt(&glossary, l))
            .unwrap_or_else(|| build_system_prompt(&glossary, "en"));
        let ns_plan = build_catalog_delta(
            ns,
            &src_map,
            &tgt_maps,
            &target_locales,
            &glossary,
            &lockfile,
            &sys_prompt,
        );
        combined.skipped_fresh += ns_plan.skipped_fresh;
        combined.total_est_tokens += ns_plan.total_est_tokens;
        combined.items.extend(ns_plan.items);
    }

    let docs_tier_a = if include_docs {
        load_docs_tier_a(repo_root)?
    } else {
        None
    };
    if let Some(ref tier_a) = docs_tier_a {
        let docs_plan = plan_docs_delta(
            repo_root,
            tier_a,
            &target_locales,
            &glossary,
            &lockfile,
            &slug_map,
        )?;
        combined.skipped_fresh += docs_plan.skipped_fresh;
        combined.total_est_tokens += docs_plan.total_est_tokens;
        combined.items.extend(docs_plan.items);
    }

    if dry_run {
        let report = DryRunReport {
            dry_run: true,
            surface: surface.to_string(),
            locales: target_locales,
            delta_items: combined.items.len(),
            skipped_fresh: combined.skipped_fresh,
            estimated_tokens: combined.total_est_tokens,
        };
        if json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            println!(
                "l10n sync --dry-run ({}): delta_items={} skipped_fresh={} estimated_tokens={}",
                report.surface, report.delta_items, report.skipped_fresh, report.estimated_tokens
            );
        }
        return Ok(());
    }

    enforce_token_budget(&combined, max_tokens)?;
    if combined.items.is_empty() {
        if json {
            let report = DryRunReport {
                dry_run: false,
                surface: surface.to_string(),
                locales: target_locales,
                delta_items: 0,
                skipped_fresh: combined.skipped_fresh,
                estimated_tokens: 0,
            };
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            println!("l10n sync: 0 delta items (already up to date)");
        }
        return Ok(());
    }

    let translator = Arc::new(VoxRuntimeTranslator {
        config: resolve_llm_config(provider, model),
    });
    let mut system_prompts = BTreeMap::new();
    for loc in &target_locales {
        system_prompts.insert(loc.clone(), build_system_prompt(&glossary, loc));
    }
    let outcome = execute_delta_concurrent(
        &combined,
        Arc::new(glossary.clone()),
        Arc::new(system_prompts),
        translator,
        concurrency,
    )
    .await;

    let mut doc_updates: BTreeMap<(String, String), BTreeMap<String, String>> = BTreeMap::new();
    let mut dirty_catalogs: BTreeSet<(String, String)> = BTreeSet::new();
    for (item, translated, entry) in outcome.translations {
        let lkey = lock_entry_key(&item.namespace, &item.key_or_block_id, &item.locale);
        lockfile.entries.insert(lkey, entry);
        if item.namespace == "docs" {
            let rel_path = item
                .key_or_block_id
                .rsplit_once("::")
                .map(|(p, _)| p)
                .unwrap_or(&item.key_or_block_id)
                .to_string();
            doc_updates
                .entry((rel_path, item.locale.clone()))
                .or_default()
                .insert(item.key_or_block_id.clone(), translated);
        } else {
            let k = (item.namespace.clone(), item.locale.clone());
            dirty_catalogs.insert(k.clone());
            target_maps_cache
                .entry(k)
                .or_default()
                .insert(item.key_or_block_id.clone(), translated);
        }
    }

    for (ns, loc) in &dirty_catalogs {
        let Some(map) = target_maps_cache.get(&(ns.clone(), loc.clone())) else {
            continue;
        };
        if map.is_empty() {
            continue;
        }
        let path = repo_root
            .join("contracts/l10n/messages")
            .join(ns)
            .join(format!("{loc}.json"));
        let mut serialized = serde_json::to_string_pretty(map)?;
        serialized.push('\n');
        write_atomic_text(&path, &serialized)?;
    }

    for ((rel_path, loc), mut block_map) in doc_updates {
        let Some(slug) = slug_map.get(&loc) else {
            continue;
        };
        let dest = repo_root.join("docs/i18n").join(slug).join(&rel_path);
        // Preserve already-translated fresh blocks during incremental single-block syncs.
        if dest.is_file() {
            let existing_raw = std::fs::read_to_string(&dest)
                .with_context(|| format!("read existing {}", dest.display()))?;
            for eb in parse_markdown_blocks(&rel_path, &existing_raw) {
                if eb.translatable {
                    block_map.entry(eb.id).or_insert(eb.raw);
                }
            }
        }
        let src_path = repo_root.join("docs/src").join(&rel_path);
        let src_raw = std::fs::read_to_string(&src_path)?;
        let blocks = parse_markdown_blocks(&rel_path, &src_raw);
        let rebuilt = reassemble_markdown(&blocks, &block_map, repo_root, &rel_path, Some(slug));
        write_atomic_text(&dest, &rebuilt)?;
    }

    save_lockfile(repo_root, &lockfile)?;

    if !outcome.failed.is_empty() {
        let summary: Vec<String> = outcome
            .failed
            .iter()
            .map(|(i, e)| format!("{}::{}::{}: {e}", i.namespace, i.key_or_block_id, i.locale))
            .collect();
        bail!(
            "l10n sync finished with {} failed item(s): {}",
            summary.len(),
            summary.join(" | ")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_namespaces_maps_expected_scopes() {
        assert_eq!(
            resolve_namespaces("rust").expect("rust").0,
            vec!["cli", "compiler", "lsp"]
        );
        assert_eq!(
            resolve_namespaces("ui").expect("ui").0,
            vec!["axis", "vuv", "docs_ui"]
        );
        assert!(resolve_namespaces("docs").expect("docs").1);
        assert!(resolve_namespaces("bogus").is_err());
    }

    #[test]
    fn dry_run_report_serializes_cleanly() {
        let report = DryRunReport {
            dry_run: true,
            surface: "rust".into(),
            locales: vec!["ja".into()],
            delta_items: 0,
            skipped_fresh: 5,
            estimated_tokens: 0,
        };
        let json = serde_json::to_string(&report).expect("json");
        assert!(json.contains("\"delta_items\":0"));
        assert!(json.contains("\"estimated_tokens\":0"));
    }
}
