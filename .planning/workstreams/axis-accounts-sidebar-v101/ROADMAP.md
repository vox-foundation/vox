# Roadmap: Vox

## v10.1 — Axis Accounts, Gigme-Style Sidebar & Account-Linked Telemetry

**Workstream:** `.planning/workstreams/axis-accounts-sidebar-v101/` · **Phases:** 598–604 · **Requirements:** [REQUIREMENTS.md](REQUIREMENTS.md) · **Research:** [research/SUMMARY.md](research/SUMMARY.md)

**Decision deltas vs research (authoritative):**
- **No Clerk.** Google + GitHub use direct OAuth via system browser + RFC 8252 loopback PKCE (reuse `vox-oauth-pkce`, routed through `vox-crypto` for hashing). GitHub keeps device-flow fallback.
- **Email** goes through a vox-owned auth-relay contract; the reference relay lives in private `~/dev/vox-ops`. vox never depends on vox-ops.
- **Optional sync and the vox-ops ingest change are in scope** (OPS-01..04).
- **Daemons restart on account switch** (no hot-swap).
- Sidebar (598) is independent of auth and runs in parallel with account core (599).
- Loopback-redirect + keyring spike runs first inside 599 to de-risk everything downstream.

## Phases

- [x] **Phase 598: Gigme-Style Sidebar** - Drag-snap rail↔full sidebar, keyboard/ARIA, Mod+B, theme tokens, persistence migration, Playwright coverage
- [x] **Phase 599: Account Core & Keychain Spike** - Spike loopback redirect + native keyring, then `vox-account` with local offline profile, per-account data dirs, active-account pointer, daemon restart on switch
- [x] **Phase 600: Account Surfaces (GUI + CLI)** - Account row/menu, Settings Accounts section, `vox auth` CLI, real identity replacing stub, CLI integration tests
- [x] **Phase 601: Direct OAuth Sign-In (Google & GitHub)** - System-browser loopback PKCE, GitHub device fallback, refresh single-flight, sign-out/revocation, mocked-provider E2E
- [x] **Phase 602: Email Sign-In via Auth Relay** - vox-owned auth-relay contract, OTP primary + magic link, reference relay in vox-ops
- [x] **Phase 603: Account-Linked Telemetry** - Consent SSOT, per-account pseudonymous opt-in ID, spool purge, preview, vox-ops ingest + storage SSOT reconciliation
- [x] **Phase 604: Optional Sync & Live Verification** - Encrypted opt-in sync contract to vox-ops, real-backend sign-in + telemetry attribution run

## Phase Details

### Phase 598: Gigme-Style Sidebar
**Goal**: User has a Gigme-style sidebar that snaps between a 56px icon rail and ~220px full width, is never fully hidden, follows the theme, and remembers its state.
**Depends on**: Nothing
**Requirements**: SIDE-01, SIDE-02, SIDE-03, SIDE-04, SIDE-05, E2E-01
**Success Criteria** (what must be TRUE):
  1. Dragging the separator and releasing snaps the sidebar to rail (56px) or full (~220px); double-click on the separator toggles between them.
  2. With keyboard focus on the separator (role=separator, ARIA values), arrow keys/Enter resize/toggle, and `Mod+B` toggles rail↔full; the hide/X button and floating restore pill no longer exist.
  3. A user with a persisted `hidden`/`default`/`wide` mode relaunches into the equivalent `rail`/`full` mode, and the chosen width survives restart (`shell-persistence.v1.yaml` updated).
  4. Switching among default, slate, travertine and contrast themes recolors the sidebar with no hardcoded hex remaining.
  5. Playwright specs for drag/snap, keyboard resize, Mod+B, persistence migration and theme switching pass.
**Plans**: TBD
**UI hint**: yes

### Phase 599: Account Core & Keychain Spike
**Goal**: User always has a working local offline profile with isolated per-account data, and can hold multiple accounts on one machine with a shared active-account pointer; tokens are safe in the OS keychain.
**Depends on**: Nothing
**Requirements**: ACCT-01, ACCT-02, ACCT-03, ACCT-04, ACCT-05
**Success Criteria** (what must be TRUE):
  1. Spike result recorded first: a dynamic-port `127.0.0.1` loopback redirect round-trips for Google and GitHub test clients, and `keyring` with `apple-native`/`windows-native`/`sync-secret-service` stores and reads a secret from the real OS keychain (Cargo.lock change user-approved).
  2. On first run (no network) a local offline profile is created automatically and the existing `<data_dir>/vox.db` is adopted in place with all prior data intact.
  3. Each account's VoxDb, GUI preferences and conversations live under `<data_dir>/accounts/<account_id>/`, and data created in one account is not visible from another.
  4. User can create a second account and switch; GUI and CLI resolve the same active account, and background daemons restart onto the new account.
  5. Session/refresh material is present only in the OS keychain via Clavis — no plaintext token files or localStorage entries exist.
**Plans**: TBD

### Phase 600: Account Surfaces (GUI + CLI)
**Goal**: User can see and manage accounts from the sidebar, Settings and the `vox auth` CLI, with identical state everywhere.
**Depends on**: Phase 598 (account row slot), Phase 599
**Requirements**: SIDE-06, SURF-01, SURF-02, SURF-03, E2E-03
**Success Criteria** (what must be TRUE):
  1. A pinned account row (avatar, name, provider) sits at the sidebar bottom in both rail and full modes and opens a menu with switch, add, settings and sign out.
  2. User can add, switch and sign out accounts from the account menu and from a Settings → Accounts section.
  3. `vox auth login|logout|whoami|switch|status` (with `--no-browser` and `VOX_ACCOUNT` override) reports the same active account and list the GUI shows.
  4. Sidebar, status bar and MCP/`vox explain` show the real active identity; no caller of the stub `get_identity_summary` remains.
  5. CLI integration tests pass for `vox auth` flows, GUI/CLI shared active-account state, and per-account data isolation.
