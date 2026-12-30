# Stack Research

**Domain:** Desktop (Tauri 2) + CLI user accounts (Google / GitHub / email magic link, optional Clerk), multi-account local data, external-booking-app-style resizable sidebar
**Milestone:** v10.1 — workstream `axis-accounts-sidebar-v101`
**Researched:** 2026-12-06
**Confidence:** MEDIUM-HIGH (repo facts HIGH — read from `Cargo.toml` / `Cargo.lock` / `package.json`; vendor API facts MEDIUM — web search, verify against vendor docs at plan time)

## Headline

Most of the stack is **already in the workspace**. Net-new dependencies are small:

- **Rust:** `tauri-plugin-deep-link` 2.x + `tauri-plugin-single-instance` 2.x (`deep-link` feature), both only in `vox-gui`.
- **Rust, config change, no new crate:** turn on the **platform backend features of `keyring` 3** (it currently has none; see the critical finding below).
- **JS:** `@tauri-apps/plugin-deep-link` 2.x. **No** Clerk JS SDK and **no** new resize library.

Everything else reuses existing crates: `vox-oauth-pkce` (loopback, PKCE, `open`), `reqwest` 0.12, `axum` 0.8, `jsonwebtoken` 10, `vox-secrets` (Clavis), `vox-db`, and `react-resizable-panels` v4.

> [!WARNING]
> **Critical finding: `keyring` has no OS backend compiled in.** The workspace declares `keyring = "3"` with no features. In `Cargo.lock`, `keyring 3.6.3` depends only on `log` and `zeroize`, with no `security-framework`, `windows-sys` or `dbus-secret-service`. With keyring v3 and no backend feature, `Entry::new` silently uses the **mock (in-memory, non-persistent) store**. Today `vox-secrets` hides this with its encrypted-file fallback. That is fine for Clavis, but account refresh tokens would not actually reach the macOS Keychain, Windows Credential Manager or Secret Service. **Fixing this needs a Cargo.lock change, so the user must review and approve it** (repo policy), and it should be its own early task.

## Recommended Stack

### Core Technologies

| Technology | Version | Purpose | Why Recommended |
|---|---|---|---|
| Tauri | 2.11.x (lock: `tauri 2.11.2`) | Desktop shell | Already pinned. All new plugins must be `2.x` to match `tauri-plugin 2.6.x`. |
| `vox-oauth-pkce` (in-repo) | workspace | RFC 8252 loopback server + PKCE (`pkce::generate`, `generate_state`) + system browser via `open` 5.3.5 | Already implements the loopback-redirect PKCE shape. Generalize it from OpenRouter-only into a provider-agnostic `run_loopback_flow(ProviderConfig)`; do not add a second OAuth crate. Works the same for GUI and CLI, so one code path serves both. |
| `reqwest` | 0.12 (workspace, `rustls-tls`) | Token exchange, userinfo, Clerk FAPI/BAPI | Already the HTTP client. **Keep 0.12** and do not pull in reqwest 0.13 (it brings `aws-lc-rs`, which is ledgered in `contracts/crypto/transport-providers.v1.json`). |
| `jsonwebtoken` | 10.x (workspace, `rust_crypto`) | Verify OIDC `id_token` (Google, Clerk) against JWKS | Already present with a pure-Rust backend, so no new crypto provider. Under the crypto policy, signature verification of *external* IdP tokens is IdP-protocol work, not "vox's own data". Confirm with `vox-crypto` owners whether it should be wrapped in a `vox-crypto` verify helper. |
| `keyring` | 3.6.x, **add features** `apple-native`, `windows-native`, `sync-secret-service` (+ `vendored` only if needed on Linux CI) | Store refresh tokens per account in the OS keychain | Already the Clavis backend. Use it through `vox-secrets`, never call it directly from `vox-gui`. Keep v3; **do not jump to keyring 4** (modular `keyring-core` + store crates, an API change across 4+ crates) in this milestone. |
| `tauri-plugin-deep-link` | 2.x (latest 2.4.x line; pin the exact patch at plan time) | `vox://auth/callback` custom scheme for **email magic link** return, and an optional OAuth fallback | The only sanctioned Tauri 2 way to register a URL scheme. Needed because a magic link clicked in the user's mail client cannot reach an ephemeral loopback port that has already closed. |
| `tauri-plugin-single-instance` | 2.x with `features = ["deep-link"]` | Forward the deep-link URL to the running instance on Windows/Linux | Required alongside deep-link on Windows/Linux. It **must be the first plugin registered** in `main.rs`. macOS is single-instance natively. |

