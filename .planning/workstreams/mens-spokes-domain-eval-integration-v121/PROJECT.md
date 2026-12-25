# Project: MENS Domain-Aligned Evals, Oratio Lane & Orchestrator Integration (`v12.1`)

## Overview
Replace generic math-only `G5` curve gating with domain-aligned per-spoke `SuiteReport` progression, enable multi-rung relative promotion gates (`0.8B` through `27B`), make `oratio` a first-class trainable and gated spoke, upgrade `vox-arch` and `harness` corpora to guaranteed high-signal `70/20/10` datasets with diff-focus spans, wire all spokes cleanly into `DomainRouter`, `MensCatalog`, `ModelRegistry`, fast-apply, and `oratio_tools`, and prove measurable before/after accuracy via sequential Metal GPU canaries.

## Constraints
- Work exclusively in `/Users/brbrainerd/dev/_scratch/vox-docs-hakari-fix`.
- Never overwrite `~/Library/Application Support/vox/plugins/mens-candle-metal/0.6.0` or live-running `vox-ml-cli-gpu`.
- Strictly 1 Metal GPU job at a time.
- Never touch `contracts/eval/heldout-digests.v1.json`, `DEFAULT_MODEL_ID`, `agentic_default`, `strong_code_default`, or `mens/config/hub-cards.yaml`.
