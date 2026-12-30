# Architecture Research — v10.1 Axis Accounts, external-booking-app-Style Sidebar & Account-Linked Telemetry

**Domain:** Multi-account identity + per-account local data in a sovereign Rust/Tauri desktop app and CLI
**Researched:** 2026-12-06
**Confidence:** HIGH for crate placement/data layout (verified against `layers.toml`, `vox-db`, `vox-telemetry`, `vox-gui` source); MEDIUM for Clerk desktop flow (Clerk-as-OAuth-IdP + PKCE is the documented path for non-JS clients, but needs a spike); MEDIUM for secret storage of per-account refresh tokens (Clavis has a static `SecretId` enum, no per-account dynamic keys).

## Verified facts the design relies on

| Fact | Source |
|------|--------|
| Layers: L5 may depend on L0..L4; **within-layer deps allowed**; lower→higher is an inversion | `docs/src/architecture/layers.toml` header |
| `vox-crypto`, `vox-secrets`, `vox-identity`, `vox-telemetry`, `vox-http-client` = L1; `vox-config` = L2; `vox-db`, `vox-oauth-pkce`, `vox-populi` = L3; `vox-cli`, `vox-gui` = L5 | `layers.toml` L172-305 |
| Canonical VoxDb is **not** `~/.vox/db/`: resolution is `VOX_DB_URL`+token → replica → `VOX_DB_PATH` → `vox_config::paths::default_db_path()` (`<data_dir>/vox.db`) | `crates/vox-db/src/canonical_store.rs` L14-16, `config.rs` L163-187 |
| Repo-backed GUI/MCP flows use the per-repo **workspace journey store** `.vox/store.db`, not the canonical DB | `crates/vox-db/src/lib.rs` L28, `vox-gui/src/commands/gui_db_pool.rs` `connect_workspace` |
| `users`, `node_identities(account_id)`, `user_preferences(user_id,key)`, `account_config(account_id,key)` exist; no writer | `crates/vox-db/src/schema/domains/foundation.rs` |
| `get_identity_summary` returns `$USER@vox` | `crates/vox-gui/src/commands/identity.rs` |
| `vox-oauth-pkce` = provider-agnostic `pkce` core + `openrouter` driver, loopback axum server, reqwest; already consumed by `vox-gui/src/commands/oauth.rs` | `crates/vox-oauth-pkce/src/{pkce,openrouter}.rs` |
| Remote consent is a machine-wide file `~/.config/vox/remote-consent`; `install_id`/`install_salt` likewise | `crates/vox-telemetry/src/config.rs` L225-320 |
| Sovereignty gate: `vox_repository::verify_standalone_sovereignty` (no vox-ops dep, offline-safe telemetry, self-contained vox-gui) | `crates/vox-cli/src/commands/ci/run_body.rs` L1207 |
| `vox-telemetry-otlp` may only be depended on by surfaces | `layers.toml` L578-586 |

## Standard Architecture

### System Overview