**Plans**: TBD
**UI hint**: yes

### Phase 601: Direct OAuth Sign-In (Google & GitHub)
**Goal**: User can sign in with Google or GitHub through the system browser, stay signed in across restarts, and sign out cleanly.
**Depends on**: Phase 599 (spike + keychain), Phase 600 (surfaces)
**Requirements**: AUTH-01, AUTH-02, AUTH-04, AUTH-05, E2E-02
**Success Criteria** (what must be TRUE):
  1. "Sign in with Google" opens the system browser, completes loopback PKCE with state verification, and the new account appears active; no embedded-webview OAuth path exists.
  2. "Sign in with GitHub" works the same way, and with no browser available (`--no-browser`) the device-flow code path completes sign-in.
  3. After restarting GUI and CLI, the user is still signed in; concurrent GUI+CLI refresh results in a single refresh call, and a revoked/expired session shows a clear re-auth prompt instead of failing silently.
  4. Signing out of one account or all accounts revokes the tokens and removes them from the keychain.
  5. Playwright specs pass for first-run local profile → add → switch → isolation check → sign out → offline, using mocked OAuth providers.
**Plans**: TBD
**UI hint**: yes

### Phase 602: Email Sign-In via Auth Relay
**Goal**: User can sign in with email using a one-time code (or magic link) through a vox-owned relay contract served by vox-ops.
**Depends on**: Phase 601 (session/refresh plumbing); vox-ops work is in the private repo
**Requirements**: AUTH-03, OPS-04
**Success Criteria** (what must be TRUE):
  1. With a relay configured, user enters an email, receives a one-time code, enters it, and is signed in (CLI and GUI); magic link also completes sign-in without putting tokens in `vox://` deep links.
  2. With no relay configured, the email sign-in option is hidden in GUI and CLI.
  3. The vox-owned auth-relay contract lives in the vox repo, and the vox-ops reference relay implements it with no vox→vox-ops code dependency.
**Plans**: TBD
**UI hint**: yes

### Phase 603: Account-Linked Telemetry
**Goal**: User controls telemetry with one consent setting and can opt each account into pseudonymous attribution that vox-ops ingests and stores per the SSOT.
**Depends on**: Phase 599, Phase 600
**Requirements**: TELEM-01, TELEM-02, TELEM-03, TELEM-04, OPS-01, OPS-02
**Success Criteria** (what must be TRUE):
  1. Changing consent in the GUI is reflected by `vox telemetry` in the CLI and vice versa (GUI `gui.telemetry` wired to `vox-telemetry` ConsentState).
  2. Telemetry is off by default per account; opting in attributes events to a random pseudonymous ID unrelated to email/provider subject, and the user can rotate it.
  3. Revoking consent or rotating the ID empties that account's pending telemetry spool.
  4. `telemetry-trust-ssot.md` documents the account-pseudonym policy, and `vox telemetry preview` / the GUI show exactly what would be uploaded.
  5. vox-ops ingest accepts and validates the pseudonymous subject ID (`vox ci cross-repo-parity` green), and vox-ops storage matches the Postgres SSOT doc (or the doc is corrected) with no drift.
**Plans**: TBD
**UI hint**: yes

### Phase 604: Optional Sync & Live Verification
**Goal**: User can opt into encrypted sync of account data to vox-ops, and the whole milestone is proven on real providers and a bundled build.
**Depends on**: Phase 601, Phase 602, Phase 603
**Requirements**: OPS-03, E2E-04
**Success Criteria** (what must be TRUE):
  1. Sync is off by default; when the user opts in, account private data is encrypted client-side and delivered via the outbox through a vox-owned sync contract, and vox builds/runs with vox-ops absent.
  2. Disabling sync stops outbound delivery; the vox repo has no code dependency on vox-ops.
  3. A documented manual run on a bundled build shows live Google, GitHub and email sign-in succeeding and an opted-in account's telemetry arriving in vox-ops under its pseudonymous ID.
**Plans**: TBD

## Dependencies & Parallelism

```
598 Sidebar ─────────────┐
                         ├─> 600 Surfaces ─> 601 OAuth ─> 602 Email ─┐
599 Account core+spike ──┘          └──────> 603 Telemetry ──────────┼─> 604 Sync & live verify
```

- 598 ∥ 599 (no shared files: GUI shell vs new `vox-account` crate/vox-config).
- 603 ∥ 601/602 after 600 (telemetry touches `vox-telemetry`/vox-ops ingest, not auth providers).
- Gated items needing user sign-off: keyring platform features (Cargo.lock), new `vox-account` crate (layers.toml row), new `SecretId`s for Google/GitHub client secrets, any TLS-provider ledger entry.

## Progress

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 598. Gigme-Style Sidebar | 1/1 | Complete | 2026-12-06 |
| 599. Account Core & Keychain Spike | 1/1 | Complete | 2026-12-06 |
| 600. Account Surfaces (GUI + CLI) | 1/1 | Complete | 2026-12-06 |
| 601. Direct OAuth Sign-In | 1/1 | Complete | 2026-12-06 |
| 602. Email Sign-In via Auth Relay | 1/1 | Complete | 2026-12-06 |
| 603. Account-Linked Telemetry | 1/1 | Complete | 2026-12-06 |
| 604. Optional Sync & Live Verification | 1/1 | Complete | 2026-12-06 |
