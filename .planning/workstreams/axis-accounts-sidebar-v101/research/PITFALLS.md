# Pitfalls Research

**Domain:** Desktop (Tauri 2) + CLI multi-account auth (Clerk-optional, Google/GitHub/email magic link), per-account local data, account-linked opt-in telemetry, external-booking-app-style drag-resizable sidebar — in the existing Vox Rust workspace.
**Researched:** 2026-12-06
**Confidence:** HIGH for OAuth/RFC 8252, a11y splitter, magic-link scanner issues and repo-policy traps (verified in-repo); MEDIUM for Clerk-specific native/desktop behavior (Clerk is web-first; desktop docs thin — verify against live Clerk docs in the auth phase).

> Phase names below are thematic (roadmap assigns numbers from 597). Suggested order:
> **P-Sidebar** (UI shell, independent) → **P-AuthCore** (Vox auth trait + local offline profile + account registry + session storage) → **P-OAuth** (Google/GitHub loopback PKCE, Clerk provider) → **P-MagicLink** → **P-DataIsolation** (per-account VoxDb/prefs, switch) → **P-Telemetry** (account-linked consent) → **P-Sync** (optional vox-ops sync) → **P-E2E** (cross-cutting, but each phase ships its own tests).

## Critical Pitfalls

### Pitfall 1: Running OAuth inside the Tauri webview

**What goes wrong:** Google returns `403 disallowed_useragent`; GitHub/Clerk hosted pages break on `tauri://`/`http://tauri.localhost` origins; Clerk prebuilt `<SignIn/>` loops on redirects; the app can phish-scrape credentials (users and reviewers rightly distrust it).
**Why it happens:** It looks like the fastest path — "it's just a web page".
**How to avoid:** Always open the **system browser** (`tauri-plugin-opener`/`open` crate) and receive the result via an RFC 8252 loopback listener in Rust. Never render a provider sign-in page in the webview. The webview only shows "Waiting for browser… [Cancel] [Copy link]".
**Warning signs:** A `WebviewWindow` pointed at `accounts.google.com`/`*.clerk.accounts.dev`; `@clerk/clerk-react` added to `crates/vox-gui/ui/package.json`.
**Phase to address:** P-OAuth.

### Pitfall 2: Sloppy loopback redirect (localhost, fixed port, no state, listener left open)

**What goes wrong:** `redirect_uri_mismatch` on strict servers; port collisions; local CSRF (any page can hit `http://127.0.0.1:PORT/callback?code=attacker`); listener lingers as an attack surface; IPv6/`localhost` resolution flakiness.
**Why it happens:** Copying web-app patterns; registering `http://localhost:3000/callback`.
**How to avoid:** Bind `127.0.0.1:0` (ephemeral) — `crates/vox-oauth-pkce/src/openrouter.rs:146` already does this correctly; reuse/extract that, don't re-implement. Use the IP literal, not `localhost`. Fresh PKCE S256 verifier **and** `state` per attempt; reject mismatched `state`; accept exactly one callback, then close the socket; hard timeout (e.g. 5 min) + user Cancel; respond with a static "You can close this tab" page that contains no token. Register per provider: Google "Desktop app" client type (any loopback port allowed); GitHub OAuth App callback `http://127.0.0.1/callback` (GitHub ignores port for loopback). Confirm Clerk OAuth-application redirect matching accepts a dynamic loopback port — if not, use a fixed small port range with fallback, or a deep link.
**Warning signs:** `bind("localhost:…")`, constant ports, no `state` compare in the callback handler, tests that never exercise a wrong-`state` callback.
**Phase to address:** P-OAuth (P-AuthCore defines the shared loopback helper).

### Pitfall 3: Treating Clerk as "the auth system" instead of one provider behind the trait

