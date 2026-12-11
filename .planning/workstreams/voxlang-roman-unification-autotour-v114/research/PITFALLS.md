# Milestone v11.4 Research — Pitfalls, CI Gates, Adversarial Copy & CV/VLM Verification Protocol

**Workstream:** `voxlang-roman-unification-autotour-v114`
**Date:** 2026-12-09
**Scope:** Hard-coded Rust/CI/Playwright gates on `README.md` and `docs/src/index.mdx`, live baseline landmines discovered on `main`, mechanical anti-AI-slop & honesty rubric, and fail-closed Multi-Agent CV + VLM + BLAKE3 freshness gates.

---

## Executive Summary: Top 6 Live Landmines Found in Repository Inspection

1. **48 of 64 `docs/src/assets/axis/hd/*.webp` tour slides are STILL stale from `Nov 19 2026`:** `.github/workflows/docs-deploy.yml:119-137` only checks `fs.existsSync(p)` and `!m.gui_source_sha256` without recomputing the tree hash of `crates/vox-gui/**` or checking per-file digests/timestamps. On `2026-12-08`, only `gsd-*`, `harness-health-*`, and `cv-flywheel-{before,after}-*` (16 files) were written; the other 12 slide bases (`urbs-civilization`, `urbs-imperium-inspector`, `chat-multidock`, `harness`, `research`, `memory`, `doc-reader`, `publications`, `theme`, `vox-search`, `scientia`, `discovery` = 48 `.webp` files, plus 17 legacy `.webp` files in `docs/src/assets/axis/`) remain untouched since `Nov 19 07:22–07:23`.
2. **55+ literal raw backticks currently ship unrendered on `voxlang.org` `/` and `README.md`:**
   - `docs-astro/src/components/VoxCarousel.astro:113-118,607-610` injects `s.what`, `s.why`, `s.ai`, and `s.users` via plain JSX `{first.what}` and DOM `el.textContent = text`, while `docs-astro/src/data/carousels.ts:34-395` wraps 55+ identifiers in Markdown backticks (e.g., `` `vox graph` ``, `` `ADR-029` ``, `` `vox-doc-pipeline` ``). Every single one renders as literal `` `...` `` characters in the browser.
   - `README.md:72,88-89` and `docs/src/index.mdx:144-145` (`why_vox` synced block) place Markdown backticks inside raw HTML `<div align="center"><p>...</p></div>` blocks, where CommonMark and MDX **do not parse inline backticks**.
   - `docs-astro/tests/build-output/v89-quality.spec.ts:111-115` missed both leaks because it only regex-scanned `.vox-showcase-body`, `.vox-media-caption`, and `<article class="card">`.
3. **Two pre-existing Rust test/gate landmines are already out-of-sync on `main`:**
   - `README.md:326-329` (`## The CLI`) dropped the literal string ``vox commands --recommended``, which **violates** `check_root_readme_cli_drift` in `crates/vox-cli/src/commands/ci/command_compliance/validators.rs:193-197` (run by `vox ci command-compliance` and `vox ci ssot-drift`).
   - `crates/vox-doc-pipeline/tests/docs_production_audit_e2e.rs:121-124` asserts `index_mdx.contains("1 minute:")`, `"5 minutes:"`, `"15 minutes:"`, and `"## Three ways in"`, whereas `docs/src/index.mdx:53-97` was edited to `"## Pick your starting point"` and `"1 min:"` / `"5 min:"` / `"15 min:"`.
4. **The `vox-lang` MENS Spoke ID vs. Retired `vox-lang` Crate Collision:** `contracts/mens/spoke-scope-policy.v1.yaml:18` defines canonical active spoke `id: vox-lang`, whereas `crates/vox-doc-pipeline/src/claims/resolver.rs:172` registers `("vox-lang", "vox-compiler", "Retired crate; replaced by vox-compiler")` in `RETIRED_CRATE_REPLACEMENTS`. Any prescriptive inline code span `` `vox-lang` `` in `README.md` or `docs/src/**/*.md{,x}` matches `RE_CRATE_NAME` (`extractor.rs:14-15`) and **fails** `vox audit docs --check-drift` as a new retired-crate deficit.
5. **The `docs_orphan_pages` HTML-Link & External-URL Blind Spot:** `build_inbound_link_graph` in `crates/vox-doc-pipeline/src/claims/prune.rs:84,142-150` **only** parses Markdown `[label](relative-or-root-path)` links — it ignores `<a href="...">` JSX/HTML anchors and `https://voxlang.org/...` URLs. Converting `docs/src/index.mdx`’s bottom Diátaxis Markdown table (`index.mdx:206-212`) into JSX `<a href="...">` cards without preserving Markdown links or secondary inbound links will immediately orphan reader-facing pages in `vox ci ssot-drift`.
6. **Roman-Esque Unification vs. Hard-Coded Sky-Blue/Cyan Selectors & Contrast Traps:** `docs-astro/src/styles/reader-layout.css:23-69,575-850`, `VoxCarousel.astro:131-566`, `VoxPlayground.astro:60-296`, and `VoxCvBeforeAfterLoupe.astro:114-358` hardcode dark-obsidian (`#0b0f19`) and neon-cyan (`#22d3ee`, `#38bdf8`) hex literals — the exact palette banned inside `vox-gui` by `audits.ts:444-475,548-561` (`digitalColorLeakCount`, `skyBlueBrassClashCount`). Unifying `voxlang.org` onto Vox Axis’s Roman Carrara / Warm Travertine / Slate tokens requires updating `suite-portal-showcase.spec.ts:238-248` (`effectiveBg` fallback `[248, 250, 252]` / `[11, 15, 23]`) and all 25 contrast-checked selectors simultaneously.

---

## 1. CI & Rust Drift Gate Inspection

### 1.1 Exhaustive Gate Map on `README.md` and `docs/src/index.mdx`

Every Rust gate, pre-push step, and test inspecting `README.md` or `docs/src/index.mdx` is cataloged below with exact file, line range, and failure condition:

