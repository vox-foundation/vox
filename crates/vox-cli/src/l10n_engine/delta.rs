//! Lockfile delta planning, CJK-aware token estimation, budget guard, and retry executor.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use anyhow::bail;

use crate::l10n_engine::hash::{
    compute_glossary_hash, compute_source_hash, compute_target_hash, is_entry_fresh,
};
use crate::l10n_engine::types::{GlossaryV1, LockEntry, LockfileV1, lock_entry_key};
use crate::l10n_engine::validator::validate_translation;

/// One stale or missing `(namespace, key_or_block_id, locale)` translation unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaItem {
    pub namespace: String,
    pub key_or_block_id: String,
    pub locale: String,
    pub source_text: String,
    pub source_hash: String,
    pub glossary_hash: String,
    pub est_input_tokens: usize,
    pub est_output_tokens: usize,
}

/// Planned delta batch and pre-flight token estimate.
#[derive(Debug, Clone, Default)]
pub struct DeltaPlan {
    pub items: Vec<DeltaItem>,
    pub skipped_fresh: usize,
    pub total_est_tokens: usize,
}

/// Deterministic conservative token estimate accounting for system prompt and CJK density.
pub fn estimate_tokens_pair(
    text: &str,
    system_prompt: &str,
    target_locale: &str,
) -> (usize, usize) {
    let input_chars = text.chars().count() + system_prompt.chars().count();
    let est_in = (input_chars / 3).max(1) + 16;
    let out_chars = text.chars().count().max(1);
    let est_out = match target_locale {
        "zh-Hans" | "ja" | "ko" => ((out_chars as f64) / 1.2).ceil() as usize + 8,
        _ => ((out_chars as f64) / 2.5).ceil() as usize + 8,
    };
    (est_in, est_out)
}

/// Build a delta plan across `source_map` × `target_locales`, skipping only fresh verified entries.
pub fn build_catalog_delta(
    namespace: &str,
    source_map: &BTreeMap<String, String>,
    target_maps: &BTreeMap<String, BTreeMap<String, String>>,
    target_locales: &[String],
    glossary: &GlossaryV1,
    lockfile: &LockfileV1,
    system_prompt: &str,
) -> DeltaPlan {
    let mut plan = DeltaPlan::default();
    let mut seen_locales = std::collections::BTreeSet::new();
    for locale in target_locales {
        if locale == "en" || !seen_locales.insert(locale.as_str()) {
            continue;
        }
        let glossary_hash = compute_glossary_hash(glossary, locale);
        let tgt_map = target_maps.get(locale);
        for (key, source_text) in source_map {
            if key.starts_with('$') {
                continue;
            }
            let source_hash = compute_source_hash(source_text);
            let lkey = lock_entry_key(namespace, key, locale);
            if let Some(existing_target) = tgt_map.and_then(|m| m.get(key)) {
                let target_hash = compute_target_hash(existing_target);
                if is_entry_fresh(
                    lockfile.entries.get(&lkey),
                    &source_hash,
                    &glossary_hash,
                    &target_hash,
                ) {
                    plan.skipped_fresh += 1;
                    continue;
                }
            }
            let (est_input_tokens, est_output_tokens) =
                estimate_tokens_pair(source_text, system_prompt, locale);
            plan.total_est_tokens += est_input_tokens + est_output_tokens;
            plan.items.push(DeltaItem {
                namespace: namespace.to_string(),
                key_or_block_id: key.clone(),
                locale: locale.clone(),
                source_text: source_text.clone(),
                source_hash,
                glossary_hash: glossary_hash.clone(),
                est_input_tokens,
                est_output_tokens,
            });
        }
    }
    plan
}

/// Fail closed before any LLM call when `plan.total_est_tokens` exceeds `max_tokens`.
pub fn enforce_token_budget(plan: &DeltaPlan, max_tokens: Option<usize>) -> anyhow::Result<()> {
    if let Some(cap) = max_tokens {
        if plan.total_est_tokens > cap {
            bail!(
                "l10n token budget exceeded: estimated {} tokens > --max-tokens {cap} ({} delta items)",
                plan.total_est_tokens,
                plan.items.len()
            );
        }
    }
    Ok(())
}