**What goes wrong:** Clerk types (`user_…` IDs, session JWT claims, organizations) leak into VoxDb schema, CLI and UI; offline profile becomes a second-class special case; removing/replacing Clerk later is a rewrite; standalone (no Clerk keys) builds break.
**Why it happens:** Clerk SDKs are batteries-included and web-shaped; it's tempting to adopt their model wholesale.
**How to avoid:** Define the Vox auth trait first (`AuthProvider { begin_sign_in, complete, refresh, sign_out, profile }`) with **`LocalProfileProvider` as the first implementation** and the default. Vox owns a stable internal `account_id` (UUID/ULID) and stores `(provider, provider_subject)` as a linked identity — never use Clerk's `user_id` or an email as the primary key. Clerk is feature-gated and compiled/configured only when Clerk keys resolve via Clavis. Use Clerk-as-OAuth-IdP (public client, `/oauth/authorize` + `/oauth/token` with PKCE) from Rust rather than its JS SDK in the webview.
**Warning signs:** `clerk` appearing in `vox-db` schema names; `if clerk_enabled` branches in UI components; account switcher that can't list a local profile.
**Phase to address:** P-AuthCore (trait + local), P-OAuth (Clerk impl).

### Pitfall 4: Wrong token lifetime model (Clerk 60-second session JWT, refresh races)

**What goes wrong:** Clerk session tokens expire in ~60s; persisting the JWT as "the session" means everything 401s a minute later. Concurrent refreshes from GUI + CLI + daemon race; rotating refresh tokens get invalidated ("refresh token reuse") and the user is silently signed out. Clock skew on laptops breaks `exp` checks.
**Why it happens:** Web SDKs hide refresh behind cookies (`__client` on FAPI); a native client has no cookie jar.
**How to avoid:** Persist only the long-lived credential (OAuth refresh token / Clerk client token) in the secure store; mint short-lived access tokens on demand, in memory. Single-flight refresh per account across processes (a lockfile under the account dir, or route all refreshes through one owner — the GUI backend/daemon — that the CLI asks). Allow ±120s skew. Treat refresh failure as "session expired → re-auth prompt", never as crash or silent fallback to another account. Sign-out must revoke server-side where the provider supports it, then delete local secrets.
**Warning signs:** A stored field literally named `session_token` with a JWT in it; refresh code with no mutex; tests only cover the happy first minute.
**Phase to address:** P-AuthCore (storage + single-flight), P-OAuth (per-provider refresh).

### Pitfall 5: Magic links consumed by email scanners / opened on the wrong device

**What goes wrong:** Outlook Safe Links/Mimecast/Proofpoint pre-fetch the URL and burn the one-time token → user sees "link expired". User requests on desktop, clicks on phone → nothing reaches the desktop app. A deep-link scheme (`vox://auth?token=…`) leaks tokens into browser history/scanner logs and triggers "Open Vox?" prompts.
**Why it happens:** Magic links assume a single browser session; desktop apps aren't browsers.
**How to avoid:** Prefer **email OTP code** (Clerk `email_code` strategy) as the primary desktop UX, with the link as secondary. If a link is used: link lands on a neutral web page requiring a click (POST) before consumption; the desktop app **polls** the sign-in attempt status (Clerk email-link flow supports polling the sign-in object) instead of receiving the token via deep link; keep "same device/browser" restriction off only if polling is used (cross-device completion is then safe because the desktop holds the attempt). Never put long-lived credentials in the URL. Short expiry (10–15 min), rate-limit sends per address.
**Warning signs:** Magic-link verification via `GET` that mutates state; a `vox://` scheme carrying tokens; no test for "link opened twice / prefetched".
**Phase to address:** P-MagicLink.

### Pitfall 6: Session secrets in files/localStorage, or keychain without a plan for CLI + unsigned dev builds