| Gate / Test | Exact File & Symbol | Where It Runs | Exact Hard-Coded Checks on `README.md` / `docs/src/index.mdx` |
| :--- | :--- | :--- | :--- |
| **`why_vox` 1:1 Sync** | `crates/vox-doc-pipeline/src/pipeline/lint.rs:556-789` (`SYNCED_BLOCKS`, `lint_readme_sync_paths`, `sync_readme_to_frontpage`), called from `pipeline/mod.rs:570-576` | **Every** `vox-doc-pipeline` run (even scoped `--paths`!), pre-push `doc-lint`, `docs-quality.yml:120`, `docs-deploy.yml:99` | Requires `<!-- ANCHOR: why_vox --> ... <!-- ANCHOR_END: why_vox -->` in `README.md` and `{/* SYNC-FROM-README: why_vox */} ... {/* SYNC-END: why_vox */}` in `docs/src/index.mdx`. Compares whitespace-collapsed text after path normalization (`docs/src/assets/` / `./assets/` → `/assets/`, ` />` → `>`). Missing either file or either marker is a hard `LintError`. |
| **`readme-assets` Raster Guard** | `crates/vox-cli-ci/src/readme_assets.rs:12-54` (`FILES = ["README.md", "docs/src/index.mdx"]`, `violations`) | Fast pre-push (`pre_push.rs:576-580` whenever `README.md`, `docs/src/index.mdx`, `llms.txt`, or `vox-doc-pipeline` changes) and `--complete` | Hard-bans **any** `srcset=`, `<source`, `<img ... src="...svg">`, or `![](...svg)` anywhere in `README.md` or `docs/src/index.mdx` (case-insensitive regex over raw file text — **even inside HTML/MDX comments or JSX!**). Fails if either file is missing. |
| **`command_compliance` README Guard** | `crates/vox-cli/src/commands/ci/command_compliance/validators.rs:135-199` (`check_root_readme_cli_drift`), called from `command_compliance/mod.rs:104,130` | `vox ci command-compliance` & `vox ci ssot-drift` stage `command_compliance` (`ssot_drift.rs:254-258`) | 1. Bans stale paths `docs/src/ref-cli.md`, `docs/src/faq.md`.<br>2. Bans 7 long-form headers (`## What Vox Saves You`, `### No Duplicate Type Definitions`, `### No Separate API Layer`, `### No Null Checks, No Runtime Surprises`, `### Durable Workflows That Survive Crashes`, `### Persistent Actors`, `### AI Agents out-of-the-box`, `## Installation`).<br>3. Requires `https://voxlang.org`; bans `https://vox-lang.org`.<br>4. Requires `## The CLI` section.<br>5. Inside `## The CLI`, bans `\b(vox doc|vox schola train|vox dashboard|vox agent list)\b` and **requires** `vox commands --recommended`. |
| **`index.mdx` E2E Substring Test** | `crates/vox-doc-pipeline/tests/docs_production_audit_e2e.rs:111-132` (`phase_199_to_201_show_dont_tell_and_concept_art_b_craft`) | `cargo nextest run -p vox-doc-pipeline` | Asserts `docs/src/index.mdx` does **not** contain `"Progressive Onboarding"`, `"Tier 1:"`, `"Tier 2:"`, `"Tier 3:"`, and **does** contain `"1 minute:"`, `"5 minutes:"`, `"15 minutes:"`, `"## Three ways in"` *(currently drifted vs `index.mdx`!)*. Also asserts `VoxPlayground.astro` contains `"editor-line-gutter"`, `"code-highlight-layer"`, `"highlightCodeBlock"`, `"data-target-id={t.id}"`, and all 6 target IDs (`runtime`, `sql`, `rust`, `client`, `ui`, `mcp`). |
| **`check_docs_ssot` Stale Ref Guard** | `crates/vox-cli/src/commands/ci/run_body_helpers/docs.rs:203-342` (`check_stale_doc_and_workflow_refs`) | `vox ci ssot-drift` stage `check_docs_ssot` (`ssot_drift.rs:204-208`) | Scans `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, `docs/**` (note: `.md`/`.yml`/`.yaml`/`.mdc`/`.rs` extensions — `.mdx` skipped by `ext` check at line 300, `README.md` scanned) for `DOC_BANNED`, `NOMENCLATURE_DOC_BANNED` (`reference/mens.md`, `reference/mens-ssot.md`, `crates/vox-codex-api/`), and `DOC_PATH_BANNED` (`docs/how-to-ai-agents.md`, `docs/src/how-to-ai-agents.md`). |
| **`check-links` Internal Link & Anchor Verifier** | `crates/vox-cli-ci/src/check_links.rs:67-383` (`run`, `check_anchor`) | Scoped pre-push (`pre_push.rs:678-695` on changed `.md`), heavy pre-push (`pre_push.rs:671-676`), `docs-quality.yml:170` | Checks all `[text](target#anchor)` Markdown links in `README.md` and `docs/src/**/*.md` (note: `collect_markdown_files` at line 361 filters `ext == "md"`, while Starlight `starlight-links-validator` + `lychee` + `v89-quality.spec.ts` validate `index.mdx` output). Enforces `<= 3` directory depth under `docs/src/`. |
| **Doctest Compiler Gate** | `crates/vox-doc-pipeline/src/pipeline/doctest.rs` (via `lint.rs:188` & `vox ci doctest-md --strict`) | Pre-push `doctest-md`, `vox-doc-pipeline --lint-only`, `docs-quality.yml:126` | Compiles **every** ```` ```vox ```` code fence in `docs/src/index.mdx` and `docs/src/**/*.md{,x}` via `vox-compiler` (`// vox:skip` is rejected in `docs_production_audit_e2e.rs:89-99` on non-archive tutorials/reader docs). Note: `README.md` is outside `docs/src/`, so `README.md`'s ```` ```vox ```` block (`README.md:111-140`) is **not** compiled by `vox-doc-pipeline` unless tested explicitly — always run `vox check` on any `README.md` snippet! |
| **Frontmatter & Facet Exemptions on `index.mdx`** | `crates/vox-doc-pipeline/src/pipeline/lint.rs:383-481` & `facets.rs:245-264` | Every `vox-doc-pipeline` run | `docs/src/index.mdx` **requires** valid frontmatter (`title`, `description`, `category` in `VALID_CATEGORIES`, `status` in `VALID_STATUS`, **never** hand-authored `last_updated` or `last_verified`), **but** is explicitly exempt from W3C SKOS `topic`/`domain` facets and `<!-- kb:summary -->` (`facets.rs:263`: `rel != "docs/src/index.mdx"`). |
| **`docs_cli_claims` Gate** | `crates/vox-cli/src/commands/ci/docs_cli_claims.rs:376-414,500-571` | `vox ci ssot-drift` stage `docs_cli_claims` (`ssot_drift.rs:482-485`) | Scans `Scope::AgentFiles` and `Scope::ReaderFacing` (`is_reader_facing_page` = `/tutorials/`, `/reference/`, `/how-to/`, `/explanation/`, `/concepts/` with `status: current`). Note: `README.md` and `docs/src/index.mdx` are **not** matched by `is_reader_facing_page`, **HOWEVER** they **ARE** scanned by `vox audit docs --check-drift` (`is_active_corpus_page` at `gate.rs:94-114`)! |
| **`capability-snapshot` Legacy Command** | `crates/vox-cli-ci/src/capability_snapshot.rs:6-28` | Manual CLI subcommand `vox ci capability-snapshot` (not in `ssot_drift_stages` or `.github/workflows/`) | Looks for `<!-- ANCHOR: tier_table -->` in `README.md` (already removed in July 2026 redesign per `lint.rs:550-555`). Do not invoke `vox ci capability-snapshot`; do not re-add `tier_table` to `README.md`. |

---

### 1.2 Answering Each Specific CI Gate Question & Prescribing the v11.4 Fix

