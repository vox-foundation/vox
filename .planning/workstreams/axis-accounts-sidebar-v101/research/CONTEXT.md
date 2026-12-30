# v10.1 Research Context — Axis Accounts, external-booking-app-Style Sidebar & Account-Linked Telemetry

Workstream: `axis-accounts-sidebar-v101`. Phases start at 597. Brownfield (Vox Rust workspace + Tauri 2 `vox-gui`, React UI in `crates/vox-gui/ui`).

## User decisions (locked)
- Sidebar: model on external-booking-app (`~/dev/external-booking-app/app/components/AppNav.tsx`: 56px icon rail ↔ 220px, logo button expands, ChevronLeft collapses, `--bg-nav`/`--text-nav`/`--text-nav-dim`/`--border-subtle` tokens, pinned account row at bottom). Far-left drag bar snaps between icon rail and full width. **Never fully hidden** (remove hide/X + restore pill).
- Sign-in providers: Google, GitHub, Email magic link.
- Auth backend: **Clerk as an optional provider behind a Vox auth trait**; a local offline profile always works without network.
- Data: local VoxDb per account (+ per-account prefs) with **optional** sync to vox-ops Postgres. Sovereignty rule: vox must never depend on vox-ops (`vox ci standalone-sovereignty`).
- Telemetry: opt-in pseudonymous per-account ID governed by `docs/src/architecture/telemetry-trust-ssot.md`.
- Must work with any account, multi-account per machine, GUI and `vox` CLI, end-to-end tested.

## Current state (survey 2026-12-06)
- Sidebar `crates/vox-gui/ui/src/components/layout/Sidebar.tsx` (687 LoC): modes hidden/rail/default/wide {0,64,208,252}px; three header buttons (lucide ChevronsLeft/Right + custom Icon.close "Hide"); floating "Sidebar ›" restore pill; Mod+B cycles differently; hardcoded hex colors (ignores slate/contrast token themes in `src/styles/tokens*.generated.css`); duplicate hidden state (L209-259); identity footer = hardcoded "V" avatar + `get_identity_summary`. Persistence `vox_sidebar_mode` (`lib/shellPersistence.ts`, `contracts/gui/shell-persistence.v1.yaml`). AppShell forces rail <960px. No drag handle, no e2e for sidebar.
- Accounts: `crates/vox-gui/src/commands/identity.rs` stub returns `$USER@vox`. `crates/vox-identity` = machine/node Ed25519 identity (`~/.vox/identity.key.enc`), not users. `crates/vox-oauth-pkce` = OpenRouter key provisioning only. GitHub device flow in `crates/vox-populi/src/pairing/device_flow.rs` (mesh pairing). Secrets `VoxGithubOauthClientId/Token` in `crates/vox-secrets/src/spec/registry/identity.rs`. vox-db `crates/vox-db/src/schema/domains/foundation.rs`: `users`, `node_identities(account_id)`, `user_preferences`, `account_config` exist but nothing writes users; no sessions/oauth tables; VoxDb is per-machine `~/.vox/db/`. No Clerk/Google anywhere. No login/logout/switch UI.
- vox-ops (private, `~/dev/vox-ops`): `crates/vox-ops-telemetry-ingest` (ClickHouse, `TelemetryEvent{event_name,session_id,client_id,ts,properties}`), bearer token; no identity services. Postgres SSOT doc (`docs/src/architecture/centralized-postgres-telemetry-vox-ops-ssot-2026.md`) drifted from code.
- Telemetry: `crates/vox-telemetry/src/config.rs` ConsentState in `~/.config/vox/remote-consent`, `install_id`, `install_salt`. GUI `gui.telemetry` pref not wired to remote consent (split-brain).
- E2E: Playwright `crates/vox-gui/ui/playwright.config.ts`, Tauri mocks `e2e/lib/tauriMock*.ts` (`tauriMockShared.ts` mocks identity), `e2e/real-backend/`.

## Repo policy constraints
- Secrets only via `vox_secrets::resolve_secret` (Clavis); app crypto only via `vox-crypto`.
- New deps need Cargo.lock review; transport crypto providers ledgered (`contracts/crypto/transport-providers.v1.json`).
- Automation glue in `.vox` only. LLM calls via facade (not relevant here).
