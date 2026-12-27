---
phase: 728
plan: 01
milestone: v12.8
workstream: openwiki-corpus-flywheel-v128
status: completed
completed_at: "2026-12-27"
pr_number: 937
merge_commit: ee3b1f32e64cfba81d5a19c6f4d79b49fc846ea3
---

# Phase 728 Summary: Final DDD Review, PR Merge, Live Cloud `workflow_dispatch` & `voxlang.org` E2E Confirmation

## What Shipped
- **PR #937** (`https://github.com/vox-foundation/vox/pull/937`) squash-merged into `main` as `ee3b1f32e64cfba81d5a19c6f4d79b49fc846ea3`.
- **Cycle 5 DDD & STRIDE (`LIVE-01`):** 3-lane fresh-context audit (`code-reviewer`, `security-auditor`, `codex exec`), all findings resolved (`728-SECURITY.md`: `threats_open: 0`), SSOT docs synchronized (`openwiki-self-healing-docs-ssot-2026.md`, `docs-system-ssot.md`).
- **PR #937 CI Hardening Fixes:**
  - `d88bdc18f`: `// vox-arch-check: allow git-exec` placement in `prune.rs` + `cli_gui_parity.rs` and gitleaks false-positive comment reword in `lifecycle.rs`.
  - `405c3d4b3`: `markdownlint-cli2@0.25.0` (`v0.42.2`) `MD049`/`MD038` fixes across 3 `docs/src/contributors/` docs.
  - `ff1027918`: Excluded flat `contracts/l10n/messages/**/*.json` locale tables as data in `crates/vox-audit/src/bin/cr-a2.rs` (`377/377 = 100.0%`).
  - `7076c11de`: Updated `phase_190_zero_deficit_baseline_and_duplicate_consolidation` slug assertion (`/api/vox-compilergenerated/`) and hardened `.github/actions/install-linux-system-deps/action.yml` (`--no-install-recommends`, preserved `.deb` cache, `dpkg --configure -a || true`, split `--download-only` vs local `--no-download` unpack — cut `install-linux-system-deps` to `18s` and prevented `dpkg` corruption).
  - `fb9e7c6d8`: Updated NLI wiremock prompt matchers in `v127_openwiki_autonomous_closed_loop_proof.rs` and `v91_self_healing_openwiki_e2e_proof.rs` for the `NLI-03` fenced auditor prompt.

## Live Post-Merge Cloud Receipts (`LIVE-02`, `LIVE-03`)
| Workflow / Suite | Run ID | Result |
|---|---|---|
| Before `docs-self-heal.yml` (`dry_run=true`) | [`52083775810`](https://github.com/vox-foundation/vox/actions/runs/52083775810) | Exposed `docs-fix-drafts.vox` `argv[0]` bug (fixed Phase 723) |
| After `docs-drift-refresh.yml` (`--ref main`) | [`52156447288`](https://github.com/vox-foundation/vox/actions/runs/52156447288) | `completed / success` |
| After `docs-self-heal.yml` (`dry_run=true`, `15`/`15000`) | [`52159066847`](https://github.com/vox-foundation/vox/actions/runs/52159066847) | `completed / success` |
| After `docs-self-heal.yml` (`dry_run=false`, `15`/`15000`) | [`52162470384`](https://github.com/vox-foundation/vox/actions/runs/52162470384) | `completed / success` (`1` open bot draft PR `#934`, `0` CI checks triggered) |
| After `docs-deploy.yml` (`ee3b1f32e`) | [`52156219784`](https://github.com/vox-foundation/vox/actions/runs/52156219784) | `completed / success` |
| Live `https://voxlang.org` `docs-astro/tests/smoke.spec.ts` | local Playwright | `15 passed (4.0s)` |

## Before → After Proof (`LIVE-04`)
- Artifact: `contracts/reports/v128-openwiki-before-after-proof.v1.json`
- Reader `code_anchors:`: `5/179 (2.8%)` → `162/179 (90.5%)` (`+157`)
- Reader `openwiki:auto` regions: `2/179 (1.1%)` → `80/179 (44.7%)` (`+78`)
- `corpus-ratchet.v1.json`: `317` → `145` (`-172`, `0` demoted, `0` newly introduced, `baseline.v1.json == 0`)
- `open_p1`: `872` → `241` (`-631`), `open_p0`: `0` → `0`