**What goes wrong:** Tokens in `localStorage`, `~/.vox/accounts/*.json`, or Tauri store plugin plaintext → readable by any process/backup. Conversely, macOS keychain prompts repeatedly for every `cargo build` (ad-hoc signature `cdhash` changes), the CLI and the GUI are different binaries so "Always Allow" for one doesn't cover the other, headless Linux has no Secret Service, CI hangs on a modal prompt.
**Why it happens:** Keychain looks like a one-liner (`keyring::Entry`); its ACL semantics are per-binary signature.
**How to avoid:** Store via **Clavis** (`crates/vox-secrets` already wraps `keyring = "3"` and has `backend/vox_vault.rs`) — add account-scoped secret entries rather than a new store. One keychain item per account (not chunked), stable service name (`dev.vox.account.<account_id>`). Fallback: Clavis encrypted vault (keys via `vox-crypto`) when no OS keyring, with an explicit doctor warning — never plaintext. Webview never sees refresh tokens; it gets only account summaries. Test/CI: in-memory backend selected by config, not by `cfg(test)` drift. Document the macOS dev-build re-prompt as expected; signed release builds stable.
**Warning signs:** `localStorage.setItem('token'…)`; `serde_json::to_writer` of a struct with `refresh_token`; new direct `keyring` dependency in a crate other than `vox-secrets`; `env::var("CLERK_…")` reads.
**Phase to address:** P-AuthCore.

### Pitfall 7: Multi-account data bleed

**What goes wrong:** Account B sees account A's chat history, prefs, recent workspaces, cached LLM keys, or telemetry spool after switching; background tasks (orchestrator, indexer, sync) keep writing under the old account; CLI and GUI disagree on "current account"; existing machine-wide `~/.vox/db/` data has no owner and gets silently assigned (or duplicated) on first sign-in.
**Why it happens:** VoxDb is per-machine today (`~/.vox/db/`), `users`/`user_preferences` tables exist but nothing writes them; global singletons/caches are keyed by nothing.
**How to avoid:** Pick one isolation model and enforce it structurally: **one VoxDb file per account** (`~/.vox/accounts/<account_id>/db/`) beats `account_id` columns everywhere (no forgotten `WHERE`). Machine-scoped data (node identity `vox-identity`, model caches) stays global and explicitly labeled. Account switch = tear down account-scoped services (DB handles, caches, in-flight streams, query caches in React) and rebuild; React keyed on `account_id` at the shell root. Active account is a single file/record both CLI and GUI read (`vox account use <id>` / switcher write the same thing), with `--account` override on CLI. One-time migration: existing data → the local offline profile, never auto-attached to a cloud account without explicit user action.
**Warning signs:** `static`/`OnceLock` holding a DB pool; prefs read from `localStorage` without account prefix (`vox_sidebar_mode` is global — decide intentionally whether layout prefs are per-account or per-machine); no e2e that creates data in A, switches to B, asserts absence.
**Phase to address:** P-DataIsolation (migration + switch), P-AuthCore (account registry/active pointer).

### Pitfall 8: Telemetry consent split-brain and re-identification

**What goes wrong:** GUI `gui.telemetry` toggle and `~/.config/vox/remote-consent` already disagree (known split-brain); adding a per-account consent creates a third source. Account-linked IDs that are derived from email/Clerk user ID (even hashed — emails are low-entropy and brute-forceable) or joined with `install_id` let vox-ops re-identify a person across machines/accounts. Consent granted by account A leaks to account B on the same machine. Events emitted before consent is loaded get uploaded.
**Why it happens:** "Pseudonymous" gets implemented as `sha256(email)`; consent is stored wherever the feature author is working.
**How to avoid:** Single consent SSOT in `vox-telemetry` `ConsentState`, extended to be **per account** (machine default + account override) — GUI and CLI both read/write through it; delete the separate `gui.telemetry` pref (or make it a pure view). Per-account telemetry ID = random UUID generated at opt-in, stored locally, rotatable/resettable, **never derived** from email/provider subject and never sent alongside `install_id` unless the user opted into linking. Consent default `Unset` per account; switching accounts re-evaluates consent before any emit; spool is per account and purged on revoke. Payloads stay within `contracts/telemetry/collection-taxonomy.v1.json` allowlist (`enum|int|bool|hash`), so adding `account_telemetry_id` requires a taxonomy row. `vox telemetry preview` must show the account ID field.
**Warning signs:** `hash(email)`, `hash(user_id)`; a consent toggle in React state not round-tripping to Rust; telemetry emitted in `useEffect` on mount; no test "revoke → spool empty, no upload".
**Phase to address:** P-Telemetry (fix split-brain first, then add account dimension).

