# Milestone v7.8 — Code Review Remediation (`464-REVIEW-FIX.md`)

**Status:** All `5/5` Critical and `9` scoped Warning findings fixed and verified (`Loquela.tsx` wider mount-race items deferred cleanly outside `v7.8` surface scope).

## Remediations Applied

1. **Path Traversal & Argument Injection (`#1`, `#7`):**
   - Added `validate_model_arg` & `validate_namespace_arg` in [local_supervisor.rs](../../../../../../crates/vox-orchestrator-mcp/src/local_supervisor.rs) (`validate_hub_pull_arg` + `runs_root` boundary check in [local_model_tools.rs](../../../../../../crates/vox-orchestrator-mcp/src/local_model_tools.rs), mirrored in [local.rs](../../../../../../crates/vox-cli-research/src/model/local.rs) and `LocalSupervisorDispatch` in [vox_orchestrator_d.rs](../../../../../../crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs)).
   - Switched child CLI flags to `--model=...`, `--port=...`, `--repo=...`, `--size=...`, `--namespace=...`.
   - Added bounded `300s` subprocess timeout + `.kill()` cleanup and returned `local_path: null` when `--output-dir` is not passed on size pulls.
2. **`BottomStatusBarRoutingPopover` Health & Hydration (`#2`, `#8`, `#10`):**
   - Fixed `problems.length` -> `problems === 0 ? 'healthy' : \`${problems} alert(s)\`` in [BottomStatusBarRoutingPopover.tsx](../../../../../../crates/vox-gui/ui/src/components/layout/BottomStatusBarRoutingPopover.tsx).
   - Hydrated `routing.posture_override` on mount, added `mountedRef`, surfaced initial `localModelStatus` failures, and added `LocalModelSupervisor::start_best_available` for explicit start-when-no-model errors.
3. **`vox-orchestrator-d` Signal Termination (`#3`):**
   - Added `std::process::exit(0)` after `shutdown_sup.on_last_lease_or_shutdown(true).await` completes in [vox_orchestrator_d.rs](../../../../../../crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs).
4. **`LocalModelSupervisor` Concurrency & Edge Cases (`#4`, `#9`):**
   - Serialized `on_first_lease`, `start_explicit`, `start_best_available`, `stop_serve`, and `on_last_lease_or_shutdown` under `hot_swap_mutex`, stored abortable `pending_shutdown: Mutex<Option<AbortHandle>>`, unified `RunningServe` mutex state, offloaded `child.kill()`/`wait()` to `spawn_blocking`, validated `backend`, drained `warmed_ollama_models`, added `saturating_sub(1)` in `exit_turn`, and set `.current_dir(&self.repo_root)`.
5. **`PeerAttestationInspector` & `usePopuliTopologyData` (`#5`, `#12`):**
   - Reset `pinnedModel` on `inspectedNode?.id` change in [PeerAttestationInspector.tsx](../../../../../../crates/vox-gui/ui/src/components/surfaces/Populi/PeerAttestationInspector.tsx).
   - Added `trustOverrides` merge into `nodes` and isolated `peerProbing` flag in [usePopuliTopologyData.ts](../../../../../../crates/vox-gui/ui/src/components/surfaces/Populi/usePopuliTopologyData.ts).
6. **Transport, `MensServePanel`, `ChatTranscript`, `ChatExecutionRail` (`#6`, `#11`, `#13`, `#15`):**
   - Normalized stringified JSON results before checking `{ success, data, error }` envelopes in `callMcpJson` ([transport.ts](../../../../../../crates/vox-gui/ui/src/transport.ts)).
   - Guarded `MensServePanel` with `mountedRef` + functional `setModel` updater ([MensServePanel.tsx](../../../../../../crates/vox-gui/ui/src/components/surfaces/Models/MensServePanel.tsx)).
   - Distinguished local endpoint failures vs `"Model Request Failed"` in [ChatTranscript.tsx](../../../../../../crates/vox-gui/ui/src/components/surfaces/Chat/ChatTranscript.tsx).
   - Added `.catch(...)` handlers to checkpoint capture/restore in [ChatExecutionRail.tsx](../../../../../../crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx).
