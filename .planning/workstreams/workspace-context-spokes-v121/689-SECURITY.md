---
phase: "689"
slug: "workspace-context-spokes-v121"
status: verified
threats_open: 0
asvs_level: 1
created: "2026-12-25"
---

# Phase 689 / Milestone v12.1 + Build-Broker Hardening — Security

> Retroactive-STRIDE threat model and source-verified mitigation audit covering all 72 code/policy files in `v12.1` and P0/P1 build-broker hardening.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| B1: Build-broker signal & PGID termination | `vox-cargo-shim` receives OS signals (`SIGINT`/`SIGTERM`/`SIGHUP`) and forwards termination to child process groups | POSIX signal numbers, child PID/PGID |
| B2: Build-broker state & workstream env | `vox-build-queue` reads `VOX_WORKSTREAM`, `--manifest-path`, `--target-dir`, and `~/.vox/build-broker/slot_*.meta` | Env vars, CLI paths, local JSON metadata |
| B3: MCP post-write polyglot verification | `post_verification::verify_and_attach` invokes local syntax checkers on modified repository files | Workspace file paths, untrusted file contents |
| B4: Bounded workspace fingerprinting | `vox-repository::probe_workspace_fingerprint` scans workspace root/subdirs for language markers | Untrusted repository directory trees |
| B5: Chat/GUI/Oratio routing controls | User prompts, `active_file`, `target_profile`, `spoke_policy`, `domain_mode` flow from GUI/MCP/CLI to prompt builders & model selection | Untrusted text, RPC strings |
| B6: Secrets & Cryptography policy | Clavis secret resolution and `vox-crypto` crate boundary across all touched Rust crates | Env vars, crypto crate imports |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-689-01 | Denial of Service (Signal / PID escape) | `vox-build-queue/src/resolve.rs`, `vox-cargo-shim/src/runner.rs`, `main.rs` | high | mitigate | `handle_termination_signal` and `send_sigterm_tree` guard `pgid > 0` and target only OS-assigned child PGID created via `process_group(0)` (never `0` or `-1`); `handle_termination_signal` uses only async-signal-safe atomics + `libc::kill`; `exec_real` restores `SIG_DFL` via `restore_default_termination_signals()` (CR-01); E2E test `sigterm_to_shim_kills_detached_child_process_group_no_orphans` verified. | closed |
| T-689-02 | Tampering / Path Traversal | `vox-build-queue/src/resolve.rs`, `global.rs` | medium | mitigate | `VOX_WORKSTREAM` is sanitized to ASCII `[A-Za-z0-9_-]{1,48}` (`../axis-v75!` -> `target/ws-axis-v75`, unit-tested); `normalize_target_path` runs `lexical_clean` + ancestor canonicalization; `effective_target_dir` checks exact `[workspace]` lines (WR-03); `slot_*.meta` parse failures degrade gracefully to empty/ignored metadata without panicking or unlocking active `flock`s. | closed |
| T-689-03 | Elevation of Privilege / Command Injection | `vox-orchestrator-mcp/src/post_verification.rs` | critical | mitigate | All paths are confined to repository root via `workspace_path::resolve_existing_path_in_repository`; no shell (`sh -c`) is spawned; Python verification runs `python3 -I -B -c "import ast, sys; ast.parse(...)"` (`-I` blocks workspace `ast.py` hijacking, `-B` avoids `__pycache__`, `ast.parse` never executes code); Go runs read-only `gofmt -e <abs_path>`; both run under 5s `run_command_bounded` with kill+reap; TS/JS/Svelte verification is pure in-process Rust parsing. | closed |
| T-689-04 | Denial of Service (Directory / Symlink Traversal) | `vox-repository/src/capabilities.rs` | medium | mitigate | `probe_workspace_fingerprint` uses zero subprocesses, zero recursion, and a strict 32-entry cap per fixed directory (`root`, `src`, `app`, `examples`). | closed |
| T-689-05 | Spoofing / Policy Bypass via Prompt Injection | `vox-orchestrator-types/src/workspace_context.rs`, `vox-speech/src/refine/mod.rs`, `vox-orchestrator-mcp` | high | mitigate | `WorkspaceTargetProfile`, `SpokeRoutingPolicy`, and `DomainMode` parse through strict closed allowlists (`from_label`); 4-tier precedence (`ExplicitOverride > TurnSignals > RepoFingerprint > General`) prevents prompt text from overriding explicit operator target/spoke settings; foreign-language turns explicitly exclude `vox-lang`/`vox-arch` domain LoRA adapters in `resolve.rs` + `select.rs`. | closed |
| T-689-06 | Information Disclosure / Crypto Boundary | All 48 touched Rust files + 12 broker files | high | mitigate | Verified zero direct banned crypto crate imports (`chacha20poly1305`, `ed25519_dalek`, `x25519_dalek`, `blake3`, `sha2`, `sha3`) and zero direct `API_KEY`/`SECRET`/`TOKEN`/`PASSWORD` env reads in new/modified code; `vox-arch-check` reports 0 violations. | closed |

---

## Accepted Risks Log

No accepted risks.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-25 | 6 | 6 | 0 | Retroactive-STRIDE source verification (Phase 689 pre-ship audit) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-25