### Supporting Libraries

| Library | Version | Purpose | When to Use |
|---|---|---|---|
| `@tauri-apps/plugin-deep-link` | 2.x (match the Rust plugin minor) | `getCurrent()` (cold start) + `onOpenUrl()` | Only if the UI needs the URL. Prefer handling it in Rust (`app.deep_link().on_open_url`) and emitting a typed `auth://completed` event, so tokens never pass through JS. |
| `axum` 0.8 (existing) | workspace | Loopback callback listener | Already used by `vox-oauth-pkce`. Bind `127.0.0.1:0` (ephemeral), never `localhost`. |
| `open` 5.3.5 (existing, `vox-oauth-pkce` only) | 5.x | Launch the system browser from both CLI and GUI | Reuse this rather than `tauri-plugin-opener`. The same crate works headless for the CLI. Promote it to a workspace dep if a second crate needs it. |
| `url` 2 / `urlencoding` 2 (existing) | workspace | Build authorize URLs, parse callbacks | Already present. |
| `react-resizable-panels` | ^4.22.1 (existing; `components/ui/Resizable.tsx`) | Optional: drag bar on the sidebar | v4 takes pixel sizes (numbers = px), `collapsible` + `collapsedSize={56}` + `minSize={220}` + `collapsedThreshold`. **But see the recommendation below:** a hand-rolled pointer handle is a better fit for a 2-state snap rail. |
| `zustand` ^5 (existing) | 5.x | Account store (`activeAccountId`, `accounts[]`, `sidebarMode`) | Already the UI state lib. Persist only non-secret fields. |
| `lucide-react` (existing) | 1.x | `ChevronLeft`, `LogIn`, `UserRound` icons to match external-booking-app `AppNav` | Already present. |

### Development Tools

| Tool | Purpose | Notes |
|---|---|---|
| Playwright (existing `playwright.config.ts`) | Sidebar drag/snap e2e, account switch, sign-in UI | Extend `e2e/lib/tauriMockShared.ts`, which already mocks identity. Add `auth_*` command mocks. Drive drags with `page.mouse` down/move/up on the handle. |
| `wiremock` (existing dev-dep in `vox-oauth-pkce`) | Fake Google/GitHub/Clerk token and userinfo endpoints | Allows end-to-end Rust tests of the full PKCE exchange without network access. |
| Clerk dev instance + `clerk` MCP/CLI | Create an OAuth application (public client, PKCE) and redirect URLs | Only for the optional Clerk provider. Never a CI dependency. |

## Installation

```toml
# workspace Cargo.toml  [workspace.dependencies]
keyring = { version = "3", features = ["apple-native", "windows-native", "sync-secret-service"] }   # CHANGE (Cargo.lock review)
tauri-plugin-deep-link = "2"                                                                         # NEW
tauri-plugin-single-instance = { version = "2", features = ["deep-link"] }                          # NEW

# crates/vox-gui/Cargo.toml
tauri-plugin-deep-link = { workspace = true }
[target.'cfg(any(target_os = "macos", windows, target_os = "linux"))'.dependencies]
tauri-plugin-single-instance = { workspace = true }
```

```bash
pnpm --dir crates/vox-gui/ui add @tauri-apps/plugin-deep-link   # only if the UI listens directly
```

```jsonc
// crates/vox-gui/tauri.conf.json  (identifier org.vox-foundation.gui)
"plugins": { "deep-link": { "desktop": { "schemes": ["vox"] } } }
// capabilities/default.json: add "deep-link:default"
```

## Provider Integration Facts (drive the `AuthProvider` trait shape)