```
┌──────────────────────────── L5 Surfaces ─────────────────────────────────┐
│ vox-gui (Tauri)                                  vox-cli                 │
│  commands/accounts.rs (NEW)                       `vox account …` (NEW)  │
│  commands/identity.rs (MOD → active account)      global --account /     │
│  commands/preferences.rs (MOD → per-account)      VOX_ACCOUNT (NEW)      │
│  GuiDbPool (MOD → swappable on switch)                                    │
│  UI: Sidebar/AppNav rewrite, AccountRow, AccountMenu, AccountProvider     │
│  registers telemetry subject (vox-telemetry-otlp stays surface-only)      │
├──────────────────────────── L3 Runtimes ─────────────────────────────────┤
│ vox-account (NEW, L3)                                                     │
│  ├ provider.rs   trait VoxAuthProvider                                    │
│  ├ local.rs      LocalOfflineProvider  (always available, no network)     │
│  ├ clerk.rs      ClerkProvider  [feature "clerk"]  → vox-oauth-pkce       │
│  ├ registry.rs   AccountRegistry (index.toml, active pointer, CRUD)       │
│  ├ session.rs    sealed session blobs (vox-crypto AEAD)                   │
│  ├ store.rs      open per-account VoxDb, write users/user_preferences     │
│  ├ telemetry_id  per-account pseudonymous subject id                      │
│  └ sync.rs       trait SyncTarget + HttpSyncTarget [feature "sync"]       │
│ vox-oauth-pkce (MOD: add `clerk` driver; generalize token exchange)       │
│ vox-db (MOD: account-aware canonical resolution; new tables)              │
├──────────────────────────── L2 Domain ───────────────────────────────────┤
│ vox-config::paths (MOD: accounts_dir(), account_dir(id),                  │
│                    active_account_id() reading index.toml — pure file IO) │
├──────────────────────────── L1 Primitives ───────────────────────────────┤
│ vox-secrets (MOD: new SecretIds)  vox-crypto (unchanged API: AEAD, BLAKE3)│
│ vox-identity (unchanged: machine node key; linked via node_identities)    │
│ vox-telemetry (MOD: set_subject_id(Option<String>); consent stays here)   │
└───────────────────────────────────────────────────────────────────────────┘
        ▲ optional, off by default, HTTP+JSON contract only
┌───────┴──────── ~/dev/vox-ops (private, separate repo) ──────────────────┐
│ account-sync ingest → Postgres; telemetry-ingest (ClickHouse) existing    │
│ implements contracts/accounts/sync.v1.schema.json — vox never links it    │
└───────────────────────────────────────────────────────────────────────────┘
```

### Component Responsibilities

| Component | Responsibility | New / Modified |
|-----------|----------------|----------------|
| `vox-account` (L3) | Account model, auth trait + providers, registry, per-account DB open, session sealing, telemetry subject id, optional sync client | **NEW crate** (needs `layers.toml` row, `where-things-live.md` row, Cargo.lock review) |
| `vox-config::paths` | Pure path helpers + reading the active-account pointer so `vox-db` can resolve without depending on `vox-account` | MOD |
| `vox-db` | `DbConfig::resolve_canonical` consults active account (after explicit `VOX_DB_PATH`); new tables `auth_sessions_meta`, `account_sync_outbox`, `account_links` | MOD |
| `vox-oauth-pkce` | Add `clerk` driver (authorize → loopback → token → userinfo); refactor shared exchange out of `openrouter` | MOD |
| `vox-secrets` | `VoxClerkFrontendApi`, `VoxClerkOauthClientId` (public PKCE client, not secret but configurable), `VoxAccountVaultKey`, `VoxOpsSyncToken` | MOD (registry + `secrets-parity`) |
| `vox-telemetry` | `set_subject_id` / `subject_id()` process-global; consent semantics unchanged (machine-wide gate AND per-account opt-in) | MOD |
| `vox-gui` `commands/accounts.rs` | `accounts_list`, `account_active`, `account_create_local`, `account_sign_in{provider}`, `account_sign_out`, `account_switch`, `account_remove`, `account_link_cloud`; emits `account://changed` | NEW |
| `vox-gui` `identity.rs` / `preferences.rs` / `GuiDbPool` | Derive footer from active account; prefs read/write `user_preferences` of active account; pool held in `RwLock<Option<Arc<VoxDb>>>` and rebuilt on switch | MOD |
| `vox-cli` | `vox account {list,whoami,create --local,login [--provider clerk],logout,switch,remove}`; global `--account <id|email>` + `VOX_ACCOUNT` | MOD (+ catalog regen via `vox ci command-sync`) |
| UI `Sidebar.tsx` → AppNav pattern | 56px rail ↔ 220px full, drag bar snapping, never hidden, token colors, pinned `AccountRow` | MOD (major rewrite) |
| UI `AccountProvider` + `AccountMenu` | React context fed by Tauri commands + `account://changed`; menu = switch / add / sign out / manage | NEW |
| `contracts/gui/shell-persistence.v1.yaml` | `vox_sidebar_mode` ∈ {rail, full} + `vox_sidebar_width`; migrate `hidden`→`rail`, `default|wide`→`full` | MOD |
| `contracts/accounts/sync.v1.schema.json` | Wire contract for optional vox-ops sync (vox owns the schema; vox-ops conforms) | NEW |