### Pitfall 9: Repo policy violations that CI will (or should) catch late

**What goes wrong / How to avoid:**
- **Secrets:** Clerk publishable/secret keys, Google/GitHub client IDs read via `std::env::var` → violates Clavis policy. Add `SecretId` + `SecretSpec` in `crates/vox-secrets/src/spec/` (pattern: `registry/identity.rs` already has `VoxGithubOauthClientId`), resolve with `vox_secrets::resolve_secret`, run `vox ci secret-env-guard` + `vox ci secrets-parity`. Public client IDs are still config-through-Clavis; **no Clerk secret key (`sk_…`) ever ships in the desktop binary** — a desktop app is a public client.
- **Crypto:** `crates/vox-oauth-pkce/src/pkce.rs` imports `sha2` directly; `vox-crypto` exposes `interop_sha256` (`facades.rs:98`). New PKCE/state code must call `vox-crypto` (and ideally migrate the existing import) or `vox/crypto/banned-crate-import` flags it. Vault encryption → `vox-crypto` AEAD only.
- **Transport crypto / deps:** Adding a Clerk SDK, `oauth2`, `openidconnect`, or `tauri-plugin-deep-link`/`tauri-plugin-oauth` may pull `reqwest 0.13`/`rustls` feature sets → new/changed TLS provider in the resolved graph → needs a **user-authorized** ledger entry in `contracts/crypto/transport-providers.v1.json` and Cargo.lock review. Prefer the existing `vox-http-client`/`reqwest 0.12` + hand-rolled OAuth (small) over new crates.
- **Layers / crate edges:** `vox-identity` and `vox-telemetry` are L1, `vox-oauth-pkce` L3, `vox-gui` L5 (`docs/src/architecture/layers.toml`). A new `vox-accounts`/`vox-auth` crate must sit at L2–L3, must not depend on `vox-gui`/`vox-cli`, and L1 `vox-telemetry` must not import it (pass the account telemetry ID in as data). Add the row to `where-things-live.md` in the same PR; check fan-in/LoC budgets; `cargo run -p vox-arch-check`.
- **Sovereignty:** `vox ci standalone-sovereignty` (`vox_repository::verify_standalone_sovereignty`) forbids any vox-ops dependency and requires offline-safe telemetry. Sync must be a generic HTTP contract defined in `vox` (OpenAPI/JSON schema under `contracts/`), with vox-ops implementing it — never a vox-ops crate/path dep, never a hardcoded vox-ops hostname as a required default. App must fully work with sync URL unset.
- **Automation:** any setup/migration helper is a `.vox` script, not `.sh`/`.py`.
- **Docs:** new SSOT pages need full frontmatter + kb:summary; don't hand-edit generated reference docs.
**Warning signs:** `env::var("CLERK`, `use sha2`, Cargo.lock diff adding `aws-lc-rs`/`rustls` features, new crate absent from `layers.toml`.
**Phase to address:** P-AuthCore (secrets, crate placement), P-OAuth (deps/ledger), P-Sync (sovereignty).

### Pitfall 10: Drag-resizable sidebar that loses the pointer, fights snapping, or is mouse-only

