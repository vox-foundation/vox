# Milestone v7.8 — 5-Axis Code Review (`464-REVIEW.md`)

**Verdict:** `REQUEST CHANGES` -> Remediated in [`464-REVIEW-FIX.md`](464-REVIEW-FIX.md)  
**Reviewer:** `code-reviewer` (`inherit`) across `Phases 459–464` Rust & Axis GUI changes.

## Critical Findings (`5`)

1. **Path traversal & argument injection in `vox-ml-cli` subprocess spawning** (`local_model_tools.rs`, `model/local.rs`, `local_supervisor.rs`, `vox_orchestrator_d.rs`)
2. **`BottomStatusBarRoutingPopover` `problems.length` on `number`** (`BottomStatusBarRoutingPopover.tsx:112`, evaluates `undefined alert(s)` and fails `tsc`)
3. **`vox-orchestrator-d` `SIGINT`/`SIGTERM` handler swallows signals without exiting** (`vox_orchestrator_d.rs:367-394`)
4. **Concurrency races, uncancellable keep-alive timer & blocking `child.wait()` under mutex in `LocalModelSupervisor`** (`local_supervisor.rs`)
5. **`PeerAttestationInspector` retains stale `pinnedModel` across peer node switches** (`PeerAttestationInspector.tsx:64,150-167`)

## Warning Findings (`10`)

6. `callMcpJson` bypasses envelope unwrap on stringified `res.result` (`transport.ts:2324-2347`)
7. `local_model_pull` fabricates `local_path` on size pulls without `--output-dir` and lacks a subprocess timeout (`local_model_tools.rs`, `model/local.rs`)
8. `local_model_up` without `model` silently returns `running: false` success when auto-load is off or no model exists (`local_model_tools.rs`, `local_supervisor.rs`, `BottomStatusBarRoutingPopover.tsx`)
9. `LocalModelSupervisor` silent unknown backend no-op, unbounded `warmed_ollama_models`, `exit_turn` underflow, missing `current_dir` (`local_supervisor.rs`)
10. `BottomStatusBarRoutingPopover` unhydrated `posture` state + unmounted state updates (`BottomStatusBarRoutingPopover.tsx`)
11. `MensServePanel` stale closure over `model` clobbers input + missing mount guard (`MensServePanel.tsx`)
12. `usePopuliTopologyData` `handleTogglePeerTrust` doesn't update `trust_tier` in UI + shared `probing` race (`usePopuliTopologyData.ts`)
13. `ChatTranscript` mislabels cloud errors as `"Local Inference Endpoint Offline"` (`ChatTranscript.tsx:206-227`)
14. `Loquela` mount-time policy race / stale `tier` closure / out-of-order debounced searches (`Loquela.tsx` — pre-existing/wider component scope noted)
15. `ChatExecutionRail` unhandled promise rejections on `vcsCheckpointCapture`/`vcsCheckpointRestore` (`ChatExecutionRail.tsx:302-316`)
