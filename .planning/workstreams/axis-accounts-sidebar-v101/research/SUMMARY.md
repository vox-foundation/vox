# Project Research Summary

**Milestone:** v10.1 — Axis Accounts, external-booking-app-Style Sidebar & Account-Linked Telemetry (`axis-accounts-sidebar-v101`)
**Inputs:** [STACK.md](STACK.md), [FEATURES.md](FEATURES.md), [ARCHITECTURE.md](ARCHITECTURE.md), [PITFALLS.md](PITFALLS.md), [CONTEXT.md](CONTEXT.md)

## Executive Summary

Two independent tracks. (1) Sidebar: replace the 4-mode/3-button Sidebar with a external-booking-app-style 56↔220px rail that snaps via a far-left/edge pointer-capture drag separator, never hides, uses theme tokens, and pins an account row — no auth dependency, ships first. (2) Accounts: a new L3 crate `vox-account` owns a `VoxAuthProvider` trait with an always-on `LocalOfflineProvider` and a feature-gated `ClerkProvider` (Clerk as generic OIDC IdP driven from Rust via system browser + RFC 8252 loopback PKCE, reusing `vox-oauth-pkce`). Each account gets its own VoxDb directory; CLI and GUI share one active-account pointer. Telemetry gets a single consent SSOT (fix GUI split-brain) plus a per-account opt-in random pseudonymous subject ID. vox-ops sync is an optional, vox-owned HTTP contract with no reverse dependency.

## Key Findings

### Stack
- Add only `tauri-plugin-deep-link` 2.x + `tauri-plugin-single-instance` 2.x (vox-gui only). Reuse `vox-oauth-pkce`, reqwest 0.12, axum 0.8, jsonwebtoken 10, vox-secrets, vox-populi GitHub device flow.
- **Critical:** `keyring = "3"` resolves with no platform features (mock in-memory store). Enable `apple-native`, `windows-native`, `sync-secret-service` — Cargo.lock change, user review required.
- Email magic link only exists via Clerk (OTP primary for CLI); hide email when Clerk unconfigured. Google/GitHub need client secrets → new `SecretId`s.
- Do NOT add: `@clerk/clerk-react` in webview, community tauri clerk/oauth plugins, stronghold, embedded-webview OAuth, keyring 4, `oauth2` crate, reqwest 0.13 (aws-lc-rs), any vox→vox-ops dep, tokens in localStorage.
- Sidebar: hand-rolled ~60-line pointer-capture handle (react-resizable-panels ^4.22 already present but overkill for 2-state snap).

### Features
- Table stakes: rail↔expanded snap drag with keyboard/ARIA separator, double-click toggle, Mod+B toggle, persisted state with legacy `hidden`/`wide` migration, pinned account row/menu; sign-in/out, add account, switch, whoami in GUI and `vox auth login|logout|whoami|switch|status` (gh-style multi-account, `--no-browser` fallback, `VOX_ACCOUNT` override); per-account data isolation; offline local profile.
- Differentiators: per-account telemetry dashboard/preview, optional encrypted sync.
- Anti-features: embedded-webview OAuth, PII telemetry IDs, account_id columns sharing one DB.

### Architecture
- Canonical DB is `<data_dir>/vox.db` (`vox_config::paths`). Layout: `<data_dir>/accounts/index.toml` + `accounts/acc_<uuidv7>/{vox.db, session.sealed, telemetry-id}`. First local account adopts existing vox.db in place. `vox-config` resolves active pointer (vox-db stays independent). `VOX_DB_PATH` still wins.
- Sessions AEAD-sealed via vox-crypto; refresh tokens in Clavis keyring; single-flight refresh across GUI+CLI.
- Sync: outbox table + `contracts/accounts/sync.v1.schema.json`, off by default.
- Open: vault-key storage, daemon restart vs hot-swap on switch (recommend restart), per-repo `.vox/store.db` stays shared.

### Watch Out For
- Google blocks webview OAuth (`disallowed_useragent`); verify Clerk accepts dynamic loopback ports (spike before Clerk phase).
- Clerk session JWT ~60s — persist refresh/client token only.
- Email scanners prefetch magic links → OTP code primary; no tokens in `vox://` deep links.
- `vox-oauth-pkce/pkce.rs` imports `sha2` directly → route through `vox-crypto`.
- New TLS providers need user-authorized ledger entry; new crate needs layers.toml row + user sign-off.
- Revoking telemetry consent must purge spool; new taxonomy row for account pseudonym.
- Drag: end on `lostpointercapture`, rAF CSS var, persist on release.

## Implications for Roadmap

Suggested order (phases from 597):
1. **597 Sidebar** — external-booking-app rail, drag snap, tokens, account row slot, e2e (parallel-safe with 598).
2. **598 Account core** — `vox-account` crate, LocalOfflineProvider, registry, per-account DB resolution + migration, keyring features fix.
3. **599 Account surfaces** — Tauri commands, GUI account menu/switcher/settings, `vox auth` CLI, Playwright + CLI e2e on local/mock provider.
4. **600 Telemetry** — consent SSOT unification, per-account opt-in pseudonymous ID, vox-ops ingest accepts subject id, SSOT doc update.
5. **601 Clerk + OAuth** — loopback-port spike, ClerkProvider (Google, GitHub, email OTP/link), deep-link plugin, refresh single-flight.
6. **602 Optional sync** — vox-owned contract, outbox, vox-ops receiver (private repo), off by default.
7. **603 Hardening & E2E closure** — full GUI + CLI E2E across providers, docs, policy gates.

### Research Flags
- Clerk dynamic loopback redirect support — spike in 601.
- Postgres vs ClickHouse drift in vox-ops — reconcile in 602.

## Confidence Assessment
- Stack: medium-high (lockfile verified; vendor APIs need plan-time confirmation).
- Features: high. Architecture: medium-high. Pitfalls: high.

## Sources
See individual research files for URLs (Clerk OAuth/OIDC docs, RFC 8252, Tauri 2 plugin docs, keyring crate docs, gh CLI multi-account docs).