## Recommended Project Structure

```
crates/vox-account/
├── Cargo.toml          # features: default = [], clerk = ["dep:vox-oauth-pkce"], sync = ["dep:vox-http-client"]
└── src/
    ├── lib.rs          # AccountId, AccountSummary, AccountKind{Local,Clerk}, re-exports
    ├── provider.rs     # trait VoxAuthProvider + ProviderId + AuthOutcome + errors
    ├── local.rs        # LocalOfflineProvider
    ├── clerk.rs        # ClerkProvider (cfg(feature="clerk"))
    ├── registry.rs     # AccountRegistry: index.toml read/write, atomic rename, file lock
    ├── session.rs      # SealedSession (vox-crypto ChaCha20-Poly1305)
    ├── store.rs        # open_account_db(id), upsert users row, prefs helpers
    ├── telemetry_id.rs # per-account random subject id
    └── sync.rs         # trait SyncTarget, NoopSync, HttpSyncTarget (cfg(feature="sync"))

<data_dir>/                       # vox_config::paths::data_dir()
├── vox.db                        # legacy canonical DB → adopted by the first local account (not moved)
└── accounts/
    ├── index.toml                # schema_version, active = "<id>", [[account]] id/kind/label/email/db_path/created_at
    └── <account_id>/             # account_id = "acc_<uuidv7>" (never the Clerk user id)
        ├── vox.db                # per-account canonical VoxDb (users, user_preferences, account_config, outbox…)
        ├── session.sealed        # Clerk refresh/access tokens, AEAD-sealed; absent for local accounts
        └── telemetry-id          # random UUID, per account, only used when opted in
```

### Structure Rationale

- **One crate at L3**: needs `vox-db` (L3) and `vox-oauth-pkce` (L3) — within-layer deps are legal; putting the trait lower (L2) would force a split crate for no consumer benefit (only L5 surfaces consume it). Feature-gate `clerk`/`sync` so offline builds carry no network auth code.
- **Active-pointer reading in `vox-config`** avoids a `vox-db → vox-account` edge (same layer is legal, but `vox-db` has fan-in 27+ and must stay lean; `forbidden_deps` precedent).
- **Account id ≠ provider subject**: lets a local account later *link* to Clerk without renaming directories, keeps telemetry unlinkable to Clerk IDs.
- **Legacy adoption, no file move**: first run creates `acc_…` local account whose `db_path` points at existing `<data_dir>/vox.db` — zero data migration risk, rollback = delete `accounts/`.

## Architectural Patterns

### Pattern 1: Provider trait with an always-available offline implementation

**What:** Auth is a capability, not a precondition. `LocalOfflineProvider` is compiled unconditionally and is the default; Clerk is an optional provider that *upgrades* or *links* an account.

```rust
#[async_trait::async_trait]
pub trait VoxAuthProvider: Send + Sync {
    fn id(&self) -> ProviderId;                       // "local" | "clerk"
    fn requires_network(&self) -> bool;
    fn methods(&self) -> &[SignInMethod];             // Local | Google | GitHub | EmailLink
    async fn sign_in(&self, req: SignInRequest) -> Result<AuthOutcome, AuthError>;
    async fn refresh(&self, s: &SealedSession) -> Result<AuthOutcome, AuthError>; // local: no-op Ok
    async fn sign_out(&self, s: &SealedSession) -> Result<(), AuthError>;         // best-effort revoke
    async fn profile(&self, s: &SealedSession) -> Result<ProviderProfile, AuthError>;
}

pub struct AuthOutcome { pub subject: String, pub email: Option<String>,
                         pub display_name: String, pub avatar_url: Option<String>,
                         pub session: Option<SealedSession>, pub expires_at: Option<DateTime<Utc>> }
```