| Provider | Flow | Client secret? | Notes |
|---|---|---|---|
| **Local offline profile** | None | n/a | Always available. Writes a `users` row in VoxDb with no network. This is the default account. |
| **Google** | Auth code + PKCE (S256) via loopback `http://127.0.0.1:<port>` | **Yes.** Google requires `client_secret` even for "Desktop app" clients. It is not a real secret but must be sent. | Store `VoxGoogleOauthClientId` / `VoxGoogleOauthClientSecret` as new `SecretId`s in `crates/vox-secrets/src/spec/registry/identity.rs`. Scopes `openid email profile`. Verify `id_token` with JWKS (`jsonwebtoken`). |
| **GitHub** | Auth code + PKCE (S256 only) via loopback `127.0.0.1` (port may vary from the registered one). **CLI fallback:** device flow (no secret; already implemented in `vox-populi/src/pairing/device_flow.rs`, reuse it) | **Yes** for the code exchange. Not needed for device flow. | GitHub returns no OIDC `id_token`. Fetch `GET /user` + `/user/emails`. Reuse the existing `VoxGithubOauthClientId`. Device flow must be enabled in the OAuth App settings. |
| **Email magic link** | Not possible without a server, since something has to send the email. **Route it through Clerk** (`strategy: "email_link"` with `redirect_url = vox://auth/callback`) | n/a | That is why deep-link is needed. Clerk enforces same-device/browser by default. Provide an email OTP code fallback (also a Clerk strategy) for the headless CLI and for cross-device clicks. |
| **Clerk (optional)** | Clerk acting as OAuth2/OIDC IdP: `https://<fapi>/oauth/authorize` and `/oauth/token` with PKCE as a **public client** (no secret), plus `/oauth/userinfo`. Discovery: `/.well-known/openid-configuration` | No (public client + PKCE) | Clerk then brokers Google/GitHub/email itself. The desktop sees one OIDC provider, so `ClerkProvider` is just a generic `OidcProvider` with Clerk's discovery URL. Store `VoxClerkOauthClientId` + `VoxClerkFrontendApi` in Clavis. |

**Design consequence:** implement one `OidcLoopbackProvider` (Google, Clerk), one `GithubProvider` (non-OIDC userinfo plus a device-flow variant) and `LocalProvider`. Email magic link exists only when Clerk is configured. When Clerk is absent, the UI hides email rather than faking it.

## Alternatives Considered

| Recommended | Alternative | When to Use Alternative |
|---|---|---|
| Generalize `vox-oauth-pkce` | `oauth2` crate (v5) | If 3+ more providers are needed with refresh, revocation and introspection. Today it would duplicate existing PKCE code and add a dependency (and lock churn). |
| Loopback redirect for OAuth | Deep-link (`vox://`) redirect for OAuth | Google rejects custom schemes for Desktop clients. Use deep-link only for magic link and Clerk (Clerk allows custom-scheme redirect URLs). |
| `open` crate | `tauri-plugin-opener` 2.x | Only if a GUI-only feature needs scoped open permissions. It does not help the CLI. |
| Hand-rolled pointer drag handle (≈60 LoC, `pointerdown` + `setPointerCapture`, snap to 56 or 220 px on release) | `react-resizable-panels` v4 `collapsible` panel | Use RRP if the sidebar should be freely resizable between 220 and N px. The locked decision is "snap between icon rail and full width", a 2-state snap, and RRP would force the whole app shell into a `Group`/`Panel` layout. |
| Clerk as the IdP (OIDC) | Clerk FAPI custom flows over `reqwest` (`/v1/client/sign_ins`, cookie/`__clerk_db_jwt` dance) | Avoid. FAPI is designed for browser SDKs (dev-browser JWT, header-conflict errors). The OIDC IdP surface is the stable, standards-based contract. |

## What NOT to Use

| Avoid | Why | Use Instead |
|---|---|---|
| `@clerk/clerk-react` / `@clerk/clerk-js` inside the Tauri webview | Cookie/origin isolation on the `tauri://` / `http://tauri.localhost` origins, FAPI header conflicts, and it makes Clerk a **hard** UI dependency, which breaks offline and "Clerk optional" | Rust-side OIDC against Clerk. The UI only calls Tauri `auth_*` commands. |
| `@clerk/expo`, community `tauri-plugin-clerk`, `clerk-fapi-rs` | Unofficial or mobile-only, plus supply-chain risk | Same as above. |
| Embedded webview / in-app browser for OAuth | Google blocks embedded user agents, and RFC 8252 forbids them for native apps | System browser via `open`. |
| Storing tokens in `localStorage` / zustand-persist / VoxDb plaintext | Readable by any script or file reader | `vox-secrets` vault keyed `account:<account_id>:refresh_token`, OS keychain first (after the keyring feature fix). |
| `tauri-plugin-stronghold` | Deprecated direction in Tauri 2, and a second secret store that conflicts with the Clavis SSOT | `vox-secrets`. |
| `tauri-plugin-oauth` (community loopback) | Duplicates `vox-oauth-pkce`, GUI-only | `vox-oauth-pkce`. |
| `keyring` 4 / `keyring-core` | Large API refactor, out of scope | `keyring` 3 with native features. |
| `localhost` in redirect URIs | IPv4/IPv6 resolution mismatch, and GitHub/Google prefer the literal | `127.0.0.1` |
| Any vox → vox-ops crate dependency for sync | Violates `vox ci standalone-sovereignty` | A sync trait in vox with an HTTP endpoint configured at runtime. vox-ops implements the server side. |
| New `.py` / `.sh` helper scripts for OAuth test setup | Repo policy | `.vox` scripts. |

