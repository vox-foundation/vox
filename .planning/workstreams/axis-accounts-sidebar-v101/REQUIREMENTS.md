# Requirements — v10.1 Axis Accounts, external-booking-app-Style Sidebar & Account-Linked Telemetry

**Workstream:** `axis-accounts-sidebar-v101` · **Phases:** 598+ · **Research:** [research/SUMMARY.md](research/SUMMARY.md)

**Core decisions:** external-booking-app (`~/dev/external-booking-app/app/components/AppNav.tsx`) is the sidebar reference; sidebar is never fully hidden. Auth is a Vox-owned `VoxAuthProvider` trait with an always-on local offline profile and **direct OAuth** (Google, GitHub via system browser + RFC 8252 loopback PKCE; no Clerk). Email sign-in uses a vox-owned auth-relay contract (reference relay implemented in private `vox-ops`; vox never depends on vox-ops). Per-account local VoxDb; optional sync to vox-ops Postgres. Telemetry is opt-in, pseudonymous per account, governed by `telemetry-trust-ssot.md`. Account switch restarts daemons.

## v1 Requirements

### Sidebar (SIDE)
- [x] **SIDE-01**: User can drag the sidebar's edge separator to resize it, and it snaps to either the 56px icon rail or the full ~220px width on release.
- [x] **SIDE-02**: User can resize the sidebar from the keyboard (separator role with ARIA values; arrow keys/Enter) and toggle rail↔full by double-clicking the separator.
- [x] **SIDE-03**: User sees a single external-booking-app-style toggle (logo expands rail, chevron collapses full) and `Mod+B` toggles rail↔full with the same semantics; the hide/X button and floating restore pill are gone.
- [x] **SIDE-04**: User's previously persisted `hidden`/`default`/`wide` sidebar modes migrate to `rail`/`full` without loss, and the chosen width persists across restarts (contract `shell-persistence.v1.yaml` updated).
- [x] **SIDE-05**: User sees the sidebar follow the active theme (default, slate, travertine, contrast) because all colors come from theme tokens, not hardcoded hex.
- [x] **SIDE-06**: User sees a pinned account row at the sidebar bottom (avatar, name, provider) that opens an account menu (switch, add, settings, sign out) in both rail and full modes.

### Account Core (ACCT)
- [x] **ACCT-01**: User always has a local offline profile that works with no network, created automatically on first run.
- [x] **ACCT-02**: User's existing VoxDb data is adopted by the first local profile in place, with no data loss.
- [x] **ACCT-03**: User's private data (VoxDb, GUI preferences, conversations) is stored per account under `<data_dir>/accounts/<account_id>/` and is never visible from another account.
- [x] **ACCT-04**: User's session/refresh tokens are stored in the OS keychain (keyring platform features enabled) via Clavis, never in plaintext files or localStorage.
- [x] **ACCT-05**: User can add multiple accounts on one machine and switch the active account; GUI and CLI share one active-account pointer, and background daemons restart onto the new account.

### Sign-in (AUTH)
- [x] **AUTH-01**: User can sign in with Google via the system browser (loopback PKCE + state check); embedded-webview OAuth is never used.
- [x] **AUTH-02**: User can sign in with GitHub via the system browser (loopback PKCE), with device-flow fallback when no browser is available.
- [x] **AUTH-03**: User can sign in with email via a one-time code (primary) or magic link through the vox-owned auth-relay contract; email is hidden when no relay is configured.
- [x] **AUTH-04**: User stays signed in across restarts via refresh tokens with single-flight refresh shared by GUI and CLI; expired/revoked sessions fall back to a clear re-auth prompt.
- [x] **AUTH-05**: User can sign out of one account or all accounts, which revokes/deletes its tokens from the keychain.

### Surfaces (SURF)
- [x] **SURF-01**: User can sign in, add, switch and sign out from the GUI account menu and an Accounts section in Settings.
- [x] **SURF-02**: User can run `vox auth login|logout|whoami|switch|status` (gh-style multi-account, `--no-browser`, `VOX_ACCOUNT` override) with output matching GUI state.
- [x] **SURF-03**: User sees the real active identity everywhere the stub `get_identity_summary` was used (sidebar, status bar, MCP/`vox explain`).

