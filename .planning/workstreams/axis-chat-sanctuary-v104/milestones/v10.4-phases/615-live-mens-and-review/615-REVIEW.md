---
phase: 615
status: issues_found
depth: thorough
files_reviewed: 75
critical: 6
warning: 7
info: 6
total: 19
audited: 2026-12-06
---

# Phase 615 — Code Review (`axis-chat-sanctuary-v104`, PR #764)

**Verdict:** `REQUEST CHANGES`
**Scope:** Full `v10.4` (`feat/v10.3-chat-sanctuary-and-local-mens`) delta against `origin/main` (`75` files across `crates/vox-gui`, `crates/vox-ml-cli`, `crates/vox-orchestrator-mcp`, `crates/vox-populi`), plus verification of the `4` new `v103-*.jpg` assets under `crates/vox-gui/ui/public/assets/romanesque/`.

## Critical Issues (`6`)

1. **`CRIT-01`: Path traversal in HF local snapshot revision & ref resolution**
   - **File:** `crates/vox-ml-cli/src/commands/mens/ladder_serve.rs:61-81`
   - **Detail:** `resolve_hf_local_snapshot_in` validated `owner` and `repo` but did not validate `@rev` suffixes or `refs/<rev>` hash contents against single-component names / symlinks / `snapshots` containment.
2. **`CRIT-02`: 60-second freeze on synchronous `chat_turn` when auto-started `vox-ml-cli` crashes on boot**
   - **Files:** `crates/vox-gui/src/commands/mens_serve.rs:127-143`, `crates/vox-gui/src/commands/chat_turn.rs:378-395`
   - **Detail:** `MensServeState::start_with` waited up to `D_60S` without checking `self.is_running()` when the spawned child exited early, and ran synchronous `discover_best_local_model_dir_with_hf_cache` on the async worker thread.
3. **`CRIT-03`: Model ID mismatch (`409 Conflict`) between auto-started HF base models and `MensCatalog`**
   - **Files:** `crates/vox-gui/src/commands/mens_serve.rs:356-406`, `crates/vox-ml-cli/src/commands/ai/serve/mod.rs:139-167`, `crates/vox-ml-cli/src/commands/ai/model_id.rs:5-25`, `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs:558-575`
   - **Detail:** Auto-booted HF base snapshots served lowercased IDs missing from `MensCatalog` (`mens/runs/*`), causing `409 Conflict`; `requested_model_matches_loaded` was case-sensitive; `derive_served_model_name` used `rsplit_once("--")` truncating repo names containing `--`.
4. **`CRIT-04`: `discover_best_local_model_dir_with_hf_cache` selects unserveable runs, and `validate_checkpoint_manifest` mis-handles `model.safetensors.index.json`**
   - **Files:** `crates/vox-gui/src/commands/mens_serve.rs:281-365`, `crates/vox-populi/src/mens/tensor/manifest/part_io.rs:30-56`
   - **Detail:** `mens/runs/*` adapter discovery did not verify `adapter_manifest.json` + `tokenizer.json`; HF base discovery did not check `config.json` or shard existence; `part_io.rs` checked `meta.len() < 256` on the JSON index file instead of referenced shards.
5. **`CRIT-05`: Implicit deep research fallback leaks failed `sources` and stale `continuum_tier` into normal LLM turn**
   - **Files:** `crates/vox-orchestrator-mcp/src/chat_tools/chat/message.rs:371-380,466,517`, `crates/vox-orchestrator-mcp/src/chat_tools/chat/research_turn.rs:803,900`
   - **Detail:** After an implicit deep fallback, `research_trace.sources` contained uninjected failed-run sources causing `web_evidence_supplied = true` while `research_trace.continuum_tier` remained `DeepMultiWave`.
6. **`CRIT-06`: `cognitive_profile` + `tier: "local"` omits `SupportsWebSearch` relaxation and drops `tier` on fallback**
   - **Files:** `crates/vox-orchestrator-mcp/src/chat_tools/chat/message.rs:429`, `crates/vox-orchestrator-mcp/src/chat_tools/chat/message/try_agent_turn.rs:463-473`
   - **Detail:** `Some(profile)` did not exempt `tier: "local"` from offline `SupportsWebSearch`, and `execute_cognitive_profile_fallback` constructed `McpChatModelResolution` without `resolution_for_tier(params.tier.as_deref(), ...)`.

## Warning Issues (`7`)

1. **`WARN-01` (`policy.rs:70`, `turn_events.rs:94`):** `sticky_mens_vox_local_spec` dropped `max_tokens` to `512` while catalog `VoxLocal` sent `32768` (`model_spec_to_llm_config`).
2. **`WARN-02` (`all-33-pages-cv-audit.spec.ts`, `v103-chat-sanctuary-flywheel.spec.ts`):** `all-33-pages-cv-audit.spec.ts` lacked `expect(recordsWithHardDefects).toEqual([])`, `v103-chat-sanctuary-flywheel.spec.ts` threw on missing untracked baseline, and both lacked the CI `RUN_FLYWHEEL` opt-in guard needed inside the 12-minute `GUI UI` workflow (which also caught `chatTypeScale.test.ts` tracking `0.09em`/`0.12em` in `ChatTranscript.tsx`).
3. **`WARN-03` (`ChatTranscript.tsx:258-333`, `ChatVerbosityControl.tsx:55`):** `pointer-events-none` on un-hovered bubble actions hindered touch activation; duplicate native `title` attrs duplicated `<Tooltip>` popovers.
4. **`WARN-04` (`GamifyView.tsx:453`, `MensCorpusStudioPanel.tsx:707,1062,1091,1118,1126`, `ModelsView.tsx:308-324`, `index.css:1894-1921`):** Hardcoded light hex colors on adaptive cards/containers, missing `high-contrast` stage rule, and non-`:where()` specificity overriding Tailwind `rounded-*`.
5. **`WARN-05` (`chat_turn.rs:317-324,378`):** `maybe_auto_bootstrap_local_mens` only ran on `Execution::Sync`, and `VOX_REPO_ROOT` was not checked before `resolve_repo_root_for_ci()`.
6. **`WARN-06` (`Loquela.tsx:328-338`, `ChatSurface.tsx:915`):** `vox:dispatch-prompt` lacked connected/busy guards, and `ChatExampleQuestionCards` rendered even if `composer == null`.
7. **`WARN-07` (`Loquela.tsx:1545,1611`):** Static `aria-label` hid the selected model tier and send mode from screen readers.

## Info Items (`6`)

1. **`INFO-01` (`ChatTranscript.tsx:644,690,696-700`):** Scroll threshold mismatch (`48` vs `64`) and unused `insertPromptSnippet`.
2. **`INFO-02` (`ChatSurface.tsx:1832-1836`):** Narrow `executionRail` clamping runs only on mount.
3. **`INFO-03` (`serve/handlers.rs:382`):** `max_retries` lowered `3 -> 1` in `do_chat_completions`.
4. **`INFO-04` (`message.rs:347-352`):** `explicit_deep_requested` widens slightly over `intent.explicit`.
5. **`INFO-05` (`resolve.rs:432-443`):** `sticky_caps_ok` applies only to sticky model pins.
6. **`INFO-06` (`ChatSurface.tsx:1423-1432`):** `Mod+M` `keydown` `useEffect` lacked dependency array.
