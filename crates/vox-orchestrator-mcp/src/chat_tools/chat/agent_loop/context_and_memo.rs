use super::*;

/// Extract the clean user question from a context-assembled `user_message`
/// (stripping `[CONVERSATION HISTORY]`, `[AUTONOMOUS RESEARCH]`, `[ACTIVE FILE]`,
/// and `Objectives (treat as a single set...` boilerplate) so spoke classification
/// and BM25 tool ranking score only the current turn's utterance (`SOTA-PROMPT-03`).
#[must_use]
pub(crate) fn extract_raw_utterance_for_tool_ranking(user_message: &str) -> &str {
    // If canonicalized or context-prefixed, the current utterance sits at the tail after the last double newline
    // or after "1. " in the Objectives block.
    let tail = if let Some(idx) = user_message.rfind("\n\nObjectives (treat as a single set") {
        &user_message[idx + 2..]
    } else if user_message.starts_with('[')
        && let Some(idx) = user_message.rfind("\n\n")
    {
        &user_message[idx + 2..]
    } else {
        user_message
    };
    if let Some(after_obj) = tail
        .strip_prefix("Objectives (treat as a single set; order does not imply priority):\n\n1. ")
    {
        after_obj.trim()
    } else {
        tail.trim()
    }
}

/// Phase 150 (`SOTA-INTRATURN-01`): Maximum character length of a single tool result
/// before head+tail+digest capping is applied inside `run_agent_turn`.
pub(crate) const MAX_SINGLE_TOOL_OUTPUT_CHARS: usize = 6_000;

/// Phase 150 (`SOTA-INTRATURN-01`) + CAS lossless archival: normalize/DOM-shed an oversized
/// single tool result and delegate capping + `blake3` blob emission to
/// [`vox_orchestrator::ContextCompactor::cap_oversized_tool_output`].
#[must_use]
pub(crate) fn cap_and_summarize_tool_output_with_blob(
    tool_name: &str,
    content: &str,
) -> (String, usize, Option<vox_orchestrator::ArchivedContextBlob>) {
    // T3 Wave 4 (`T3-LOOP-CHECKPOINT-02`): Fold `\r` terminal progress-bar overwrites first,
    // and apply 3-pass DOM snapshot shedding (`<= 20 KiB`) when output is a DOM/HTML snapshot.
    let normalized = if content.contains('\r') {
        vox_orchestrator::command_output_hub::normalize_terminal_output(content)
    } else {
        content.to_string()
    };
    let dom_shed = if tool_name.contains("snapshot")
        || tool_name.contains("html")
        || tool_name.contains("dom")
        || (normalized.len() > crate::mcp_tool_access::MAX_DOM_SNAPSHOT_BYTES
            && (normalized.contains("data:image/") || normalized.contains("<html")))
    {
        crate::mcp_tool_access::bound_snapshot_metadata(&normalized)
    } else {
        normalized
    };
    let content = dom_shed.as_str();
    if content.len() <= MAX_SINGLE_TOOL_OUTPUT_CHARS {
        return (dom_shed, 0, None);
    }
    let head_target = (MAX_SINGLE_TOOL_OUTPUT_CHARS.saturating_mul(53) / 100).min(3_200);
    let tail_target = MAX_SINGLE_TOOL_OUTPUT_CHARS.saturating_mul(36) / 100;
    let mut head_end = head_target.min(content.len());
    while head_end > 0 && !content.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let mut tail_start = content.len().saturating_sub(tail_target).max(head_end);
    while tail_start < content.len() && !content.is_char_boundary(tail_start) {
        tail_start += 1;
    }
    let omitted_slice = &content[head_end..tail_start];
    let has_code_sigs = [concat!(" ", "f", "n "), " struct ", " enum ", " interface "]
        .iter()
        .any(|kw| omitted_slice.contains(kw));
    let folded = has_code_sigs
        .then(|| super::ast_slice_and_preflight::fold_code_to_ast_skeleton(omitted_slice, 900));
    vox_orchestrator::ContextCompactor::cap_oversized_tool_output(
        tool_name,
        content,
        MAX_SINGLE_TOOL_OUTPUT_CHARS,
        folded.as_deref(),
    )
}