### Telemetry (TELEM)
- [x] **TELEM-01**: User has one consent setting shared by GUI and CLI (GUI `gui.telemetry` wired to `vox-telemetry` ConsentState; no split-brain).
- [x] **TELEM-02**: User can opt each account into telemetry attributed to a random, rotatable pseudonymous account ID (never derived from email/provider subject); default is off.
- [x] **TELEM-03**: User revoking consent or rotating the ID purges the pending telemetry spool for that account.
- [x] **TELEM-04**: User can read the account-pseudonym policy in `telemetry-trust-ssot.md` and preview exactly what would be uploaded (`vox telemetry preview` / GUI).

### vox-ops Private Repo (OPS)
- [x] **OPS-01**: Operator's vox-ops ingest accepts and validates the pseudonymous account subject ID with contract parity checked by `vox ci cross-repo-parity`.
- [x] **OPS-02**: Operator's vox-ops storage matches the Postgres SSOT (`centralized-postgres-telemetry-vox-ops-ssot-2026.md`) or the SSOT is corrected to reflect reality — no drift.
- [x] **OPS-03**: User can opt into encrypted sync of account private data to vox-ops through a vox-owned sync contract (outbox, off by default) with no vox→vox-ops dependency.
- [x] **OPS-04**: Operator's vox-ops serves the reference email auth relay implementing the vox-owned auth-relay contract.

### End-to-End Verification (E2E)
- [x] **E2E-01**: Playwright specs cover sidebar drag/snap, keyboard resize, Mod+B, persistence migration and theme switching.
- [x] **E2E-02**: Playwright specs cover account flows (first-run local profile → add → switch → isolation check → sign out → offline) with mocked OAuth providers.
- [x] **E2E-03**: CLI integration tests cover `vox auth` flows and verify GUI/CLI share active-account state and per-account data isolation.
- [x] **E2E-04**: A documented manual/real-backend run verifies live Google, GitHub and email sign-in on a bundled build, plus telemetry upload attribution in vox-ops.

## Future Requirements
- Clerk (or other hosted IdP) as an additional `VoxAuthProvider`.
- Per-account telemetry dashboard in GUI.
- Organization/team accounts and shared workspaces.
- Per-repo `.vox/store.db` account scoping.

## Out of Scope
- Embedded-webview OAuth — blocked by Google, insecure.
- Telemetry IDs derived from email/provider subject — re-identification risk.
- Single shared DB with `account_id` columns — weaker isolation than per-account files.
- Any vox→vox-ops code dependency — violates standalone sovereignty.
- Fully hideable sidebar — user decision.

## Traceability
| REQ-ID | Phase | Status |
|--------|-------|--------|
| SIDE-01 | Phase 598 | Complete |
| SIDE-02 | Phase 598 | Complete |
| SIDE-03 | Phase 598 | Complete |
| SIDE-04 | Phase 598 | Complete |
| SIDE-05 | Phase 598 | Complete |
| SIDE-06 | Phase 600 | Complete |
| ACCT-01 | Phase 599 | Complete |
| ACCT-02 | Phase 599 | Complete |
| ACCT-03 | Phase 599 | Complete |
| ACCT-04 | Phase 599 | Complete |
| ACCT-05 | Phase 599 | Complete |
| AUTH-01 | Phase 601 | Complete |
| AUTH-02 | Phase 601 | Complete |
| AUTH-03 | Phase 602 | Complete |
| AUTH-04 | Phase 601 | Complete |
| AUTH-05 | Phase 601 | Complete |
| SURF-01 | Phase 600 | Complete |
| SURF-02 | Phase 600 | Complete |
| SURF-03 | Phase 600 | Complete |
| TELEM-01 | Phase 603 | Complete |
| TELEM-02 | Phase 603 | Complete |
| TELEM-03 | Phase 603 | Complete |
| TELEM-04 | Phase 603 | Complete |
| OPS-01 | Phase 603 | Complete |
| OPS-02 | Phase 603 | Complete |
| OPS-03 | Phase 604 | Complete |
| OPS-04 | Phase 602 | Complete |
| E2E-01 | Phase 598 | Complete |
| E2E-02 | Phase 601 | Complete |
| E2E-03 | Phase 600 | Complete |
| E2E-04 | Phase 604 | Complete |

**Coverage:** 31/31 v1 requirements mapped ✓