## Stack Patterns by Variant

**If Clerk is NOT configured (default, offline-first):**
- Providers: Local (always), Google (loopback), GitHub (loopback or device flow). Email is hidden.
- No deep-link dependency at runtime; the plugin stays registered but unused.

**If Clerk IS configured:**
- One `OidcLoopbackProvider` points at Clerk discovery. Clerk's hosted UI offers Google, GitHub and email link.
- Magic link returns via `vox://auth/callback?...` → `single-instance` → `deep-link` → Rust handler → token exchange.

**CLI (`vox account login`):**
- Same Rust flow. Open the browser with `open`, listen on loopback. With `--device` or no display, use the GitHub device flow or a Clerk email OTP code. Tokens go into the same Clavis vault, so GUI and CLI share accounts.

## Version Compatibility

| Package A | Compatible With | Notes |
|---|---|---|
| `tauri-plugin-deep-link@2.x` | `tauri@2.11.x` | Plugin major must match the Tauri major. Check the plugin's minimum `tauri` patch at plan time. |
| `tauri-plugin-single-instance@2.x[deep-link]` | `tauri-plugin-deep-link@2.x` | Register single-instance **before** deep-link. |
| `@tauri-apps/plugin-deep-link@2.x` | `@tauri-apps/api@^2.11` | Already on api 2.11.1. |
| `keyring@3.6 + sync-secret-service` | Linux needs `libdbus` at build time (or the `vendored` feature) | Possibly impacts the build-toolchain invariant: `vendored` compiles dbus with cc only (no cmake), so verify on the CI image. A Cargo.lock change requires review. |
| `jsonwebtoken@10 rust_crypto` | Google RS256 / Clerk RS256 JWKS | No new TLS or crypto provider. |
| `reqwest@0.12` | All of the above | Do not let any new crate pull reqwest 0.13 (transport-provider ledger). |
| macOS deep links | Need a **bundled** `.app` | `tauri dev` does not register schemes reliably. E2E for magic link must mock the deep-link event, with a manual UAT on a bundled build. |

## Sources

- Repo (HIGH): `Cargo.toml` L235–441 (`reqwest 0.12`, `jsonwebtoken 10`, `keyring "3"` without features, `axum 0.8`, `tauri 2`, `tauri-plugin-dialog/shell 2`); `Cargo.lock` (`keyring 3.6.3` deps = `log`, `zeroize` only; `tauri 2.11.2`; `open 5.3.5`; `jsonwebtoken 10.4.0`); `crates/vox-oauth-pkce/{Cargo.toml,src/pkce.rs}`; `crates/vox-gui/src/main.rs` L75–76; `crates/vox-gui/ui/package.json` (`react-resizable-panels ^4.22.1`, `@dnd-kit`, `zustand ^5`, `@tauri-apps/api ^2.11.1`).
- https://v2.tauri.app/plugin/deep-linking/ and https://v2.tauri.app/plugin/single-instance/ (MEDIUM): scheme config, single-instance first, macOS bundle requirement.
- https://developers.google.com/identity/protocols/oauth2/native-app (MEDIUM): loopback IP redirect, PKCE, client_secret still required for Desktop clients.
- https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps (MEDIUM): PKCE S256 support, loopback port flexibility, device flow, secret still needed for the code exchange.
- https://clerk.com/docs/advanced-usage/clerk-idp and the OAuth applications docs (MEDIUM): `/oauth/authorize`, `/oauth/token`, `/oauth/userinfo`, discovery, public client + PKCE, `email_link` strategy and redirect URLs, same-device enforcement.
- https://docs.rs/keyring/3 (MEDIUM): no default backend in v3, so the mock store is used unless platform features are enabled. v4 is a modular refactor.
- https://github.com/bvaughn/react-resizable-panels v4 README (MEDIUM): numeric sizes = px, `collapsible`/`collapsedSize`/`collapsedThreshold`. The claimed `snapSizes` prop is **LOW** confidence; verify before relying on it.

---
*Stack research for: Axis accounts + external-booking-app-style sidebar (v10.1)*
*Researched: 2026-12-06*