/// Model-agnostic translation backend (boxed future; zero `async-trait` dependency).
pub trait TranslationBackend {
    fn translate_one<'a>(
        &'a self,
        item: &'a DeltaItem,
        system_prompt: &'a str,
        retry_feedback: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<String>> + Send + 'a>>;
}

/// Summary of executing a [`DeltaPlan`] with bounded validator retries.
#[derive(Debug, Clone, Default)]
pub struct ExecutionOutcome {
    pub translations: Vec<(DeltaItem, String, LockEntry)>,
    pub failed: Vec<(DeltaItem, String)>,
}

#[allow(clippy::result_large_err)]
async fn translate_item_with_retries<B: TranslationBackend + ?Sized>(
    item: &DeltaItem,
    glossary: &GlossaryV1,
    system_prompt: &str,
    backend: &B,
) -> Result<(DeltaItem, String, LockEntry), Box<(DeltaItem, String)>> {
    let mut feedback: Option<String> = None;
    let mut last_err = String::new();
    for _attempt in 0..3 {
        match backend
            .translate_one(item, system_prompt, feedback.as_deref())
            .await
        {
            Ok(candidate) => {
                let issues = validate_translation(&item.source_text, &candidate, glossary);
                if issues.is_empty() {
                    let entry = LockEntry {
                        source_hash: item.source_hash.clone(),
                        glossary_hash: item.glossary_hash.clone(),
                        target_hash: compute_target_hash(&candidate),
                        status: "synced".into(),
                    };
                    return Ok((item.clone(), candidate, entry));
                }
                let msg = issues
                    .iter()
                    .map(|i| format!("[{}] {}", i.code, i.message))
                    .collect::<Vec<_>>()
                    .join("; ");
                last_err = msg.clone();
                feedback = Some(format!(
                    "Previous translation failed validation: {msg}. Preserve every placeholder, CLI flag, error code, and DNT term verbatim."
                ));
            }
            Err(err) => {
                last_err = err.to_string();
                if last_err.contains("cancelled") {
                    break;
                }
                feedback = Some(format!("Retry after error: {last_err}"));
            }
        }
    }
    Err(Box::new((item.clone(), last_err)))
}

/// Execute every item with up to 2 corrective retries (3 total attempts); fail closed on invalid output.
pub async fn execute_delta_with_retries(
    plan: &DeltaPlan,
    glossary: &GlossaryV1,
    system_prompt: &str,
    backend: &dyn TranslationBackend,
) -> ExecutionOutcome {
    let mut outcome = ExecutionOutcome::default();
    for item in &plan.items {
        match translate_item_with_retries(item, glossary, system_prompt, backend).await {
            Ok(ok) => outcome.translations.push(ok),
            Err(err) => outcome.failed.push(*err),
        }
    }
    outcome
}