**Trade-offs:** + no network ever required, + Clerk replaceable (Auth0/self-hosted OIDC later = new impl); − two code paths to test (mitigate with a shared conformance test suite run against both + a fake OIDC server).

### Pattern 2: Clerk as an OAuth 2.0 / OIDC IdP via loopback PKCE (no Clerk JS in the webview)

**What:** Use Clerk's OAuth-application ("Clerk as IdP") endpoints with a public client + PKCE through the existing `vox-oauth-pkce` loopback server (RFC 8252). Google/GitHub/email-magic-link are configured in the Clerk dashboard and presented on Clerk's hosted sign-in page in the system browser; Vox never sees provider credentials.

**Why not `@clerk/clerk-react` in Tauri:** cookie/origin model assumes a web origin (`tauri://` breaks dev-browser handshake), puts session state in the webview where the CLI can't reach it, and makes GUI and CLI diverge. Loopback PKCE works identically for `vox account login` and the GUI.

**Token validation:** call `/oauth/userinfo` with the access token over TLS instead of verifying JWTs locally — avoids adding an RSA/JWT crate (app crypto must go through `vox-crypto`, which has no RSA; a new crate also risks a transport-provider ledger entry). Revisit only if offline token validation becomes a requirement.

**Trade-offs:** + one flow for GUI and CLI, + no new crypto deps; − requires spike to confirm Clerk OAuth app supports loopback redirect URIs with arbitrary ports (fallback: fixed port range registered in Clerk).

### Pattern 3: Account-scoped DB resolution with explicit-override precedence

Resolution order (extends `DbConfig::resolve_canonical`):
1. `VOX_DB_URL`+token / `VOX_DB_PATH` (explicit; unchanged — keeps CI/tests deterministic)
2. `--account`/`VOX_ACCOUNT` → `index.toml` entry `db_path`
3. `index.toml` `active` → its `db_path`
4. `vox_config::paths::default_db_path()` (no accounts dir yet → behaves exactly as today)

Workspace journey store (`.vox/store.db`, per repo) stays **shared** across accounts in v10.1; rows written there get no account column. Flag for PITFALLS: two accounts on one repo see the same journey history.

### Pattern 4: Pseudonymous per-account telemetry subject, double-gated

- Upload allowed iff `vox_telemetry::is_remote_allowed()` (machine master + machine consent, unchanged) **AND** the active account's `account_config['telemetry.remote'] == "granted"`.
- Subject id = random UUID in `accounts/<id>/telemetry-id`, generated on opt-in, deleted/rotated on opt-out. Never derived from email or Clerk subject → nothing to join against vox-ops Postgres account rows. Surfaces call `vox_telemetry::set_subject_id(Some(..))` on startup/switch; OTLP projection hashes it with `install_salt` like session suffixes.
- Fix existing split-brain: GUI `gui.telemetry` pref writes through `set_remote_consent` (machine) and the account flag (account) in one command.
- Update `docs/src/architecture/telemetry-trust-ssot.md` (new field = schema change requiring taxonomy allowlist entry in `vox-telemetry-otlp` redaction guard).

### Pattern 5: Sovereign optional sync via owned contract + outbox

- Per-account DB gets `account_sync_outbox(seq, table, pk, op, payload_json, created_at, acked_at)` populated by `store.rs` writes on synced tables (prefs, account_config — start small).
- `SyncTarget` trait in `vox-account`; `NoopSync` default; `HttpSyncTarget` behind `sync` feature + config `accounts.sync.endpoint` + Clavis `VoxOpsSyncToken`. Auth to vox-ops = Clerk session token forwarded (vox-ops verifies JWT server-side — the right place for JWKS).
- Schema lives in vox repo `contracts/accounts/sync.v1.schema.json`; vox-ops consumes it. No vox-ops crate, URL default, or build dep → `vox ci standalone-sovereignty` stays green. Add an assertion there that `vox-account` has no default endpoint.