/// Phase 150 (`SOTA-INTRATURN-01`): Bound an oversized single tool result while preserving
/// both its head, tail, and a `blake3` content digest. Returns `(bounded_content, estimated_tokens_saved)`.
#[cfg(test)]
#[must_use]
pub(crate) fn cap_and_summarize_tool_output(tool_name: &str, content: &str) -> (String, usize) {
    let (capped, saved, _blob) = cap_and_summarize_tool_output_with_blob(tool_name, content);
    (capped, saved)
}

/// Phase 150 (`SOTA-INTRATURN-02`) + CAS archival: delegate stale intra-turn tool masking to
/// [`vox_orchestrator::ContextCompactor::mask_stale_intraturn_turns`] and return archived blobs.
pub(crate) fn mask_stale_intraturn_tool_messages_with_blobs(
    messages: &mut [LlmChatMessage],
    tool_msg_iterations: &[(usize, usize, String)],
    current_iteration: usize,
) -> (usize, usize, Vec<vox_orchestrator::ArchivedContextBlob>) {
    let turns: Vec<vox_orchestrator::Turn> = messages
        .iter()
        .map(|m| vox_orchestrator::Turn::new(m.role.clone(), m.content.clone()))
        .collect();
    let (masked_turns, masked_count, tokens_saved, blobs) =
        vox_orchestrator::ContextCompactor::mask_stale_intraturn_turns(
            &turns,
            tool_msg_iterations,
            current_iteration,
        );
    for (orig, masked) in messages.iter_mut().zip(masked_turns) {
        if orig.content != masked.content {
            orig.content = masked.content;
        }
    }
    (masked_count, tokens_saved, blobs)
}

/// Phase 150 (`SOTA-INTRATURN-02`): Replace verbose `role == "tool"` messages from
/// `>= 2` iterations ago with compact `blake3`-addressed observation placeholders.
#[cfg(test)]
pub(crate) fn mask_stale_intraturn_tool_messages(
    messages: &mut [LlmChatMessage],
    tool_msg_iterations: &[(usize, usize, String)],
    current_iteration: usize,
) -> (usize, usize) {
    let (masked_count, tokens_saved, _blobs) = mask_stale_intraturn_tool_messages_with_blobs(
        messages,
        tool_msg_iterations,
        current_iteration,
    );
    (masked_count, tokens_saved)
}

/// Phase 151 (`SOTA-SCHEMA-01`): Number of top-ranked primary tools that keep full verbose
/// property descriptions; secondary tools (`rank >= 8`) strip recursive property description/title metadata.
pub(crate) const PRIMARY_FULL_SCHEMA_TOOLS_CAP: usize = 8;

