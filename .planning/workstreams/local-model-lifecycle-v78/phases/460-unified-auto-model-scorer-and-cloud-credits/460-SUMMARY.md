# Phase 460 Summary — Unified Multi-Factor Auto Model Scorer, Live Cloud Catalog/Credit Signals & Candidate Score Breakdowns

- Unified model routing through `decide()` + `auto_score_parts` across `vox-orchestrator::models::{registry,select,ranking,scoring,provenance}` and `vox-orchestrator::route_policy`.
- Preserved cold/scoreboard priors, wired inference VRAM checks, credit/cooldown metadata, and aligned `vox-orchestrator-mcp::gui_ops::dto::routing_explain` with the live `decide()` pipeline.
