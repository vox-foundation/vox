# Feature Research

**Domain:** Desktop dev-tool (Tauri 2 + Rust CLI) multi-account identity, account switching, per-account data, opt-in account-linked telemetry, and a external-booking-app-style resizable icon-rail sidebar
**Researched:** 2026-12-06
**Confidence:** HIGH for sidebar + CLI patterns (direct code + well-known prior art: VS Code, Linear, Slack, `gh`), MEDIUM for Clerk-in-Tauri (no official Clerk desktop SDK; community plugin + loopback/PKCE pattern), MEDIUM for telemetry (the SSOT doc has no account/pseudonym language yet, so it needs a new section)

## Feature Landscape

### Table Stakes (Users Expect These)

| Feature | Why Expected | Complexity | Notes / Vox dependency |
|---------|--------------|------------|------------------------|
| **Sidebar never fully hidden** (icon rail ↔ expanded only) | external-booking-app, Linear, Slack, Discord all keep a persistent rail. Users get lost with a hidden nav plus a "restore" pill | LOW | Remove the `hidden` mode, the X/"Hide" button and the restore pill from `Sidebar.tsx`. Migrate persisted `vox_sidebar_mode=hidden` → `rail` in `shellPersistence.ts` and bump `contracts/gui/shell-persistence.v1.yaml` |
| **Two snap widths: 56px rail / 220px expanded** | external-booking-app `AppNav.tsx` L378 `--rail-width: collapsed ? 56px : 220px`. Logo click expands, ChevronLeft collapses | LOW | Replace the 4-mode {0,64,208,252} model with a `collapsed: boolean` (rename the existing `vox_sidebar_mode` key's values to `rail`/`expanded`). Drop `wide` |
| **Drag handle that snaps** | VS Code and Linear sidebars resize by drag. The user asked for snap (not free width): release below the midpoint (~138px) → rail, above → expanded | MEDIUM | Pointer events on a 4–6px `role="separator" aria-orientation="vertical"` strip. Live width while dragging, snap on pointerup, keyboard ←/→ on the focused separator, double-click toggles. None of this exists today (no handle, no e2e) |
| **Tooltips on rail icons** | Labels disappear in rail mode. Every rail app shows a hover/focus tooltip | LOW | external-booking-app uses a CSS `role="tooltip"`. Reuse the Vox tooltip primitive. Show it on focus too, not only hover |
| **Theme tokens, not hex** | The app has slate/contrast themes, and the sidebar ignores them today | LOW | Map external-booking-app's `--bg-nav`, `--text-nav`, `--text-nav-dim`, `--border-subtle` onto `tokens*.generated.css` (add them to the token generator source, not to generated CSS) |
| **Keyboard toggle (Mod+B)** | VS Code standard | LOW | Make Mod+B a plain rail↔expanded toggle. Today it cycles through a different order than the buttons do |
| **Pinned account row at bottom of sidebar** | external-booking-app, Slack, Linear, VS Code (Accounts icon at the bottom of the activity bar) | LOW–MEDIUM | Rail mode: avatar only. Expanded mode: avatar, name, provider badge, chevron → account menu. Replaces the hardcoded "V" avatar and the `get_identity_summary` stub |
| **Responsive auto-rail below a breakpoint** | Exists today (AppShell forces rail below 960px). Keep it | LOW | A forced rail must not overwrite the persisted user preference |
| **Local/offline profile works with zero network** | Dev tools must run air-gapped. Locked decision | MEDIUM | The default profile `local:<os-user>` is created on first run. It has a full VoxDb and prefs and never needs sign-in |
| **Sign in with Google, GitHub, email magic link** | Locked providers. Standard trio for dev tools | HIGH | Use the system browser + PKCE + loopback redirect (RFC 8252). Do not use an embedded webview: Google blocks embedded user agents, and passkeys and password managers only work in a real browser. Magic link: the email link lands on a hosted page that hands off via loopback, or the user pastes a code/OTP as a fallback |
| **Account switcher** (list, switch, add account, sign out) | Slack workspace switcher, Chrome profiles, `gh auth switch` | MEDIUM | The menu on the account row lists accounts with a ✓ on the active one, plus "Add account…", "Sign out", and "Manage accounts". A switch reloads account-scoped stores (VoxDb handle, prefs, chat history) without restarting the app |
| **Per-account private data isolation** | Switching must never leak one account's history or prefs into another | HIGH | One VoxDb per account under `~/.vox/accounts/<account_id>/db/`, with the local profile keeping the current `~/.vox/db/` path for migration. Machine-wide stores stay global (`node_identities`, model cache) |
| **Tokens stored in OS keychain** | The `gh` CLI keeps tokens in the keyring and `hosts.yml` holds only an index. Users expect no plaintext tokens | MEDIUM | `vox-secrets` already depends on `keyring` (Clavis vault). Add per-account dynamic secret entries instead of new direct keyring calls. Account index (non-secret) lives in `~/.vox/accounts/index.toml` |
| **CLI parity: `vox auth login / logout / whoami / switch / status`** | Modeled on `gh auth` (v2.40+ multi-account): login adds accounts rather than overwriting, one active account, `switch -u <id>`, `status` lists all | MEDIUM | `login` opens the browser and falls back to a device code or paste-code when headless (`--no-browser`), reusing the device-flow logic in `vox-populi/src/pairing/device_flow.rs` for GitHub. GUI and CLI share one active-account file, so a switch in one shows up in the other (file watch or re-read on focus) |
| **Env override for CI** | `GH_TOKEN` pattern. Headless/CI needs non-interactive auth | LOW | `VOX_ACCOUNT=<id>` selects the profile. Register any account token through Clavis `SecretId`, never `env.get` |
| **Clear signed-in / offline / expired state** | Users must know whether sync and telemetry are attached | LOW | Account row badge: Local, Synced, Offline, Re-auth needed |
| **Telemetry off by default; consent is per-account** | Required by the trust SSOT. Users expect a GDPR-style opt-in | MEDIUM | Fix the split-brain first: GUI `gui.telemetry` pref ↔ `vox-telemetry` `ConsentState` (`~/.config/vox/remote-consent`). One SSOT, readable by both CLI and GUI |

### Differentiators (Competitive Advantage)

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **Sovereign-first auth trait** (`AuthProvider`: `LocalProvider` always on, `ClerkProvider` optional, room for self-hosted OIDC) | Most apps require the vendor cloud. Vox runs fully without it, which matches the `standalone-sovereignty` gate | MEDIUM | Put the trait in a new or existing low-layer crate. Clerk lives behind a cargo feature or a runtime config. If the Clerk publishable key is missing, sign-in buttons hide and the local profile remains |
| **Pseudonymous telemetry ID derived per account** | Ties usage to an account for analytics without PII. Rotatable. Unlinkable across accounts | MEDIUM | `telemetry_id = keyed_hash(install_salt ‖ account_id)` via `vox-crypto` (BLAKE3 keyed). Never send email or provider sub. "Reset telemetry ID" button. Add an account/pseudonym section to `telemetry-trust-ssot.md`, which currently has none |
| **Local profile can "upgrade" to a signed-in account** (merge or attach existing local data) | Avoids losing offline work when signing in later. VS Code Settings Sync offers merge/replace | MEDIUM | Offer "Use local data for this account" (move the DB dir) or "Start fresh". Never auto-merge |
| **Per-account sidebar/shell prefs** | Each account remembers its own rail state, pinned surfaces, theme | LOW | Scope `shellPersistence` keys by account ID. Keep window geometry global |
| **Optional sync to vox-ops Postgres** | Data across machines, opt-in per account | HIGH | Defer to v1.x. It needs a vox-ops service (no identity service exists today) and a sync protocol. Must stay optional and network-isolated from the core build |
| **Same-device multi-window/multi-account** (Chrome-profile style) | Power users with work and personal accounts | HIGH | Defer. Single active account per app instance in v1 |
| **Machine identity ↔ account linking** | Lets mesh pairing (`node_identities.account_id`) know who owns a node | LOW–MEDIUM | On sign-in, write the `users` row and set `node_identities.account_id`. The schema already exists, but nothing writes to it |
| **E2E-tested auth flows with a mock provider** | Rare in desktop apps. Gives confidence for "works with any account" | MEDIUM | Add a `MockAuthProvider` (Rust) plus Tauri mocks in `e2e/lib/tauriMockShared.ts`. Cover add → switch → isolation → sign out → offline. Add one `e2e/real-backend/` smoke test with the local provider |

### Anti-Features (Commonly Requested, Often Problematic)

| Feature | Why Requested | Why Problematic | Alternative |
|---------|---------------|-----------------|-------------|
| Fully hidden sidebar + floating restore pill | "More space" | Users lose navigation. Two hide states (current L209-259) caused duplicate-state bugs. The user explicitly rejected it | 56px rail is the minimum. Focus/zen mode can come later as an explicit command |
| Free-form continuous sidebar width | VS Code does it | Breaks label truncation and the token layout, adds persistence noise, and the user asked for snap | Two snap points; the drag only previews |
| Embedded-webview OAuth (Clerk `<SignIn/>` inside Tauri) | Looks seamless | Google blocks embedded webviews. Cookie, redirect and custom-scheme issues in WKWebView/WebView2. No passkeys or password managers | System browser + loopback PKCE; deep link as an optional secondary path |
| Bundling a Clerk secret key or provider client secrets in the binary | Simpler code exchange | The binary is a public client, so bundled secrets leak | PKCE public client, publishable key only; secrets via Clavis on the server side |
| Hard dependency on Clerk / vox-ops for startup | "Single identity source" | Violates sovereignty and breaks offline use | `LocalProvider` is always present; remote providers are optional |
| Sharing one VoxDb across accounts with `account_id` columns everywhere | Less disk, one migration path | Every query needs a filter, one bug leaks data, and it is harder to delete an account | Separate DB file per account (physical isolation); delete account = remove its dir + keychain entries |
| Sending email/provider user ID in telemetry | Easier analytics joins | PII, breaks the trust SSOT, GDPR exposure | Keyed-hash pseudonym, rotatable, opt-in only |
| Opt-out telemetry on sign-in ("you signed in, so we track") | Higher data volume | Destroys trust and conflicts with the SSOT | Signing in never changes consent; consent is asked separately per account |
| Auto-sync on sign-in | Convenience | Surprise uploads of private data | Sync is a separate opt-in toggle per account |
| Building our own email-sending magic-link server | Avoid vendor | Deliverability, abuse handling, and a new service | Use Clerk's email link/OTP when Clerk is configured; offline users don't need it |

## Feature Dependencies

```
Theme tokens (--bg-nav etc.)
    └──required by──> New Sidebar (rail/expanded, no hidden)
                          ├──enhanced by──> Drag-snap handle
                          └──hosts──> Pinned account row
                                          └──requires──> Account model + switcher API

Account model (AccountId, index.toml, active-account file)
    ├──requires──> AuthProvider trait (LocalProvider first)
    │                  └──optional impl──> ClerkProvider (Google/GitHub/magic link via loopback PKCE)
    │                                          └──requires──> Clavis per-account keychain secrets
    ├──requires──> Per-account VoxDb path routing (+ migration of ~/.vox/db → local profile)
    │                  └──enables──> Per-account prefs / shell persistence
    ├──required by──> CLI `vox auth login/logout/whoami/switch/status`
    └──required by──> Account-linked telemetry
                          └──requires──> Consent split-brain fix (gui.telemetry ↔ ConsentState)
                          └──requires──> telemetry-trust-ssot.md pseudonym section

Optional vox-ops sync ──requires──> signed-in account + vox-ops identity/sync service (does not exist)
Optional vox-ops sync ──conflicts──> standalone-sovereignty if linked at compile time (must be runtime/HTTP only)
E2E suite ──requires──> MockAuthProvider + tauriMock identity commands
```

### Dependency Notes

- **The sidebar is independent of auth.** Ship it first. The account row can render the local profile before any remote provider exists.
- **Per-account DB routing must land before any sign-in.** Otherwise the first signed-in session writes into the shared machine DB, and that data later needs a risky split.
- **Fix the consent split-brain before account-linked telemetry.** Adding an account-keyed ID on top of two disagreeing consent stores would multiply the inconsistency.
- **ClerkProvider depends on Clavis.** Session and refresh tokens go through the keyring via `vox-secrets`, which avoids a new `keyring` dependency path. The loopback server may need a small HTTP dependency that hits Cargo.lock review; check whether `vox-oauth-pkce` already has a loopback listener to reuse (it does OpenRouter PKCE).
- **The CLI and GUI must share the active-account file and keychain entries.** Otherwise `vox auth switch` and the GUI disagree, which is the same split-brain class as telemetry.

## MVP Definition

### Launch With (v10.1)

- [ ] external-booking-app-style sidebar: 56/220 snap, drag handle, no hidden mode, tokens, tooltips, Mod+B, persisted-mode migration, e2e. Visible win with no deps
- [ ] Account model + `LocalProvider` + per-account VoxDb/prefs routing with migration. Foundation for everything else
- [ ] Account row + switcher menu (add/switch/sign out/manage). The core UX
- [ ] `AuthProvider` trait + `ClerkProvider` (Google, GitHub, email magic link/OTP) via system browser loopback PKCE; tokens in Clavis. Locked providers
- [ ] CLI `vox auth login|logout|whoami|switch|status` (+ `--no-browser`, `VOX_ACCOUNT`). Locked requirement
- [ ] Consent SSOT unification + opt-in pseudonymous per-account telemetry ID + trust SSOT update. Locked requirement
- [ ] E2E: MockAuthProvider flows (add → switch → isolation → sign out → offline) + CLI integration tests

### Add After Validation (v10.x)

- [ ] Optional vox-ops Postgres sync per account. Trigger: a vox-ops identity/sync service exists
- [ ] Local → signed-in data attach/merge wizard beyond "move or start fresh"
- [ ] Deep-link (`vox://`) callback as an alternative to loopback

### Future Consideration (v11+)

- [ ] Multiple simultaneous accounts in separate windows
- [ ] Self-hosted OIDC provider impl (Keycloak/Authentik) behind the same trait
- [ ] Org/team accounts (Clerk organizations)

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority |
|---------|------------|---------------------|----------|
| Never-hidden 56/220 sidebar + tokens | HIGH | LOW | P1 |
| Drag-snap handle | MEDIUM | MEDIUM | P1 |
| Account model + local profile + per-account DB | HIGH | HIGH | P1 |
| Account row + switcher | HIGH | MEDIUM | P1 |
| Clerk Google/GitHub/magic link (loopback PKCE) | HIGH | HIGH | P1 |
| `vox auth` CLI | HIGH | MEDIUM | P1 |
| Consent unification + pseudonymous ID | MEDIUM | MEDIUM | P1 |
| E2E mock-provider suite | HIGH | MEDIUM | P1 |
| Per-account shell prefs | MEDIUM | LOW | P2 |
| node_identities ↔ account link | LOW | LOW | P2 |
| vox-ops sync | MEDIUM | HIGH | P3 |
| Multi-window multi-account | LOW | HIGH | P3 |

## Competitor Feature Analysis

| Feature | VS Code | Slack / Linear | `gh` CLI | external-booking-app | Our Approach |
|---------|---------|----------------|----------|-------|--------------|
| Nav rail | Activity bar (hideable) + drag-resizable side bar | Persistent workspace/nav rail; Linear sidebar drag-resizable | — | 56↔220 rail, logo expands, ChevronLeft collapses, sticky account row | external-booking-app model + snap drag; never hidden |
| Accounts entry | Accounts icon at the bottom of the activity bar, per-provider sessions | Workspace switcher (Slack), avatar menu (Linear) | `gh auth status` | Pinned account row at the bottom | Pinned row → switcher menu |
| Multi-account | Multiple accounts per auth provider, per-extension account choice | Multiple workspaces, each its own data | Additive `login`, one active, `switch -u` | Single | Additive, one active, isolated DB per account |
| Auth flow | System browser + localhost/URI handler redirect | Browser/magic link + deep link | Browser device code or PAT; token in keyring | Web | System browser loopback PKCE; paste-code/device fallback |
| Offline | Works without an account | Requires an account | Requires a token | Web | Local profile always works |
| Telemetry | Setting `telemetry.telemetryLevel`, machine ID | Account-linked | Opt-out | — | Opt-in, per-account keyed-hash pseudonym, rotatable |

## Sources

- external-booking-app `~/dev/external-booking-app/app/components/AppNav.tsx` (L235 collapsed state, L378 `--rail-width` 56/220, sticky account row comments L384-395)
- Vox survey: `.planning/workstreams/axis-accounts-sidebar-v101/research/CONTEXT.md`; `crates/vox-gui/Cargo.toml` (tauri-plugin-shell/dialog only; no deep-link/oauth plugin); `crates/vox-secrets/Cargo.toml` (`keyring` already present); `docs/src/architecture/telemetry-trust-ssot.md` (no pseudonym/account language → needs a section)
- GitHub CLI multi-account (v2.40+): `gh auth login/switch/status/logout`, keyring token storage, `GH_TOKEN` override
- Clerk + Tauri community practice: no official desktop SDK; `tauri-plugin-clerk` (community) caveats; loopback + PKCE recommended; RFC 8252 (OAuth for native apps)
- VS Code Accounts menu / activity bar; Slack workspace switcher; Linear resizable sidebar (product behavior, well known)

---
*Feature research for: Vox Axis accounts, sidebar & account-linked telemetry (v10.1)*
*Researched: 2026-12-06*
