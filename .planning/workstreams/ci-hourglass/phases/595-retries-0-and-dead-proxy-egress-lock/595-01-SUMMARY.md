# Phase 595 Summary — `retries = 0` & Dead-Proxy Egress Lock

**Completed:** 2026-12-05
**Commit:** `7d415e25c` (combined with Phase 596)
**Workstream:** `ci-hourglass` (`v9.10`)
**Requirements Closed:** `TOP-03`, `TOP-04`

## What Changed

1. **Zero-Retry Determinism Across Rust, Vitest & Playwright (`TOP-03`):**
   - Set `retries = 0` on `[profile.ci-gate]` in `.config/nextest.toml`.
   - Set `retry: 0` in `crates/vox-gui/ui/vitest.config.ts` and `retries: 0` in `crates/vox-gui/ui/playwright.config.ts`.
2. **Dead-Proxy Egress Lock in Runner Configs & CI (`TOP-04`):**
   - Baked `HTTPS_PROXY=http://127.0.0.1:9`, `HTTP_PROXY=http://127.0.0.1:9`, and `NO_PROXY=127.0.0.1,localhost` into `.config/nextest.toml` (`setup-scripts` / profile env), `crates/vox-gui/ui/vitest.config.ts`, and `.github/workflows/ci.yml` so offline unit/integration runs never leak keys or reach external LLM endpoints.