## Data Flow

### Sign-in (Clerk), identical for GUI and CLI

```
GUI AccountMenu "Sign in with Google"      CLI `vox account login --provider clerk`
          │ invoke account_sign_in                       │
          └──────────────► vox-account::ClerkProvider ◄──┘
                  │ resolve_secret(VoxClerkFrontendApi / ClientId)
                  │ vox-oauth-pkce: loopback 127.0.0.1:<port>, open system browser
                  ▼
        Clerk hosted page (Google | GitHub | email link) → redirect ?code&state
                  │ token exchange (PKCE verifier) → access+refresh
                  │ GET /oauth/userinfo → subject,email,name,avatar
                  ▼
        AccountRegistry: find by (provider, subject) in account_links
           ├ exists → mark active
           └ new    → create acc_<uuidv7>/, open vox.db, upsert users row,
                       link node_identities(node_id → account_id) from vox-identity
        SealedSession → accounts/<id>/session.sealed (vox-crypto AEAD, key = VoxAccountVaultKey)
                  ▼
        GUI: emit account://changed → GuiDbPool swap → AccountProvider rerender
        CLI: print whoami
```

### Switch account

`account_switch(id)` → registry writes `active` (atomic rename + file lock, so a concurrent CLI sees either old or new) → GUI drops old `Arc<VoxDb>`, opens new → `set_subject_id` → emit `account://changed` → UI reloads prefs/state. CLI processes resolve per invocation (no long-lived state). Running daemons (orchestrator/MCP) keep their account until restart in v10.1 — surface a "restart daemon to apply" notice (flag for PITFALLS).

### UI state

```
Tauri commands + account://changed
          ↓
AccountProvider (React context: accounts[], active, status)
          ↓
Sidebar AccountRow / AccountMenu / Settings › Accounts
Shell layout (sidebar mode/width) → localStorage via shellPersistence (per machine, not per account)
Feature prefs → preferences commands → active account's user_preferences
```

## Build Order (phases from 597)

| # | Phase | Depends on | Why this order |
|---|-------|-----------|----------------|
| 597 | Sidebar shell rewrite (AppNav rail↔full, drag bar, never hidden, tokens, persistence migration, Playwright sidebar e2e). AccountRow renders existing `get_identity_summary` | — | Pure UI, independent; delivers visible value and the slot accounts plug into |
| 598 | `vox-config` account paths + `vox-account` crate: trait, `LocalOfflineProvider`, `AccountRegistry`, legacy adoption, account-aware `DbConfig` resolution, new tables; layers/where-things-live rows | — (parallel with 597) | Foundation every later phase uses; fully offline-testable |
| 599 | Surfaces on local provider: GUI `accounts.rs`, pool swap, identity/prefs rewire, AccountMenu; CLI `vox account …` + `--account`; Tauri mocks + e2e for create/switch/remove | 597, 598 | Proves multi-account end to end before any network |
| 600 | Telemetry: per-account subject id, double gate, consent split-brain fix, SSOT + redaction allowlist update | 599 | Small, policy-heavy; must precede Clerk so cloud accounts launch with correct consent |
| 601 | Clerk provider: spike loopback redirect, `vox-oauth-pkce` clerk driver, SecretIds, sealed sessions, link local→Clerk, fake-OIDC conformance tests, real-backend e2e behind a flag | 598, 599 | Highest external risk isolated late, after offline path is solid |
| 602 | Optional vox-ops sync: contract, outbox, `HttpSyncTarget` (feature-gated); vox-ops ingest implemented in `~/dev/vox-ops` separately | 601 | Strictly optional; sovereignty gate assertion added here |
| 603 | Hardening: cross-surface e2e (GUI+CLI same account), sovereignty/arch/secrets gates, docs (SSOT page for accounts) | all | Milestone verification |