/// Recursively strip `"description"`, `"title"`, `"examples"`, and `"$schema"` metadata from a
/// JSON Schema value while preserving all structural type, required, enum, and nested object/array constraints.
pub(crate) fn strip_schema_descriptions_recursive(val: &mut serde_json::Value) {
    match val {
        serde_json::Value::Object(map) => {
            map.remove("description");
            map.remove("title");
            map.remove("examples");
            map.remove("$schema");
            map.remove("additionalProperties");
            for child in map.values_mut() {
                strip_schema_descriptions_recursive(child);
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr.iter_mut() {
                strip_schema_descriptions_recursive(item);
            }
        }
        _ => {}
    }
}

/// Phase 151 (`SOTA-SCHEMA-01`): Build a two-tier progressive `LlmToolDef` based on rank.
#[must_use]
pub(crate) fn compact_tool_def_for_rank(
    rank: usize,
    entry: &vox_mcp_registry::McpToolRegistryEntry,
    raw_schema: serde_json::Map<String, serde_json::Value>,
) -> LlmToolDef {
    if rank < PRIMARY_FULL_SCHEMA_TOOLS_CAP {
        return LlmToolDef {
            name: entry.name.to_string(),
            description: Some(entry.description.to_string()),
            parameters: serde_json::Value::Object(raw_schema),
        };
    }
    let mut parameters = serde_json::Value::Object(raw_schema);
    strip_schema_descriptions_recursive(&mut parameters);
    let first_sentence = entry
        .description
        .split(". ")
        .next()
        .unwrap_or(entry.description)
        .trim_end_matches('.');
    let mut end = 64.min(first_sentence.len());
    while end > 0 && !first_sentence.is_char_boundary(end) {
        end -= 1;
    }
    let short_desc = &first_sentence[..end];
    LlmToolDef {
        name: entry.name.to_string(),
        description: Some(short_desc.to_string()),
        parameters,
    }
}

/// Phase 160 (`SOTA-PATH-MEMO-01`): Normalize tool argument JSON for deterministic memo keys
/// by stripping trailing `/` or `\` on path strings and serializing with sorted keys.
#[must_use]
pub(crate) fn canonicalize_tool_args_json(val: &serde_json::Value) -> String {
    fn normalize_val(v: &serde_json::Value, is_path_key: bool) -> serde_json::Value {
        match v {
            serde_json::Value::Object(map) => {
                let mut sorted: std::collections::BTreeMap<String, serde_json::Value> =
                    std::collections::BTreeMap::new();
                for (k, child) in map {
                    let path_key = matches!(
                        k.as_str(),
                        "path" | "file_path" | "target" | "source_path" | "dest_path"
                    );
                    sorted.insert(k.clone(), normalize_val(child, path_key));
                }
                serde_json::to_value(sorted).unwrap_or_default()
            }
            serde_json::Value::Array(arr) => serde_json::Value::Array(
                arr.iter()
                    .map(|item| normalize_val(item, is_path_key))
                    .collect(),
            ),
            serde_json::Value::String(s) if is_path_key => {
                let trimmed = s.trim();
                let stripped = trimmed
                    .strip_prefix("./")
                    .or_else(|| trimmed.strip_prefix(".\\"))
                    .unwrap_or(trimmed)
                    .trim_end_matches(['/', '\\']);
                serde_json::Value::String(if stripped.is_empty() {
                    trimmed.to_string()
                } else {
                    stripped.to_string()
                })
            }
            other => other.clone(),
        }
    }
    serde_json::to_string(&normalize_val(val, false)).unwrap_or_else(|_| val.to_string())
}

/// Extract normalized path targets from a tool call's arguments JSON.
#[must_use]
pub(crate) fn extract_normalized_paths_from_args(args: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    let Some(obj) = args.as_object() else {
        return out;
    };
    for key in [
        "path",
        "file_path",
        "target",
        "source_path",
        "dest_path",
        "files",
        "paths",
    ] {
        if let Some(val) = obj.get(key) {
            if let Some(s) = val.as_str() {
                let clean = s
                    .trim()
                    .strip_prefix("./")
                    .unwrap_or(s.trim())
                    .trim_end_matches(['/', '\\']);
                if !clean.is_empty() {
                    out.push(clean.to_string());
                }
            } else if let Some(arr) = val.as_array() {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        let clean = s
                            .trim()
                            .strip_prefix("./")
                            .unwrap_or(s.trim())
                            .trim_end_matches(['/', '\\']);
                        if !clean.is_empty() {
                            out.push(clean.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

/// Partition a `read_tool_memo` key by effective repository id so switching target repo
/// never serves stale memoized reads from another repository.
#[must_use]
pub(crate) fn read_memo_key_for_repo(
    effective_repo_id: &str,
    tool_name: &str,
    canonical_args_json: String,
) -> (String, String) {
    let repo = effective_repo_id.trim();
    let scoped_tool = if repo.is_empty() {
        tool_name.to_string()
    } else {
        format!("{repo}::{tool_name}")
    };
    (scoped_tool, canonical_args_json)
}

/// Phase 160 (`SOTA-PATH-MEMO-02..03`): Path-scoped invalidation of `read_tool_memo` when a write tool executes.
/// Evicts only memo entries referencing the written path(s) (or non-path-scoped workspace tools like `vox_repo_status`),
/// preserving memoized reads of unrelated files. Falls back to full clear when the write tool has no extractable path.
#[cfg(test)]
pub(crate) fn invalidate_read_memo_for_write(
    memo: &mut std::collections::HashMap<(String, String), (usize, String, String)>,
    write_args: &serde_json::Value,
) -> usize {
    invalidate_read_memo_for_write_in_repo(memo, "", write_args)
}

/// Repo-partitioned variant of [`invalidate_read_memo_for_write`]: when `effective_repo_id`
/// is non-empty, only entries scoped to `"{effective_repo_id}::"` are evicted.
pub(crate) fn invalidate_read_memo_for_write_in_repo(
    memo: &mut std::collections::HashMap<(String, String), (usize, String, String)>,
    effective_repo_id: &str,
    write_args: &serde_json::Value,
) -> usize {
    if memo.is_empty() {
        return 0;
    }
    let repo = effective_repo_id.trim();
    let prefix = if repo.is_empty() {
        None
    } else {
        Some(format!("{repo}::"))
    };
    let write_paths = extract_normalized_paths_from_args(write_args);
    if write_paths.is_empty() {
        let before = memo.len();
        if let Some(ref p) = prefix {
            memo.retain(|(tool_key, _), _| !tool_key.starts_with(p));
        } else {
            memo.clear();
        }
        return before.saturating_sub(memo.len());
    }
    let before = memo.len();
    memo.retain(|(tool_key, canon_args_str), _| {
        if let Some(ref p) = prefix
            && !tool_key.starts_with(p)
        {
            return true;
        }
        let Ok(parsed_args) = serde_json::from_str::<serde_json::Value>(canon_args_str) else {
            return false;
        };
        let read_paths = extract_normalized_paths_from_args(&parsed_args);
        if read_paths.is_empty() {
            // Non-file-scoped read tool (e.g. `vox_repo_status` with `{}`): evict on any write
            return false;
        }
        !read_paths.iter().any(|rp| {
            write_paths
                .iter()
                .any(|wp| rp == wp || rp.ends_with(wp) || wp.ends_with(rp))
        })
    });
    before.saturating_sub(memo.len())
}

/// Phase 161 & 163 (`SOTA-FAST-PREAMBLE-01..02`, `SOTA-WRITE-PRIORITY-03`): Build a compact
/// line-numbered `[TARGET FILE CONTEXT WINDOW]` around a failed edit's target file so the model
/// can self-repair on the next iteration without an extra read round-trip.
#[must_use]
pub(crate) fn build_edit_failure_recovery_window(
    workspace_root: Option<&std::path::Path>,
    tool_name: &str,
    args: &serde_json::Value,
) -> Option<String> {
    if !matches!(
        tool_name,
        "vox_apply_structured_edit"
            | "vox_generate_code"
            | "vox_edit_file"
            | "vox_write_file"
            | "vox_multi_edit"
            | "vox_patch_file"
    ) {
        return None;
    }
    let paths = extract_normalized_paths_from_args(args);
    let rel_or_abs = paths.first()?;
    let candidate_path = std::path::Path::new(rel_or_abs);
    let resolved = if candidate_path.is_absolute() {
        candidate_path.to_path_buf()
    } else if let Some(root) = workspace_root {
        root.join(candidate_path)
    } else {
        candidate_path.to_path_buf()
    };
    let raw = std::fs::read_to_string(&resolved).ok()?;
    let lines: Vec<&str> = raw.lines().collect();
    if lines.is_empty() {
        return None;
    }
    let needle = args
        .get("target_content")
        .or_else(|| args.get("old_str"))
        .or_else(|| args.get("target"))
        .or_else(|| args.get("search"))
        .or_else(|| args.get("replacement_code"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.lines().find(|l| !l.trim().is_empty()))
        .map(str::trim);
    let center_idx = needle
        .and_then(|n| lines.iter().position(|line| line.contains(n)))
        .unwrap_or(0);
    let start = center_idx.saturating_sub(15);
    let end = (start + 40).min(lines.len());
    let mut snippet = String::new();
    for (idx, line) in lines[start..end].iter().enumerate() {
        let line_no = start + idx + 1;
        snippet.push_str(&format!("{line_no:>4} | {line}\n"));
    }
    Some(format!(
        "\n[TARGET FILE CONTEXT WINDOW (`{rel_or_abs}`, lines {}..={})]:\n{}",
        start + 1,
        end,
        snippet.trim_end()
    ))
}

/// Phase 164 (`SOTA-PREFIX-IMMUTABLE-02`): Overflow token threshold above which stale intra-turn
/// tool outputs are masked even on prefix-KV-cached frontier providers.
#[allow(dead_code)]
pub(crate) const KV_CACHE_OVERFLOW_MASK_THRESHOLD_TOKENS: u64 = 24_000;

/// Phase 164 (`SOTA-PREFIX-IMMUTABLE-01`): Detect whether the configured provider/model uses
/// automatic prefix KV-caching (Anthropic, Gemini, DeepSeek, OpenAI, or OpenRouter routing to
/// those model families). When `true` and under `KV_CACHE_OVERFLOW_MASK_THRESHOLD_TOKENS`,
/// prior-iteration tool messages are kept byte-identical so the prefix KV-cache is never invalidated.
#[allow(dead_code)]
#[must_use]
pub(crate) fn provider_uses_prefix_kv_cache(cfg: &LlmConfig) -> bool {
    let p = cfg.provider.trim().to_ascii_lowercase();
    let m = cfg.model.trim().to_ascii_lowercase();
    if matches!(
        p.as_str(),
        "anthropic" | "gemini" | "google" | "deepseek" | "openai" | "omlx" | "omlx_local"
    ) {
        return true;
    }
    if p == "openrouter" {
        return m.contains("claude")
            || m.contains("gemini")
            || m.contains("deepseek")
            || m.contains("gpt-")
            || m.contains("o1")
            || m.contains("o3")
            || m.contains("o4");
    }
    false
}

/// Phase 168 (`SOTA-CASCADE-DEESC-01`): Determine whether a speculative repair escalation
/// (`repair_escalated == true`) should de-escalate back to the fast primary model after a clean
/// iteration in which every dispatched tool call succeeded with zero inline verification failures.
#[must_use]
pub(crate) const fn should_deescalate_repair_cascade(
    was_escalated_at_iter_start: bool,
    iter_all_calls_clean: bool,
) -> bool {
    was_escalated_at_iter_start && iter_all_calls_clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_tool_memo_is_partitioned_by_effective_repo_id() {
        let args = canonicalize_tool_args_json(&serde_json::json!({"path": "src/lib.rs"}));
        let key_a = read_memo_key_for_repo("repo-a", "vox_read_file", args.clone());
        let key_b = read_memo_key_for_repo("repo-b", "vox_read_file", args.clone());
        assert_ne!(key_a, key_b);

        let mut memo = std::collections::HashMap::new();
        memo.insert(key_a.clone(), (0usize, "ha".to_string(), "a".to_string()));
        memo.insert(key_b.clone(), (0usize, "hb".to_string(), "b".to_string()));

        let evicted = invalidate_read_memo_for_write_in_repo(
            &mut memo,
            "repo-a",
            &serde_json::json!({"path": "./src/lib.rs"}),
        );
        assert_eq!(evicted, 1);
        assert!(!memo.contains_key(&key_a));
        assert!(memo.contains_key(&key_b));
    }
}