**What goes wrong:** Drag freezes or "sticks" when the cursor crosses an iframe/embedded webview/xterm canvas or leaves the window; text selection highlights the whole app during drag; every `pointermove` triggers React re-render of the whole shell (jank); width persisted on every frame (I/O storm); snap thresholds feel random; keyboard/screen-reader users can't resize; Mod+B and drag disagree on state; reintroducing a 0px "hidden" state violates the locked "never fully hidden" decision.
**Why it happens:** Using `mousemove` on `document`, storing width in React state, forgetting a11y.
**How to avoid:** `pointerdown` → `setPointerCapture(e.pointerId)`; also add a transparent full-window overlay (or `pointer-events:none` on iframes/canvases) during drag as the WebKit/WKWebView fallback; handle `pointercancel`/`lostpointercapture` to end drag. Write width to a CSS variable via `requestAnimationFrame` during drag; commit to React/persistence only on release (snap to 56 or 220 by nearest/velocity). `user-select:none` + `cursor: col-resize` on body while dragging. Handle: `role="separator"`, `aria-orientation="vertical"`, `aria-valuenow/min/max` (56/220), `aria-controls` sidebar id, `tabIndex=0`, ←/→ toggle snap, Home/End = rail/full, Enter toggles; visible focus ring; hit area ≥ 8px but visually 1px; double-click toggles. Collapse to a 2-state model (`rail | expanded`) and migrate persisted `vox_sidebar_mode` values `hidden|default|wide` → nearest valid state (update `contracts/gui/shell-persistence.v1.yaml`). Respect `prefers-reduced-motion` for the width transition (and disable transition during active drag). AppShell `<960px` force-rail must not overwrite the user's persisted preference.
**Warning signs:** `onMouseMove` on window, `useState(width)` updated per move, no `lostpointercapture` handler, old hidden mode still reachable via Mod+B or persisted value, hardcoded hex colors remaining instead of `--bg-nav`/token CSS.
**Phase to address:** P-Sidebar.

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| Clerk JS SDK in webview | Fast demo | Google blocks it; tokens in JS; Clerk lock-in | Never |
| Account data as `account_id` column in shared VoxDb | No file juggling | Every query must filter; leaks on one missed `WHERE` | Only for small cross-account registry tables |
| Plaintext token file fallback | Works on headless Linux | Credential theft; audit failure | Never — use Clavis vault |
| Using email as account key | Simple dedupe | Email changes, re-identification, provider collisions | Never |
| Keep `gui.telemetry` pref + add account consent | Less refactor | Three-way consent split-brain | Never |
| Fixed loopback port | Easy provider registration | Collisions; port squatting | Only if provider (Clerk) rejects dynamic port, with fallback range |
| Global (per-machine) sidebar width pref | Simple | Mildly surprising per-account | Acceptable — decide explicitly and document |
| Mocked auth in all e2e | Fast CI | Real flows rot | MVP only; keep one real-backend/local-profile e2e |

## Integration Gotchas

| Integration | Common Mistake | Correct Approach |
|-------------|----------------|------------------|
| Google OAuth | "Web application" client type, embedded webview | "Desktop app" client, system browser, loopback IP, PKCE |
| GitHub OAuth | Reusing mesh-pairing device flow (`vox-populi/src/pairing/device_flow.rs`) semantics for user login | Device flow is OK for CLI-only fallback (`vox account login --device`), but keep it in the auth trait, separate from mesh pairing tokens |
| GitHub | Requesting `repo` scope for login | `read:user user:email` only; email may be private → call `/user/emails` |
| Clerk | Shipping `sk_` secret key in app | Public OAuth app + PKCE; backend secret only on server side (vox-ops, optional) |
| Clerk | Expecting cookie-based session in native | Store client/refresh token in Clavis; mint 60s JWT on demand |
| Clerk email link | GET-consumed links + same-device off without polling | OTP code primary; link + polling |
| vox-ops sync | Linking vox-ops crate / hardcoding host | Contract in `vox`, optional URL via Clavis, offline default |
| vox-ops telemetry | Assuming SSOT doc schema = ingest code (doc drifted; ingest is ClickHouse `TelemetryEvent`, client sends OTLP `/v1/logs`) | Reconcile contract before adding `account_telemetry_id` field |

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| React state per pointermove | Janky drag, high CPU | CSS var + rAF, commit on release | Immediately on large shell trees |
| Opening every account's DB at startup | Slow launch | Lazy open active account only | 3+ accounts / large DBs |
| Token refresh per request | Latency, rate limits | Cache access token until `exp - 30s`, single-flight | Bursty agent/tool calls |
| Keychain read per call | macOS prompt storms, latency | Read once per process, cache in memory (zeroize on sign-out) | Any loop |