#### A. Does `vox ci ssot-drift` check `<!-- ANCHOR: why_vox -->` / `{/* SYNC-FROM-README: why_vox */}`? How to collapse/imply `Why Vox` cleanly?
- **Exact enforcement point:** `vox ci ssot-drift` itself (`ssot_drift.rs:202-521`) does **not** directly call `lint_readme_sync_paths`; **`vox-doc-pipeline` does** at `crates/vox-doc-pipeline/src/pipeline/mod.rs:570-576` → `crates/vox-doc-pipeline/src/pipeline/lint.rs:556,760-789` (`const SYNCED_BLOCKS: &[&str] = &["why_vox"];`). Crucially, `mod.rs:565-576` runs `lint_readme_sync_paths` **unconditionally on every `vox-doc-pipeline` invocation**, including scoped fast pre-push runs (`--paths=...`), `docs-quality.yml:120` (`vox-doc-pipeline --lint-only`), and `docs-deploy.yml:99` (`cargo run -p vox-doc-pipeline`).
- **Trap if you merely delete or condense `{/* SYNC-FROM-README: why_vox */}` in `docs/src/index.mdx`:** `vox-doc-pipeline` will immediately fail with `LintKind::ReadmeSyncMissingBlock { block: "why_vox" }` (or `LintKind::ReadmeSyncDrift` if shortened on only one side).
- **Opinionated Architectural Prescription — Do Option 1 (Retire `why_vox` from `SYNCED_BLOCKS`), NOT a hidden `<details>` hack:**
  1. In `crates/vox-doc-pipeline/src/pipeline/lint.rs:556`, change `const SYNCED_BLOCKS: &[&str] = &["why_vox"];` to `const SYNCED_BLOCKS: &[&str] = &[];` (matching how `how_vox` and `tier_table` were cleanly retired from `SYNCED_BLOCKS` in the 2026-07-23 redesign — see comment at `lint.rs:550-555`!). Keep the unit tests in `lint.rs:1021-1122` (they pass explicit `&["demo"]` slices, so they stay green!) and update the single integration fixture in `crates/vox-doc-pipeline/src/pipeline/mod.rs:859-900` if it tests `SYNCED_BLOCKS`.
  2. Update `docs/src/contributors/frontpage-editorial-style-2026.md:49` and `docs-astro/README.md:67,78,89` (plus mirror `voxlang.org/README.md`) to state that `voxlang.org` demonstrates *Why Vox* directly through the interactive 6-target `<VoxPlayground />` and architectural proof cards rather than duplicating `README.md`'s prose section verbatim.
  3. Remove `<!-- ANCHOR: why_vox -->` / `{/* SYNC-FROM-README: why_vox */}` markers cleanly so `README.md` owns the concise technical thesis + `schema-fragmentation.webp` raster figure for GitHub readers while `docs/src/index.mdx` stays zero-redundancy and visual-first.

#### B. Exact headings and strings `command_compliance` requires in `README.md`
In `crates/vox-cli/src/commands/ci/command_compliance/validators.rs:135-199` (`check_root_readme_cli_drift`):
1. **Required H2 heading:** Exact line `## The CLI` (parsed by `markdown_section(readme, "## The CLI")`, which slices from `## The CLI` until the next `## ` heading or `---` / EOF).
2. **Required discovery command inside `## The CLI`:** Must contain literal substring `vox commands --recommended` (`validators.rs:193`). **Fix immediately in `README.md:328`**: add ``Run `vox commands --recommended`, `vox --help`, or `vox explain <capability>`...`` so `vox ci command-compliance` returns to green.
3. **Required URL:** `https://voxlang.org` (`validators.rs:163`).
4. **Forbidden headings anywhere in `README.md`:** `## What Vox Saves You`, `### No Duplicate Type Definitions`, `### No Separate API Layer`, `### No Null Checks, No Runtime Surprises`, `### Durable Workflows That Survive Crashes`, `### Persistent Actors`, `### AI Agents out-of-the-box`, `## Installation` (`validators.rs:145-154`).
5. **Forbidden strings:** `https://vox-lang.org`, `docs/src/ref-cli.md`, `docs/src/faq.md`, and (inside `## The CLI`) `vox doc`, `vox schola train`, `vox dashboard`, `vox agent list`.

#### C. How `docs_orphan_pages` detects orphaned docs (and how to prevent orphans during v11.4 reshaping)
- **Exact mechanism (`crates/vox-cli/src/commands/ci/docs_orphan_pages.rs:29-158` + `crates/vox-doc-pipeline/src/claims/prune.rs:73-203`):**
  1. `docs_orphan_pages::run` collects all `status: current` reader-facing pages (`/tutorials/`, `/reference/`, `/how-to/`, `/explanation/`, `/concepts/` excluding `*.generated.md`, `changelog.md`, `index.md`, `index.mdx`, `.well-known/`, `archive/`) plus all `.md`/`.mdx` files in `docs/src/tutorials/`.
  2. `prune::build_inbound_link_graph` scans `docs/src/**/*.{md,mdx}` (non-archive) plus root guides `["AGENTS.md", "README.md", "CONTRIBUTING.md", "CLAUDE.md", "GEMINI.md"]`.
  3. **CRITICAL REGEX TRAP (`prune.rs:84,139-181`):** It strips inline code (`` `[^`]*` ``) and matches **only** Markdown links `\[[^\]]*\]\(([^)]+)\)`, skipping any target starting with `http://`, `https://`, `#`, `mailto:`, `file:`, or `javascript:`.
     - **HTML/JSX `<a href="/tutorials/tut-getting-started/">` links inside `.mdx` cards or `README.md` `<div align="center">` blocks DO NOT COUNT as inbound links!**
     - **`https://voxlang.org/...` links in `README.md` DO NOT COUNT as inbound links!**
  4. **Pages with low inbound link margin (measured from `prune-report.v1.json` + live `rg`):**
     - `docs/src/how-to/how-to-ai-agents.md` (inbound only from `docs/src/index.mdx` and `docs/src/how-to/index.md`)
     - `docs/src/reference/ref-decorators.md` (inbound only from `docs/src/index.mdx` and `docs/src/reference/codex-http-api.md`)
     - `docs/src/contributors/contributor-hub.md` (`AGENTS.md`, `README.md`, `docs/src/index.mdx`, `documentation-governance.md`)
     - `docs/src/tutorials/tut-getting-started.md` and `docs/src/reference/stability.md` (linked from `README.md:304,360`, `docs/src/index.mdx:199,208`, and 2–3 peer docs)
     - Note on `schema-fragmentation`: `docs/src/assets/schema-fragmentation.webp` is a raster image asset (not a `.md` page, so `docs_orphan_pages` never flags it), while `docs/src/explanation/why-vox-for-ai.md` has inbound Markdown links from `expl-architecture.md:303`, `expl-rosetta-inventory.md:388`, `how-to-ai-agents.md:112`, and `index.mdx:210`.
  5. **Prescription:** Keep the compact Diátaxis Markdown link table at the bottom of `docs/src/index.mdx` (`index.mdx:204-212`) using **standard Markdown `[Label](/route/)` syntax** (never convert that footer directory to HTML `<a>` tags!), and always run `vox ci ssot-drift` (or `cargo test -p vox-cli docs_orphan_pages`) after editing links on `README.md` or `docs/src/index.mdx`.

