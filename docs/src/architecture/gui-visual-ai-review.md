---
title: GUI Visual AI Adversarial Review
description: Non-gating, cache-driven AI review of Playwright screenshots of every vox-gui surface against the front-end design principles.
category: "Architecture SSOTs"
---

# GUI Visual AI Adversarial Review

## The rule
Every vox-gui surface is screenshotted on the post-merge / `full-ci` Playwright sweep. A surface is
AI-reviewed against the design principles ONLY when its screenshot content hash changes (or it is new).
This is **advisory** — it never gates CI; it warns and collects reports.

## How it works
- **Discover**: `SURFACE_REGISTRY` (SSOT) → every `viewKey` with `tier != 'none'`.
- **Capture**: `e2e/visual-review.spec.ts` shoots hi-DPI PNGs (2x), emits `manifest.json` with per-surface `sha256` + timing.
- **Cache**: `contracts/reports/gui-visual-review/cache.v1.json` maps `viewKey → screenshot_sha256 + verdict`. Same hash → reuse verdict, no AI call. Changed hash → warn + re-review.
- **Review**: `gui-visual-review` (binary in `vox-orchestrator-mcp`) sends the PNG to an OpenRouter vision model and parses a JSON verdict against the design-principles rubric.
- **Report**: versioned `contracts/reports/gui-visual-review/<date>.json` + `ledger.jsonl` (trend/spike). Spike = run review-time > `spike_factor` × trailing median → warning only.

## Model (pluggable, not pinned)
The `visual_review` role in `contracts/orchestration/model-defaults.v1.yaml` lists vision models in priority order as live OpenRouter `~…-latest` aliases (`visual_review_escalation` for escalation). The resolver picks the first entry the model registry marks `supports_vision`; per-surface model is recorded for future A/B learning.

**Changing the default model.** Score the candidate on the labelled eval first: four committed GUI screenshots plus four with one injected defect each (`contracts/eval/gui-visual-review/`). It passes at ≥75 % defect recall and ≤1 false alarm on the clean screens; exit code 0 = pass. One paid call per case (8 calls, well under $0.10 on a Haiku-class model):

```bash
cargo run -p vox-orchestrator-mcp --features gui-visual-review --bin gui-visual-review -- --eval contracts/eval/gui-visual-review/cases.v1.json --model <openrouter-id>
```

**Cost control.** The nightly job restores and saves the bundle cache with `actions/cache`, so captures whose sha256, model and prompt version are unchanged since the last run cost nothing; the capture spec freezes the page clock so rendered timestamps do not change the hash. Changing the model or prompt version re-reviews everything once (capped by `--max-reviews`).

## What it never does
- Never fails CI (binary exits 0; CI step `continue-on-error`).
- Never gates on appearance change — it warns and re-reviews; it does not pixel-diff-gate.