## Security Mistakes

| Mistake | Risk | Prevention |
|---------|------|------------|
| Refresh token exposed to webview via Tauri command | XSS in UI = account takeover | Tauri commands return summaries only; capability-scope account commands |
| No `state` / PKCE reuse | Code injection / CSRF to loopback | Fresh per attempt, constant-time compare |
| Logging callback URLs / tokens in tracing | Token leakage to logs/telemetry | Redact `code`, `token`, `state` in spans; test the redactor |
| ID token not validated (iss/aud/exp/nonce) | Forged identity | Validate via provider JWKS; or use provider userinfo over TLS |
| Account switch without re-auth for sensitive actions | Shared-machine misuse | Lock/require re-auth configurable; clear in-memory secrets on switch |
| Deep-link handler trusting params | Arbitrary action injection | If deep links used, only accept opaque nonce mapped to a pending attempt |

## UX Pitfalls

| Pitfall | User Impact | Better Approach |
|---------|-------------|-----------------|
| Sign-in required to use app | Breaks offline/sovereign promise | Local profile always works; sign-in is optional upgrade |
| Browser opens, no feedback in app | User thinks it hung | "Waiting for browser…" with Cancel, Copy link, retry |
| Account row hidden in rail mode | Can't tell who is signed in | Avatar/initials in rail; tooltip with name + provider |
| Switching loses unsaved work silently | Data loss | Confirm if dirty; switch is explicit |
| Sidebar fully hideable (old behavior) | Lost navigation, restore pill confusion | Rail minimum (locked decision) |
| Sidebar ignores theme tokens | Broken contrast/slate themes | Use generated tokens, verify contrast theme |

## "Looks Done But Isn't" Checklist

- [ ] **OAuth:** wrong-`state` callback rejected; Cancel and timeout close the listener; second sign-in attempt works without restart.
- [ ] **OAuth:** works with network proxy/VPN and IPv6-only `localhost` resolution (because 127.0.0.1 is used).
- [ ] **Tokens:** app restarted after 2+ minutes still authenticated (proves refresh, not stale JWT).
- [ ] **Tokens:** GUI and CLI refreshing simultaneously don't sign the user out.
- [ ] **Sign-out:** keychain entry gone, server session revoked, caches cleared, telemetry spool for that account handled.
- [ ] **Offline:** fresh install with no network and no Clerk keys → local profile, full app, `vox ci standalone-sovereignty` green.
- [ ] **Isolation:** e2e: create data in A → switch to B → absent; switch back → present; CLI `vox account current` matches GUI.
- [ ] **Migration:** pre-existing `~/.vox/db/` data lands in local profile exactly once.
- [ ] **Telemetry:** revoke consent → nothing uploads, spool purged; account B inherits nothing from A; preview shows account ID; ID not derivable from email.
- [ ] **Magic link:** link opened twice / prefetched → still completes (or clean error + resend); OTP path works.
- [ ] **Sidebar:** keyboard-only resize; drag over embedded content/terminal doesn't stick; persisted legacy `hidden`/`wide` values migrate; contrast theme correct; <960px forced rail doesn't overwrite pref.
- [ ] **Policy:** no `env::var` secret reads, no new `sha2`/`keyring` imports outside owners, Cargo.lock/TLS ledger reviewed, crate in `layers.toml` + `where-things-live.md`.