/// Execute delta items concurrently with per-locale system prompts and bounded semaphore width.
pub async fn execute_delta_concurrent<B>(
    plan: &DeltaPlan,
    glossary: std::sync::Arc<GlossaryV1>,
    system_prompts: std::sync::Arc<BTreeMap<String, String>>,
    backend: std::sync::Arc<B>,
    concurrency: usize,
) -> ExecutionOutcome
where
    B: TranslationBackend + Send + Sync + 'static,
{
    let permits = concurrency.clamp(1, 64);
    let mut set: tokio::task::JoinSet<
        Result<(DeltaItem, String, LockEntry), Box<(DeltaItem, String)>>,
    > = tokio::task::JoinSet::new();
    let mut outcome = ExecutionOutcome::default();
    for item in plan.items.iter().cloned() {
        while set.len() >= permits {
            if let Some(joined) = set.join_next().await {
                match joined {
                    Ok(Ok(ok)) => outcome.translations.push(ok),
                    Ok(Err(err)) => outcome.failed.push(*err),
                    Err(join_err) => {
                        let dummy = DeltaItem {
                            namespace: "unknown".into(),
                            key_or_block_id: "join_error".into(),
                            locale: "unknown".into(),
                            source_text: String::new(),
                            source_hash: String::new(),
                            glossary_hash: String::new(),
                            est_input_tokens: 0,
                            est_output_tokens: 0,
                        };
                        outcome
                            .failed
                            .push((dummy, format!("task join error: {join_err}")));
                    }
                }
            }
        }
        let glossary = glossary.clone();
        let system_prompts = system_prompts.clone();
        let backend = backend.clone();
        set.spawn(async move {
            let prompt = system_prompts
                .get(&item.locale)
                .map(String::as_str)
                .unwrap_or("");
            translate_item_with_retries(&item, &glossary, prompt, backend.as_ref()).await
        });
    }
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(ok)) => outcome.translations.push(ok),
            Ok(Err(err)) => outcome.failed.push(*err),
            Err(join_err) => {
                let dummy = DeltaItem {
                    namespace: "unknown".into(),
                    key_or_block_id: "join_error".into(),
                    locale: "unknown".into(),
                    source_text: String::new(),
                    source_hash: String::new(),
                    glossary_hash: String::new(),
                    est_input_tokens: 0,
                    est_output_tokens: 0,
                };
                outcome
                    .failed
                    .push((dummy, format!("task join error: {join_err}")));
            }
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockBackend {
        responses: Mutex<Vec<String>>,
    }

    impl TranslationBackend for MockBackend {
        fn translate_one<'a>(
            &'a self,
            _item: &'a DeltaItem,
            _system_prompt: &'a str,
            _retry_feedback: Option<&'a str>,
        ) -> Pin<Box<dyn Future<Output = anyhow::Result<String>> + Send + 'a>> {
            let next = self.responses.lock().expect("lock").remove(0);
            Box::pin(async move { Ok(next) })
        }
    }

    fn glossary() -> GlossaryV1 {
        GlossaryV1 {
            schema_version: "1.0.0".into(),
            dnt_terms: vec!["VoxAxis".into()],
            preserve_patterns: vec![],
            locale_term_pins: BTreeMap::new(),
        }
    }

    #[test]
    fn clean_lockfile_produces_zero_delta_and_zero_tokens() {
        let g = glossary();
        let mut src = BTreeMap::new();
        src.insert("k1".into(), "Open VoxAxis {name}".into());
        src.insert("$meta".into(), "ignored".into());
        let mut ja = BTreeMap::new();
        ja.insert("k1".into(), "VoxAxis {name} を開く".into());
        let mut target_maps = BTreeMap::new();
        target_maps.insert("ja".into(), ja);
        let mut entries = BTreeMap::new();
        entries.insert(
            lock_entry_key("axis", "k1", "ja"),
            LockEntry {
                source_hash: compute_source_hash("Open VoxAxis {name}"),
                glossary_hash: compute_glossary_hash(&g, "ja"),
                target_hash: compute_target_hash("VoxAxis {name} を開く"),
                status: "synced".into(),
            },
        );
        let lock = LockfileV1 {
            schema_version: "1.0.0".into(),
            hash_algorithm: "blake3".into(),
            entries,
        };
        let plan =
            build_catalog_delta("axis", &src, &target_maps, &["ja".into()], &g, &lock, "sys");
        assert_eq!(plan.items.len(), 0);
        assert_eq!(plan.skipped_fresh, 1);
        assert_eq!(plan.total_est_tokens, 0);
    }

    #[test]
    fn budget_guard_blocks_over_budget_plans() {
        let g = glossary();
        let mut src = BTreeMap::new();
        src.insert("k1".into(), "Open VoxAxis {name}".into());
        let plan = build_catalog_delta(
            "axis",
            &src,
            &BTreeMap::new(),
            &["ja".into()],
            &g,
            &LockfileV1 {
                schema_version: "1.0.0".into(),
                hash_algorithm: "blake3".into(),
                entries: BTreeMap::new(),
            },
            "system prompt",
        );
        assert!(enforce_token_budget(&plan, Some(1)).is_err());
        assert!(enforce_token_budget(&plan, Some(plan.total_est_tokens)).is_ok());
    }

    #[tokio::test]
    async fn retry_recovers_on_second_attempt_and_fails_closed_after_three() {
        let g = glossary();
        let mut src = BTreeMap::new();
        src.insert("k1".into(), "Open VoxAxis {name}".into());
        let plan = build_catalog_delta(
            "axis",
            &src,
            &BTreeMap::new(),
            &["ja".into()],
            &g,
            &LockfileV1 {
                schema_version: "1.0.0".into(),
                hash_algorithm: "blake3".into(),
                entries: BTreeMap::new(),
            },
            "sys",
        );
        let recover = MockBackend {
            responses: Mutex::new(vec!["壊れた".into(), "VoxAxis {name} を開く".into()]),
        };
        let ok_out = execute_delta_with_retries(&plan, &g, "sys", &recover).await;
        assert_eq!(ok_out.translations.len(), 1);
        assert!(ok_out.failed.is_empty());

        let always_bad = MockBackend {
            responses: Mutex::new(vec!["bad1".into(), "bad2".into(), "bad3".into()]),
        };
        let bad_out = execute_delta_with_retries(&plan, &g, "sys", &always_bad).await;
        assert!(bad_out.translations.is_empty());
        assert_eq!(bad_out.failed.len(), 1);
    }

    struct PromptEchoBackend {
        seen_prompts: Mutex<Vec<(String, String)>>,
    }

    impl TranslationBackend for PromptEchoBackend {
        fn translate_one<'a>(
            &'a self,
            item: &'a DeltaItem,
            system_prompt: &'a str,
            retry_feedback: Option<&'a str>,
        ) -> Pin<Box<dyn Future<Output = anyhow::Result<String>> + Send + 'a>> {
            self.seen_prompts
                .lock()
                .expect("lock")
                .push((item.locale.clone(), system_prompt.to_string()));
            let resp = if retry_feedback.is_none() && item.locale == "ja" {
                "bad".to_string()
            } else {
                format!("VoxAxis {{name}} ({})", item.locale)
            };
            Box::pin(async move { Ok(resp) })
        }
    }

    #[tokio::test]
    async fn concurrent_execution_uses_per_locale_prompts_and_retries() {
        let g = glossary();
        let mut src = BTreeMap::new();
        src.insert("k1".into(), "Open VoxAxis {name}".into());
        let plan = build_catalog_delta(
            "axis",
            &src,
            &BTreeMap::new(),
            &["ja".into(), "de".into()],
            &g,
            &LockfileV1 {
                schema_version: "1.0.0".into(),
                hash_algorithm: "blake3".into(),
                entries: BTreeMap::new(),
            },
            "sys",
        );
        let mut prompts = BTreeMap::new();
        prompts.insert("ja".into(), "prompt-ja".into());
        prompts.insert("de".into(), "prompt-de".into());
        let backend = std::sync::Arc::new(PromptEchoBackend {
            seen_prompts: Mutex::new(Vec::new()),
        });
        let out = execute_delta_concurrent(
            &plan,
            std::sync::Arc::new(g),
            std::sync::Arc::new(prompts),
            backend.clone(),
            4,
        )
        .await;
        assert_eq!(out.translations.len(), 2);
        assert!(out.failed.is_empty());
        let seen = backend.seen_prompts.lock().expect("lock");
        assert!(seen.iter().any(|(loc, p)| loc == "ja" && p == "prompt-ja"));
        assert!(seen.iter().any(|(loc, p)| loc == "de" && p == "prompt-de"));
    }
}