## Integration Points

### External

| Service | Integration | Notes |
|---------|-------------|-------|
| Clerk | OAuth2/OIDC IdP, public client + PKCE, loopback redirect, `/oauth/userinfo` | Optional; dashboard enables Google, GitHub, email link. Spike redirect-port rules |
| vox-ops | HTTP JSON per `contracts/accounts/sync.v1.schema.json` | Off by default; no compile/runtime dependency |

### Internal boundaries

| Boundary | Communication | Notes |
|----------|---------------|-------|
| vox-gui/vox-cli ↔ vox-account | direct Rust API | Only L5 consumers |
| vox-account ↔ vox-db | `VoxDb::connect(DbConfig::local(path))` + store fns | within L3 |
| vox-db ↔ accounts index | via `vox-config::paths::active_account_id()` | no vox-db→vox-account edge |
| vox-account ↔ vox-identity | read node id to fill `node_identities.account_id` | machine key stays machine-scoped; one node ↔ many accounts |
| vox-account ↔ vox-telemetry | `set_subject_id`; read `is_remote_allowed` | no L1→L3 inversion |
| UI ↔ backend | Tauri commands + `account://changed` event | register in `main.rs` `generate_handler!`; add to `tauriMockShared.ts` |

## Anti-Patterns

- **Clerk SDK in the webview as the source of truth** — CLI can't share it; breaks offline. Use loopback PKCE in Rust.
- **Using the Clerk user id (or email hash) as directory name / telemetry id** — leaks identity into paths and makes telemetry joinable. Use `acc_<uuidv7>` + random telemetry id.
- **Moving the legacy `vox.db` on first run** — data-loss risk; adopt in place.
- **Overloading `vox-identity` with user accounts** — it is the machine Ed25519 node identity for mesh trust; keep it, link via `node_identities.account_id`.
- **Per-account secrets via ad-hoc env vars** — violates Clavis; use one vault-key SecretId + AEAD-sealed per-account files.
- **Adding `jsonwebtoken`/RSA crates client-side** — conflicts with crypto policy; validate via userinfo, leave JWKS verification to vox-ops.

## Open questions / flags for downstream research

1. Does `vox-secrets` have an OS-keychain source for `VoxAccountVaultKey`? Only `sources/auth_json.rs` matched a keyring grep — may need a keychain source or derive the vault key from the existing identity master password (MEDIUM).
2. Clerk OAuth app loopback redirect with dynamic port — confirm (spike in 601).
3. Daemons (orchestrator, MCP) and account switch: restart vs hot-swap — v10.1 recommends restart notice.
4. Workspace journey store per-account scoping — deferred; document as known limitation.
5. New crate + Cargo.lock change + `layers.toml` row need explicit user sign-off per repo policy.

## Sources

- `docs/src/architecture/layers.toml`, `docs/src/architecture/where-things-live.md`
- `crates/vox-db/src/{canonical_store.rs,config.rs,lib.rs,schema/domains/foundation.rs}`
- `crates/vox-gui/src/commands/{identity.rs,oauth.rs,gui_db_pool.rs}`
- `crates/vox-telemetry/src/config.rs`; `crates/vox-oauth-pkce/`; `crates/vox-identity/Cargo.toml`
- `crates/vox-secrets/src/spec/registry/identity.rs`; `crates/vox-cli/src/commands/ci/run_body.rs` (sovereignty)
- Clerk docs: "Use Clerk as an OAuth/OIDC provider" (authorize/token/userinfo endpoints, PKCE public clients) — verify in phase 601 spike
- RFC 8252 (native-app loopback redirect), RFC 7636 (PKCE)

---
*Architecture research for: v10.1 axis-accounts-sidebar*
*Researched: 2026-12-06*