## Recovery Strategies

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| Clerk IDs used as primary keys | HIGH | Introduce Vox `account_id`, migration mapping table, rewrite FKs |
| Shared-DB data bleed shipped | HIGH | Split per-account DB files; audit/notify; purge cross-contaminated rows |
| Tokens stored in plaintext | MEDIUM | Migrate to Clavis on next launch, securely delete files, force re-auth |
| Consent split-brain | MEDIUM | Make Rust ConsentState SSOT; on conflict resolve to *most restrictive*; purge spool |
| Re-identifiable telemetry ID | HIGH | Rotate all IDs, delete server-side linked data in vox-ops, ship new derivation |
| Sticky drag / a11y gaps | LOW | Patch handle component; add e2e |
| Unledgered TLS provider | LOW–MEDIUM | Revert dep or request user-authorized ledger entry |

## Pitfall-to-Phase Mapping

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| 10 Sidebar drag/a11y/persistence | P-Sidebar | Playwright: drag snap, keyboard resize, legacy-mode migration, theme screenshot |
| 3 Clerk-as-system | P-AuthCore | Trait has LocalProfileProvider; builds/tests pass with no Clerk keys |
| 6 Token storage | P-AuthCore | Unit tests against in-memory Clavis backend; grep gate for plaintext token structs |
| 4 Token lifetime/refresh | P-AuthCore + P-OAuth | Test: expired access token auto-refreshes; concurrent refresh single-flight |
| 9 Repo policy | P-AuthCore, P-OAuth, P-Sync | `vox ci secret-env-guard`, `secrets-parity`, `vox-arch-check`, `standalone-sovereignty`, `vox audit code` |
| 1 Webview OAuth | P-OAuth | No provider URLs loaded in webview; system-browser launch mocked in e2e |
| 2 Loopback hygiene | P-OAuth | Rust tests: wrong state, timeout, single-use listener |
| 5 Magic link | P-MagicLink | Test: double-open/prefetch; OTP flow e2e |
| 7 Data bleed | P-DataIsolation | E2E A/B switch; CLI/GUI active-account parity test |
| 8 Telemetry consent/re-id | P-Telemetry | Revoke→purge test; ID randomness test; taxonomy row present; preview output |
| Sync sovereignty | P-Sync | App fully functional with sync URL unset; no vox-ops dep |

## Sources

- RFC 8252 (OAuth 2.0 for Native Apps) §7.3 loopback IP literals, any-port rule, §8.1 PKCE — rfc-editor.org
- Google: embedded-webview OAuth block (`disallowed_useragent`), Desktop app client type — Google Developers blog / OAuth docs
- Clerk docs: OAuth applications (public client + PKCE), session token 60s lifetime & refresh, email link "require same device and browser" — clerk.com/docs
- Magic link + Safe Links prefetch failure — Security Boulevard, community discussions (HN, GitHub issues)
- macOS keychain ACL tied to code signature / `cdhash`; `keyring` crate behaviors — crates.io keyring docs, GitHub issues
- WAI-ARIA APG Window Splitter pattern (role=separator, keyboard); Chromium pointer-capture/iframe issues
- In-repo (verified 2026-12-06): `crates/vox-oauth-pkce/src/openrouter.rs:146` (127.0.0.1:0 bind), `crates/vox-oauth-pkce/src/pkce.rs:6` (direct `sha2`), `crates/vox-crypto/src/facades.rs:98` (`interop_sha256`), `crates/vox-secrets` (`keyring = 3`, `backend/vox_vault.rs`), `docs/src/architecture/layers.toml` (vox-identity/vox-telemetry L1, vox-oauth-pkce L3, vox-gui L5), `contracts/crypto/transport-providers.v1.json`, `crates/vox-cli/src/commands/ci/run_body.rs:1207` (standalone-sovereignty), `docs/src/architecture/telemetry-trust-ssot.md` (Unset default, allowlisted scalar fields)

---
*Pitfalls research for: Vox v10.1 Axis accounts, external-booking-app-style sidebar, account-linked telemetry*
*Researched: 2026-12-06*