#### D. How `vox audit docs --check-drift` (`drift_gate`) flags `vox-lang` spoke IDs vs. retired crate `vox-lang` and CLI subcommands
- **Exact call chain:** `crates/vox-cli-research/src/audit.rs:833-900` (`run_docs_audit` with `--check-drift`) → `vox_doc_pipeline::claims::scan_corpus` (`claims/mod.rs:67-118`, which scans **every** `.md` and `.mdx` under `docs/src/` **plus root `README.md` and `AGENTS.md`**!) → `evaluate_corpus_ratchet` (`claims/gate.rs:224-239`, active because `contracts/reports/docs-freshness/corpus-ratchet.v1.json` exists on disk!).
- **Why `vox-lang` triggers a false-positive retired-crate failure:**
  1. `extractor.rs:14-15,291`: Any inline code span matching `^vox-[a-z0-9]+(?:-[a-z0-9]+)*$` (such as `` `vox-lang` ``) is classified as `MentionKind::CrateName`. Unless the surrounding 90 bytes / same line contain a historical cue (`retired`, `deprecated`, `replaced by`, `formerly`, `e.g.`, `for example`, etc. at `extractor.rs:189-212`) or frontmatter `status` is `research`/`roadmap`/`legacy`/`deprecated`, its role is `MentionRole::Prescribes`.
  2. `resolver.rs:171-175,455-477,850-857`: `RETIRED_CRATE_REPLACEMENTS` maps `"vox-lang"` → `"vox-compiler"`. `GroundTruthRegistry::load` loads `catalog.toml`, `.vox/repositories.yaml`, and `vox-graph-corpora.v1.yaml` into `known_vox_identifiers`, **not** `contracts/mens/spoke-scope-policy.v1.yaml`! Thus `` `vox-lang` `` resolves to `ResolutionStatus::Retired` and fails `--check-drift`!
  3. **Prescription for `vox-lang` spoke references:**
     - **In docs/prose (`README.md`, `docs/src/index.mdx`, tutorials):** Write `` `--spoke vox-lang` ``, `` `spoke:vox-lang` ``, or `` `vox-lang` spoke ``? Careful: `` `vox-lang` spoke `` STILL has `` `vox-lang` `` inside backticks and WILL FAIL! Put the qualifier **inside** the code span: `` `spoke:vox-lang` `` or `` `--spoke=vox-lang` `` (neither matches `RE_CRATE_NAME` nor `CliCommand`), or plain bold **vox-lang** spoke without backticks.
     - **Do NOT blindly add `"vox-lang"` to `known_vox_identifiers` in `resolver.rs:459`**, because `resolver.rs:474` (`!known_vox_identifiers.contains(old_name)`) would globally disable retired-crate detection for genuine stale crate references to `vox-lang`! If we enhance `extractor.rs`, add `"spoke"` to a narrower context rule only when `` `vox-lang` `` is immediately preceded/followed by `spoke`.
- **How CLI subcommands and flags are checked by TWO separate gates:**
  1. `vox audit docs --check-drift` (`resolver.rs:887-995`): Checks every inline `` `vox ...` `` and fenced `vox ...` / `$ vox ...` against `contracts/cli/command-registry.yaml` + `CLAP_TOP_ALIASES` (`fab`, `clavis`, `rec`, `graphify`, `search`, `bapp`, `ludus`, `gsd`, `axis`, `orchestrator`, `oc`, `models`, `oratio`, `plugin-bundle`). Unknown subcommands or retired commands (`mens train-uv`, `schola`, or registry `status: retired`) fail the ratchet on **all active docs including `README.md` and `docs/src/index.mdx`**.
  2. `docs_cli_claims` (`crates/vox-cli/src/commands/ci/docs_cli_claims.rs:84-270`): Goes even deeper on `status: current` reader-facing pages and `AGENTS.md`/`CLAUDE.md`/`GEMINI.md`/`.cursor/rules/*.mdc` — it builds the **live `clap` command tree** (`crate::command_catalog::build_catalog()`) and validates **every `--long-flag`** (`CliVerdict::UnknownFlag`) as well as rejecting `(planned...)` annotations next to commands that already exist (`stale_planned_claims` at lines 272-318). Never invent an illustrative `--flag` in any `vox ...` command span!

---

### 1.3 Complete Inventory of Playwright Assertions in `docs-astro/tests/` Touching `/` and Frontpage Components

Update these tests **intentionally in the same plan task** whenever changing frontpage DOM structure, theme tokens, carousels, or copy:

1. **`docs-astro/tests/suite-portal-showcase.spec.ts` (478 lines — Primary Frontpage Gate, runs across `['dark', 'light']`):**
   - **Lines 98–109:** Requires visible `data-testid="vox-suite-portal-hero"`, `data-testid="progressive-onboarding-tiers"`, `data-testid="vox-compiler-playground"`, `data-testid="axis-tour-carousel"`, and **`page.locator('#why-vox')`** (`await expect(whyVox).toBeVisible()`).
   - **Lines 110–116:** Asserts `carouselBox.y < whyBox.y` (`axis-tour-carousel` must sit above `#why-vox`!). **If `#why-vox` is removed or renamed on `docs/src/index.mdx`, lines 102, 108, 111–116, and 205–209 WILL FAIL unless updated!**
   - **Lines 119–151:** Hardcodes `axis-tour-carousel` counter `'1 / 10'` (`[data-carousel-counter]`), `[data-carousel-img]` `src` regexes for slide 0 (`urbs-civilization-${theme}-1280.webp`), slide 1 via `[data-carousel-next]` (`urbs-imperium-inspector-${theme}-1280.webp`), slide 4 via `[data-slide-idx="4"]` (`research-${theme}-1280.webp`), `[data-carousel-theme-toggle]` flipping `${theme}` ↔ `${other}`, `[data-carousel-prev]` to slide 3 (`harness-${theme}-1280.webp`), and slide 9 via `[data-slide-idx="9"]` (`gsd-${theme}-1280.webp`). **Note:** Currently `carousels.ts` has 10 slides where index 3 is `harness`, index 4 is `research`, index 9 is `gsd` — notice `tour-manifest.v1.json:24-35` actually lists a *different* slide order (`gsd` at index 3, `theme` at index 9) because `carousels.ts` is still hand-authored instead of driven by `tour-manifest.v1.json`! Unifying `carousels.ts` with `tour-manifest.v1.json` requires updating lines 122–159!
   - **Lines 153–160:** Loops `i = 0..9` on `axis-tour-carousel`, clicking `[data-slide-idx="${i}"]` and asserting `[data-carousel-what]`, `[data-carousel-why]`, `[data-carousel-ai]`, `[data-carousel-users]` each have `innerText().trim().length > 20`.
   - **Lines 162–179:** Asserts `data-testid="vox-core-subsystems-carousel"` has counter `'1 / 12'`, loops `i = 0..11`, requires `[data-carousel-img]` or `[data-carousel-codewrap]` visible, and asserts `[data-carousel-code]` `scrollWidth <= clientWidth + 2`.
   - **Lines 180–185:** Asserts `vox-compiler-playground` has `1` `.target-tabs-bar`, `6` `.target-tab`, `4` `.playground-tab`, and `0` `.secondary-tabs-bar`.
   - **Lines 186–204:** Asserts `data-testid="cv-flywheel-before-after-loupe"` is visible, `[data-loupe-before]` matches `cv-flywheel-before-${theme}-1280.webp$`, `[data-loupe-after]` matches `cv-flywheel-after-${theme}-1280.webp$`, and clicking `[data-loupe-set="100" | "0" | "52"]` updates `[data-loupe-slider]` value.
   - **Lines 205–210:** Asserts `page.locator('#why-vox ~ div img').first()` `currentSrc` matches `/schema-fragmentation\.webp$/`.
   - **Lines 211–230:** Scrolls every `main img` into view and asserts `img.complete && img.naturalWidth > 0`.
   - **Lines 231–303:** Programmatic WCAG 2.1 AA (`>= 4.5:1`) contrast loop across 25 class selectors (`.vox-home-kicker`, `.vox-home-title`, `.vox-home-lead`, `.vox-home-sublead`, `.vox-hero-btn-{primary,secondary,gold,ghost}`, `.vox-tier-{title,body,btn-cyan-bottom,btn-amber,btn-emerald}`, `.carousel-{tab,theme-btn,nav-btn,counter,brand-label,badge,title,desc,link}`, `.vox-media-caption`, `.vox-details-summary`). **Trap:** `effectiveBg` (lines 238–248) ignores `background-image` gradients and only trusts `backgroundColor` when `alpha >= 0.85`, falling back to hardcoded `[248, 250, 252]` (light) or `[11, 15, 23]` (dark)! In Roman-esque CSS, always set an opaque or `>= 0.90` alpha `background-color` alongside any `radial-gradient` / `linear-gradient` on cards and buttons, and update lines 247's root fallback RGB to match the new Roman Carrara / Slate `:root` `--sl-color-bg`!
   - **Lines 304–373 & 414–430:** `auditRowAlignments` (`<= 2px` top/height delta across 7 button groups and 3 card grids), `assertNoClippedControls` (`scrollWidth <= clientWidth + 2`), and `assertHeroAndTiersSingleRow` (all `.vox-home-actions a` on 1 row; all 3 `.vox-tier-card` on 1 row with equal heights `<= 2px`) at **both `1440×900` and `1280×800`**! **Trap:** Adding a 4th long CTA button to `.vox-home-actions` or widening padding at `1280×800` (where Starlight's left sidebar + right TOC are open!) wraps `.vox-home-actions` onto 2 rows and fails line 346!
   - **Lines 374–393:** Slogan repetition cap (`<= 2` matches of `one .vox file|module | single-file full-stack | in one .vox`) and banned promotional wording regex.
   - **Lines 433–475:** Visits `/how-to/how-to-axis-workbench/`, `/tutorials/tut-deep-research-and-scientia/`, and `/tutorials/tut-knowledgebase-and-openwiki/` (`data-testid="tut-kb-visual-showcase"`), checking zero broken images and `<= 2px` row alignments.

2. **`docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts` (408 lines — WAN Perf & Image Geometry Gate):**
   - **Lines 278–298 & 383–388:** Runs 3 cold-cache `10 Mbps down / 5 Mbps up / 40 ms RTT` CDP WAN loads + 3 unthrottled loads at `1440×900`; asserts `eagerImageBytes < 200_000`, `eagerTotalBytes < 500_000`, `clsAfterScroll <= 0.015`, `preloadCount >= 1` (`head link[rel="preload"][as="image"]`).
   - **Lines 301–333 & 378–381:** Asserts zero horizontal overflow and zero broken `main img:not([hidden])` across `1440×900` and `390×844` in `dark` and `light`.
   - **Lines 389–405:** Asserts `imgs.length >= 5`, and for **every** `main img:not([hidden])`: `hasWidthAttr === true`, `hasHeightAttr === true`, `naturalWidth > 0`, `objectFit !== 'cover'`, `aspectDrift <= 0.03`, `attrAspectDrift <= 0.03`; if `src.includes('vox_hero_banner')` requires `fetchpriority="high"` and `loading !== 'lazy'`, while **every other image** MUST have `loading="lazy"` and `decoding="async"`! **Trap:** If you rename `vox_hero_banner.webp` without updating line 398, the hero banner will fail `below-fold image must lazy load`! Keep the filename `vox_hero_banner.webp`.

3. **`docs-astro/tests/build-output/v89-quality.spec.ts` (129 lines — Build-Output HTML Gate, runs in `docs-quality.yml:253`):**
   - **Lines 13–87:** Verifies every internal `href`, `#anchor`, and `<img src>` across `index.html`, `tutorials/`, `how-to/`, `explanation/`, and `contributors/` resolves on disk in `dist/` with `size > 0`.
   - **Lines 89–101:** Single `<h1>` on `.mdx` tutorials (`main:has(.vox-home-hero) .content-panel:has(> .sl-container > h1#_top) { display: none; }` in `reader-layout.css:500` hides Starlight's duplicate H1 on `/`, though note `dist/index.html` still contains two `<h1>` tags in raw HTML if `_top` is emitted — keep `v89-quality` scoped or strip duplicate `<h1>` cleanly).
   - **Lines 103–128:** Backtick leak scan over `.vox-showcase-body`, `.vox-media-caption`, and `<article class="card">` (must be expanded in v11.4 to scan **all** visible elements on `index.html` outside `<code>`/`<pre>`/`<textarea>`/`<script>`!).

4. **`docs-astro/tests/reader-layout.spec.ts` (188 lines — runs in `docs-quality.yml:266`):**
   - **Lines 15–155:** Tests `landing` (`/`) and `docs` (`/tutorials/tut-getting-started/`) across `1280×800`, `800×1024`, `375×667` in `dark` and `light`; clicks `#vox-sidebar-pin-toggle` and `#vox-toc-edge` and asserts `.sl-markdown-content > p` and `main .content-panel:last-of-type > .sl-container` expand horizontally when rails collapse! **Trap:** `docs/src/index.mdx` MUST retain at least one direct `.sl-markdown-content > p` paragraph (currently line 118 under `## Captured compiler projections`) or `firstP` in `reader-layout.spec.ts:61,70,88` returns `pWidth: 0` and **fails `expect(leftHidden.pWidth).toBeGreaterThan(bothOpen.pWidth)` at line 88**!
   - **Lines 157–187:** Verifies `header.header starlight-theme-select select` and GitHub icon link are visible and `auto` tracks OS `prefers-color-scheme`.

5. **`docs-astro/tests/trust-signals.spec.ts` (lines 36–41, 79–81):** Asserts `/` (`landing`) renders **zero** `.vox-trust-banner` elements.
6. **`docs-astro/tests/smoke.spec.ts` (lines 30–43, 118–167):** Asserts `/` returns HTTP 200, title matches `/Vox/`, HTML does not contain `@endpoint`, `@table type`, `@mcp.tool`, or any pattern from `contracts/documentation/retired-symbols.v1.yaml`.

---

## 2. Adversarial Copy & Anti-AI-Slop Rubric (`COPY-GATE-v114`)

All front-facing copy across `README.md`, `docs/src/index.mdx`, `docs-astro/src/data/carousels.ts`, `docs-astro/src/data/playground/presets.json`, `crates/vox-gui/README.md`, and `docs-astro/README.md` MUST pass six mechanical and editorial gates.

### 2.1 Register & Voice Contract (Extending `frontpage-editorial-style-2026.md`)
- **News-report register:** Write in third person, present tense, concrete subject-verb-object sentences (`<= 24` words median sentence length). State **what** the mechanism does, **why** that design avoids a specific failure mode, and **what limit applies today**.
- **Numbers & links beat adjectives:** Every numeric claim (`63.7%`, `35` checks, `82.0% vs. 68.0%`, `424` MCP tools, `1,444` CLI operations, `33` GUI views, `7` `.vox`-compiled views, `16` held-out suites) MUST link to or cite its reproducible contract/benchmark artifact and match the generated catalog count.

### 2.2 Expanded Banned Promotional & AI-Slop Lexicon (Hard Fail = 0 Matches)
Upgrade the Playwright & Rust copy-audit regex from the 17-word v9.0 list (`suite-portal-showcase.spec.ts:389`) to the full **v11.4 Anti-Slop Pattern Set**:

1. **Banned Hype Adjectives & Verbs (Case-Insensitive Word-Boundary Match):**
   `revolutionary`, `seamless(ly)?`, `blazing(ly)?`, `cutting-edge`, `game-changing`, `supercharge[sd]?`, `unlock(s|ed|ing)?`, `effortless(ly)?`, `next-generation`, `next-gen`, `world-class`, `best-in-class`, `magical`, `turnkey`, `zero[- ]drift`, `10x`, `unleash(es|ed|ing)?`, `empower(s|ed|ing)?`, `elevate[sd]?`, `streamline[sd]?`, `paradigm[- ]shift`, `battle-tested`, `production-ready`, `enterprise-grade`, `industrial-strength`, `bulletproof`, `future-proof`, `hyper-?scale`, `synergy`, `holistic`, `delve[sd]?`, `tapestry`, `testament to`, `it's not just .* it's`, `not only .* but also` (when used as rhetorical padding), and bare `"100%"` guarantees (except measured test pass ratios like `48/48` or image decode checks).
2. **Banned Punctuation / Formatting Slop:**
   - **Em-dash density cap:** At most **1 em-dash (`—`) per paragraph or card** (`<= 8` across all rendered prose on `/`). AI-generated copy habitually chains `—` clauses in every sentence; replace with periods, colons, or parentheses.
   - **Zero raw emojis** (`\p{Extended_Pictographic}`) in headings, badges, buttons, tabs, or prose (matching `audits.ts:295-320` `rawEmojiCount === 0`).
   - **Zero fake bracketed button labels** (`[ RUN ]`, `[ OPEN ]` — matching `audits.ts:322-325` `bracketedLabelCount === 0`).
   - **Zero internal codename/jargon leaks without plain-English gloss on first mention:** Never drop unglossed internal identifiers (`Clap Dispatcher`, `WR-08`, `CategoryFlip`, `FileAffinityMap`, `IMRaD`, `Ludus`, `DEI`) onto `/` (matching `audits.ts:571-589` and `visus_review/prompt.rs:103-112`).

### 2.3 Mechanical Repetition & Slogan-Echo Detectors
- **Single-Home Rule per Claim:**
  - *4-layer schema projection (`table` → SQL + Rust + TS/UI + MCP):* Stated **once** on `/` (in the `<VoxPlayground />` section). Cap matches of `/one\s+\.vox\s+(?:file|module|declaration)|single-file\s+full-stack|in\s+one\s+\.vox/gi` on `/` to **`<= 1`** (tightened from `<= 2`).
  - *`82.0% vs. 68.0%` (`p = 0.0031`) benchmark:* Stated **once** on `/` (with explicit author-run + single-distribution caveat and methodology link) and **at most twice** in `README.md` (tour caption + status matrix row). Never repeat the same statistic inside hero lead, onboarding cards, carousel slide, and prose heading simultaneously.
  - *`63.7%` Syntax-K token reduction & `35` VUV v2 checks:* At most **2 occurrences** across all visible text on `/` (including active carousel slide).
- **Trigram / 5-gram Duplicate Detector:** No non-code 6-word phrase (`6-gram`) may appear more than **once** in visible prose on `docs/src/index.mdx` or more than **twice** in `README.md` (excluding table column headers and URLs).

### 2.4 Copy Density & Scannability Budgets
- **Hero (`[data-testid="vox-suite-portal-hero"]`):**
  - Kicker: `<= 10` words (must state `Pre-1.0 research software`, workspace version `0.6.0`, and `Apache-2.0`).
  - Lead (`<p class="vox-home-lead">`): `<= 32` words, `1` sentence.
  - Epigraph (`Hawthorne`): Keep compact (`<= 72px` height on desktop) or collapsible so above-the-fold hero + CTAs + banner fit cleanly within `1440×900` without pushing CTAs off-screen.
  - Hero CTAs (`.vox-home-actions a`): Exactly `3` buttons, each `<= 24` characters, single horizontal row at both `1440×900` and `1280×800`.
- **Onboarding Cards (`.vox-tier-card`):** `3` cards, single row at `>= 1024px`, card body `<= 22` words + `3` bullets of `<= 8` words each.
- **Carousel Slides (`carousels.ts` — `what`, `why`, `ai`, `users`):** Each field `25..175` characters (`1` crisp sentence, `> 20` chars to satisfy `suite-portal-showcase.spec.ts:157`, `<= 175` chars so footer height never jumps by `> 24px` between slides).

### 2.5 Zero Raw Backticks in HTML, MDX Cards, Captions & Carousels (`rawBacktickCount === 0`)
- **Root Cause Fix 1 (`VoxCarousel.astro`):** Replace raw `textContent` injection on `[data-carousel-what]`, `[data-carousel-why]`, `[data-carousel-ai]`, `[data-carousel-users]`, and `[data-carousel-codenote]` with a tiny deterministic HTML-escaping inline-code renderer (`renderInlineCode(str)` that escapes `& < > "` first, then converts `` `([^`]+)` `` into `<code class="carousel-inline-code">$1</code>`), AND render initial SSR slide fields through the same helper via `set:html={renderInlineCode(first.what)}`. That immediately fixes all **55+ raw backtick leaks** in `carousels.ts`!
- **Root Cause Fix 2 (`README.md` & `docs/src/index.mdx` HTML blocks):** Inside any `<div align="center">`, `<p>`, `<figure>`, `<details>`, or JSX card element, **never use Markdown backticks** — always use `<code>...</code>` (or `<span class="vox-tier-code">...</span>`).
- **Fail-Closed DOM Gate:** Walk every `Node.TEXT_NODE` under `document.querySelector('main')` whose ancestor is **not** `code, pre, textarea, script, style, [data-code-literal="true"]` — **AND** repeat after clicking through every slide (`0..N-1`) of every `<vox-carousel>` on the page! Any text node containing `` ` `` fails the build (`rawBacktickCount === 0`).

### 2.6 Strict 4-Grade Honesty Contract (`Working` / `Prototype` / `Research` / `Not started`)
- **Allowed grades:** Strictly `Working`, `Prototype`, `Research`, `Not started`. **Nothing goes above `Working`** (never `Stable`, `Production`, `GA`, `Complete`, or `Shipped` as a maturity grade).
- **Mandatory caveats adjacent to claims:**
  1. Pre-1.0 research prototype banner at top of `README.md` and `docs/src/index.mdx` hero kicker (`install from source with Cargo; no prebuilt binary release yet`).
  2. `vox build` server codegen rows/notes must disclose the `VOX_REPO_ROOT` external-compile constraint until standalone crate publishing removes it.
  3. The `82.0% vs. 68.0%` (`N = 100`, McNemar `p = 0.0031`) benchmark must state it is an author-run multi-turn compiler-feedback benchmark on one seeded task suite and link `/architecture/vox-vs-ts-empirical-benchmark-2026/`.
  4. Carousel/workbench captions must disclose when captures run against seeded harness data (`VoxGuiTourCarousel.astro:12`).

---

## 3. Multi-Agent CV & Multimodal VLM Verification Protocol (`CV-VLM-GATE-v114`)

### 3.1 Post-Mortem: Why 48 `Nov 19` Stale Captures Survived v11.0
Inspecting `docs/src/assets/axis/hd/` (`ls -laT`) and `.github/workflows/docs-deploy.yml:119-137` revealed three broken links in the v11.0 pipeline:
1. **Partial manual capture write:** On `2026-12-08`, `gsd-*`, `harness-health-*`, and `cv-flywheel-{before,after}-*` were written directly to `docs/src/assets/axis/hd/`, while `frontpage-tour-capture.spec.ts` (which captures all 14 views in `OUT_DIR = test-results/tour-captures/*.png` and does **not** itself encode `1280w`/`2560w` `.webp` into `docs/src/assets/axis/hd/`!) was never run end-to-end through a Sharp/WebP downscaler for the other 12 views.
2. **Vacuous `fs.existsSync` CI check:** `docs-deploy.yml:127-134` only checked `fs.existsSync("docs/src/assets/axis/hd/${slug}-${theme}-${w}.webp")` and `m.gui_source_sha256` truthiness. It never verified that `gui_source_sha256` matched the actual BLAKE3/SHA-256 digest of `crates/vox-gui/**`, nor did it check per-file `blake3` hashes in `tour-manifest.v1.json`!
3. **Manifest ↔ Carousel Split-Brain:** `docs-astro/src/data/tour-manifest.v1.json:24-35` lists `tour_slides` in one order (`gsd` at #4, `theme` at #10), while `docs-astro/src/data/carousels.ts:26-197` hardcodes a *different* order (`harness` at #4, `gsd` at #10) and `VoxSubsystemsCarousel` (`carousels.ts:298,332`) references `vox-search` and `scientia`, which are **absent** from `tour-manifest.v1.json`'s `tour_slides` array altogether!

### 3.2 Fail-Closed Pipeline & 6 Hard Verification Gates

#### Gate 1 — Unified Capture + Sharp WebP Encoder + `tour-manifest.v2` (`BLAKE3` Provenance)
Build a single deterministic `.vox` / TypeScript capture-and-encode entrypoint (`crates/vox-gui/ui/scripts/sync-frontpage-autotour.ts` invoked by `vox run` / `pnpm --dir crates/vox-gui/ui tour:sync`) that:
1. Computes the canonical **BLAKE3 tree digest** (`gui_source_blake3`) over sorted file paths + contents of `crates/vox-gui/vox_src/**`, `crates/vox-gui/ui/src/**`, `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts`, and `contracts/gui/**`.
2. Runs Playwright Chromium `frontpage-tour-capture.spec.ts` at `1440×900` with `VOX_TOUR_DSF=2` (`2880×1800` physical pixels) across **every** slide base referenced by **both** `guiTour` and `subsystems` (`urbs-civilization`, `urbs-imperium-inspector`, `chat-multidock`, `harness`, `harness-health`, `research`, `memory`, `doc-reader`, `publications`, `theme`, `gsd`, `vox-search`, `scientia`, `discovery`, plus seeded Pass-1 `cv-flywheel-before` and Pass-2 `cv-flywheel-after`) in **both** Roman Light (`arcane` / Carrara) and Roman Dark (`void` / Slate) themes.
3. Downscales each `2880×1800` PNG via `sharp` (`docs-astro` already has `"sharp": "^0.35.4"` in `docs-astro/package.json:23`) to `1280×800` (`-1280.webp`, quality `82`, effort `6`) and `2560×1600` (`-2560.webp`, quality `80`, effort `6`), re-encodes `axis_hero_tour.webp` (`<= 420 KiB`, `6.5s–7.5s` per stop), and deletes or refreshes the 17 legacy un-suffixed `Nov 19` `.webp` files in `docs/src/assets/axis/`.
4. Writes `docs-astro/src/data/tour-manifest.v1.json` with **per-asset `blake3`, `bytes`, `width`, `height`, `captured_at` ISO-8601 timestamp, and per-slide CV metrics**.
5. **Fail-Closed Freshness Gate (in `docs-deploy.yml`, `docs-quality.yml`, and `frontpage-perf-and-cv-flywheel.spec.ts`):**
   - Recompute `gui_source_blake3` over `crates/vox-gui/{vox_src,ui/src}/**` + `contracts/gui/**` and assert exact equality with `tour-manifest.v1.json`.
   - Recompute the `BLAKE3` (or `SHA-256`) digest of **every** `.webp` file in `docs/src/assets/axis/hd/` and `docs-astro/dist/assets/axis/hd/`, asserting `100%` match against `tour-manifest.v1.json`, `captured_at >= "2026-12-09T00:00:00Z"`, and **zero** files in `docs/src/assets/axis/**` matching the 48 known `Nov 19` SHA-256/BLAKE3 hashes or `mtime < 2026-12-09` after regeneration.

#### Gate 2 — Stage-1 Headless DOM, Axe & RGBA Pixel Quality Gate (Both `vox-gui` Captures & `voxlang.org` Pages)
Every captured `vox-gui` frame (`frontpage-tour-capture.spec.ts:552-588,876-882`) AND every rendered `voxlang.org` route (`/`, `/tutorials/tut-getting-started/`, `/tutorials/tut-ui-integration/`, `/tutorials/tut-deep-research-and-scientia/`, `/tutorials/tut-knowledgebase-and-openwiki/`, `/how-to/how-to-axis-workbench/`) across `dark` and `light` at `1440×900`, `1280×800`, and `390×844` MUST fail closed on:
- `axeViolations === 0` (`@axe-core/playwright` — **all** `serious` and `critical` WCAG 2.1 AA rules, plus programmatic `>= 4.5:1` text and `>= 3.0:1` non-text stroke contrast).
- `outerOverflowPx === 0` (`document.documentElement.scrollWidth <= window.innerWidth`).
- `clippedInteractiveCount === 0` (`el.scrollWidth <= el.clientWidth + 2` across all visible buttons, tabs, pills, and CTAs).
- `overlappingControlPairs === 0` and sibling row alignment `topDelta <= 2px`, `heightDelta <= 2px`.
- `rawBacktickCount === 0` and `rawEmojiCount === 0` across all visible DOM text nodes (checked across **all** carousel slides!).
- `lightThemeContrastLeakCount === 0` and (once Roman-esque palette unification lands on `docs-astro`) `digitalColorLeakCount === 0` (zero `#22d3ee` / `#38bdf8` neon-cyan clashes against warm Carrara marble / brass tokens).
- `hoveringTextBoxCount === 0`, `skeletonCount === 0`, and `whitespaceWasteRatio <= 0.25` on all `vox-gui` tour captures, with `evaluateGuiSurfaceRubric` (`cvFlywheel.ts:301-433`) `overall >= 0.94`.

#### Gate 3 — `<VoxCvBeforeAfterLoupe />` Non-Squished `clip-path: inset(...)` Wipe Gate
In `docs-astro/tests/suite-portal-showcase.spec.ts` (extending lines 186–204), verify across **both** `dark` and `light` themes and across slider values `['0', '25', '52', '75', '100']`:
1. Both `[data-loupe-before]` and `[data-loupe-after]` remain `position: absolute; inset: 0` with **identical** `getBoundingClientRect().width` (`Math.abs(beforeRect.width - afterRect.width) <= 0.5`) and `getBoundingClientRect().height` (`Math.abs(beforeRect.height - afterRect.height) <= 0.5`) at **every** wipe percentage — proving the wipe never resizes or horizontally squishes the image box!
2. Computed `getComputedStyle(beforeImg).clipPath` resolves to `inset(0px <X>px 0px 0px)` or `inset(0% calc(100% - <pct>%) 0% 0%)` (never `none`), and `aspectDrift` (`|naturalWidth/naturalHeight - rect.width/rect.height|`) is **`<= 0.01`** at every slider stop.
3. Keyboard accessibility: Focusing `[data-loupe-slider]` and pressing `ArrowLeft` / `ArrowRight` updates `--wipe-pct` and `[data-loupe-divider]` `left` position monotonically.
4. `cvData.stage1_digest_tokens <= 250` and `cvData.after.score - cvData.before.score >= 0.10`.

#### Gate 4 — `10 Mbps` WAN Performance, `CLS === 0`, & `<= 120 KiB` Eager Image Payload Gate
Tighten `docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts:383-406` from v9.0's loose budgets (`eagerImageBytes < 200_000`, `clsAfterScroll <= 0.015`, no LCP assert!) to the **strict v11.4 fail-closed budgets** (measured over 3-run median under CDP `10 Mbps down / 5 Mbps up / 40 ms RTT / cacheDisabled: true` at `1440×900`):
- **`wanMedian.lcpMs <= 350`** (currently unasserted in `frontpage-perf-and-cv-flywheel.spec.ts`! Add `expect(summary.wanMedian.lcpMs).toBeLessThanOrEqual(350)`).
- **`wanMedian.clsScore === 0` AND `wanMedian.clsAfterScroll === 0`** (tightened from `0.015` to strict `0` by ensuring every `<img>`, `<vox-carousel>`, `<vox-cv-loupe>`, and `<vox-playground>` reserves its exact intrinsic aspect box before hydration/font load).
- **`wanMedian.eagerImageBytes <= 122_880` (`120 KiB`)**:
  - **Budget Math Pitfall:** Today on `docs/src/index.mdx`, `vox_hero_banner.webp` is `90,944 B` (`88.8 KiB`, eager `fetchpriority="high"`) AND `nathaniel_hawthorne_bust.webp` (`index.mdx:35`, `26,316 B` = `25.7 KiB`) sits **inside `.vox-home-hero` above the fold** (`rect.top < 900`)! Even with `loading="lazy"`, Chromium eagerly fetches any image whose layout box intersects the initial `900px` viewport (`88.8 KiB + 25.7 KiB = 114.5 KiB`, leaving only `5.5 KiB` headroom under `120 KiB`!).
  - **Prescription:** Re-encode `vox_hero_banner.webp` to **`<= 78 KiB`** (`1376×459` WebP `-q 78 -m 6`) and `nathaniel_hawthorne_bust.webp` (`66×96` rendered → `132×192` `@2x` WebP) from `26.3 KiB` down to **`<= 6 KiB`**, keeping total eager image wire transfer at **`~84 KiB` (`36 KiB` below the `120 KiB` ceiling)** and `LCP` well under `350 ms` on `10 Mbps` WAN!
- **`wanMedian.eagerTotalBytes <= 450_000`** (`439 KiB` total HTML + CSS + JS + Arimo/Cinzel font subsets + hero image).

#### Gate 5 — Independent Post-Authoring Multi-Agent Sign-Off (VLM Visual Critic + Adversarial Copy Critic)
Per shared engineering memory (`adversarial-review-finds-what-tests-miss.md`: *"a green suite is not evidence"*), the agent that authors CSS, `.mdx`, or tour captures **MUST NEVER self-certify visual quality or editorial honesty**. Enforce a mandatory two-critic post-build gate before marking any v11.4 phase verified:

1. **Independent Multimodal VLM Critic (`Visus` / Disjoint Subagent):**
   - Feed full-viewport PNG captures of:
     - `/` at `1440×900`, `1280×800`, and `390×844` in **both** Roman Light and Roman Dark (hero, `<VoxPlayground />`, `<VoxGuiTourCarousel />` slides 1/4/7/10, `<VoxCvBeforeAfterLoupe />` at `52%` split, `<VoxSubsystemsCarousel />`, footer tables), plus
     - All refreshed `docs/src/assets/axis/hd/*-{light,dark}-1280.webp` frames
   - Route through `vox_actor_runtime::llm` (`crates/vox-orchestrator-mcp/src/visus_review/` `DEFECT_RUBRIC` + `UX_CLARITY_RUBRIC`, or an independent disjoint subagent inspecting the saved PNG artifacts with `read_file`) with zero authoring-history context.
   - **Fail-closed exit criteria:** `0` `critical` or `major` defects across occlusion, clipping, raw backticks, contrast/legibility, squished aspect ratios, stale non-Roman theme clashes, or blank panels; `verdict === "pass"` and `score >= 92/100` on every reviewed frame.
2. **Independent Adversarial Copy & Honesty Critic (Disjoint Subagent):**
   - Inspect rendered `docs-astro/dist/index.html` text dump, `README.md`, `carousels.ts`, and `crates/vox-gui/README.md` against `COPY-GATE-v114` (§2.1–2.6) and live repository ground truth (`contracts/operations/catalog.v1.yaml`, `contracts/mens/spoke-scope-policy.v1.yaml`, `tour-manifest.v1.json`).
   - **Fail-closed exit criteria:** `0` banned promotional words, `0` raw backticks in any rendered state, `0` unverified numeric claims or count drift across the 3 READMEs and `index.mdx`, `0` status grades above `Working`, and `0` repeated thesis slogans.

---

## 4. Phase-Sequencing Checklist for the v11.4 Planner

To avoid cascading CI breakages during execution, sequence v11.4 tasks in this order:
1. **Unblock Baseline Drift First:** Restore `vox commands --recommended` in `README.md:328` (`## The CLI`), align `crates/vox-doc-pipeline/tests/docs_production_audit_e2e.rs:121-124` with `docs/src/index.mdx`, and retire `"why_vox"` from `SYNCED_BLOCKS` in `crates/vox-doc-pipeline/src/pipeline/lint.rs:556` (updating `frontpage-editorial-style-2026.md` and `docs-astro/README.md`).
2. **Fix the Raw-Backtick Renderer Before Editing Copy:** Add safe inline `<code>` rendering to `VoxCarousel.astro` and expand `v89-quality.spec.ts:103-128` to scan all visible text nodes on `/` and across all carousel slides.
3. **Land Deterministic Auto-Tour Capture + Sharp Encoder + `BLAKE3` Manifest Gate:** Regenerate all 16 slide/loupe bases (`64` HD `.webp` files + `axis_hero_tour.webp`), purge the `Nov 19` stale `.webp` artifacts, drive `carousels.ts` slide ordering from `tour-manifest.v1.json`, and wire the `BLAKE3` freshness verifier into `docs-deploy.yml` and `docs-quality.yml`.
4. **Apply Roman-Esque Visual Unification to `docs-astro`:** Migrate `reader-layout.css`, `VoxPlayground.astro`, `VoxCarousel.astro`, and `VoxCvBeforeAfterLoupe.astro` from obsidian/neon-cyan to Vox Axis's Carrara / Travertine / Slate semantic tokens while updating `suite-portal-showcase.spec.ts:238-248` root fallback RGBs and compressing `vox_hero_banner.webp` (`<= 78 KiB`) + `nathaniel_hawthorne_bust.webp` (`<= 6 KiB`).
5. **Run Full Local Gate Matrix + Independent VLM & Adversarial Copy Critics:**
   - `cargo run -p vox-doc-pipeline -- --lint-only`
   - `cargo nextest run -p vox-doc-pipeline`
   - `cargo run -p vox-cli -- ci readme-assets`
   - `cargo run -p vox-cli -- ci command-compliance`
   - `cargo run -p vox-cli -- ci docs-orphan-pages` (via `ssot-drift`)
   - `cargo run -p vox-cli -- audit docs --check-drift`
   - `pnpm --dir docs-astro build`
   - `pnpm --dir docs-astro exec playwright test tests/build-output/ tests/suite-portal-showcase.spec.ts tests/frontpage-perf-and-cv-flywheel.spec.ts tests/reader-layout.spec.ts tests/trust-signals.spec.ts`
   - Independent VLM visual review + independent adversarial copy/honesty review sign-off.
