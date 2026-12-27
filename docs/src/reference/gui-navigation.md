---
title: "GUI navigation"
description: "Vox Axis workbench surfaces, non-modal multi-format Doc Dock, Multi-Repo Switcher, shell chrome, OmniSearch entry points, chat layout, and keybinds."
category: "Language Reference"
status: "current"
topic: "desktop-app"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
code_anchors:
  - "contracts/gui/dashboard-layout.v1.yaml"
  - "contracts/capabilities/side-effect-ratchet.v1.json"
  - "contracts/capabilities/capability-index.v1.json"
  - "contracts/gui/omnisearch-index.v1.yaml"
  - "crates/vox-gui/ui/src/config/generatedSettingsIndex.ts"
---

# GUI navigation

<!-- kb:summary -->
Reference map of the Vox Axis (`vox-gui`) desktop operator console covering top-level navigation, persisted workbench tabs, the TopHud and StatusBar multi-repo switcher, federated OmniSearch (`Cmd/Ctrl+K`), chat layout, the `5 -> 2` Vox Concilium and Populi swarm/mesh observatory, and the non-modal multi-format Doc Dock (`Read | Split | Edit`).
<!-- /kb:summary -->

The operator console organizes all **32 `SURFACE_REGISTRY` views** cleanly across primary navigation domains plus a **Settings** system row, combining a configurable dashboard, persistent `StatusBar` + Multi-Repo Switcher, federated OmniSearch, and Chat-first composer placement (see [Vox Axis Workbench Guide](../how-to/how-to-axis-workbench.md) and [Click-Tax & Research Control SSOT](../architecture/research-click-tax-observability-and-control-ssot-2026.md)).

## Top-level surfaces

| Surface | Inner tabs (default first) |
|---------|---------------------------|
| Chat | Full-page sessions + **embedded composer** (no global dock) |
| Agents | Dashboard · Agents (flow) · Routing (matrix) · Tasks |
| Runs & Approvals | Runs · Approvals · Policies |
| Workspace | Repository · Browser · Console · Quick Harness (composer redirect) |
| Commands | Browse & Run · MCP Skills & Plugins |
| Search | Unified search (Memory as a scope chip) |
| Knowledge | Research · Scientia · Review · Claims · Publications |
| Compute | Models · Mens · Populi · Oratio · Mesh |
| Settings | Orchestrator · Model routing · Mesh & peers · Signing · Secrets · Telemetry · Keybinds · Theme · Gamification (prefs) |
| Explorer (System) | Domain rail · Four representation badges (`Dedicated surface`, `Generic form`, `CLI-only`, `MCP-only / orphan`) · Status chips · Search · Show exempt groups · Row actions (`Open surface`, `Open form`, `Explain capability`, `Open docs`, `{crate} · L{n}`) |

**Gamification:** no longer an Agents inner tab. When gamification is enabled, open **Achievements** from the trophy control on the StatusBar (`AchievementsDrawer`). Preferences remain under Settings › Gamification. Legacy `gamify` view keys still deep-link for compatibility.

**Capability Explorer:** pinned in the sidebar **System** block (`Explorer`), replacing the retired Coverage tab (`#view=coverage` resolves to the Explorer as a compatibility alias). It presents every indexed capability by domain in a virtualized WAI-ARIA `treegrid` with four representation badges (`Dedicated surface`, `Generic form`, `CLI-only`, `MCP-only / orphan`), multi-select status filter chips, substring search, a `Show exempt groups` toggle (expanding an exempt group shows its `Owner`, `Reason`, `Review by` date, and `Review overdue` tag when past due), and row actions (`Open surface`, `Open form`, `Explain capability`, `Open docs`, and `{crate} · L{n}` crate explain links). The Explorer is strictly read-only and never executes a CLI verb or MCP tool.

Legacy view keys (`approvals`, `flow`, `catalog`, `coverage`, …) still deep-link: they open the correct parent and inner tab.

## Workbench tabs (Axis, July 2026)

Each **leaf surface** opens as its own workbench tab in the header stack. The sidebar opens the **default child** for a parent (for example Workspace → Console). Open tabs persist under `vox_workbench_tabs.v1`; the location hash `#view=<key>` stays in sync with the active tab.

```text
┌ Sidebar ─┬─ TopHud ────────────────────────────────────────────────┐
│          ├─ WorkbenchTabBar (open leaf tabs; close non-pinned)       │
│          ├─ StatusBar                                                │
│          ├─ Active surface (`SurfaceScrollHost` — single scrollport)   │
└──────────┴──────────────────────────────────────────────────────────┘
```

- **Pinned by default:** Chat. Dashboard is opened on first run when no saved state exists.
- **Non-Modal Multi-Format Doc Dock (`DocViewerDrawer` + `DocReader`):** Opens via `Cmd/Ctrl+K` (`/help …`), **`Open`** on any `Memory` citation card, **`Edit in Doc Dock`** in `Research`, or the `vox://open-doc` event bus while leaving the underlying workspace live (`aria-modal="false"`). Toggle **`Split | Wide | Full | Minimize`** and switch **`Read | Split | Edit`** across Markdown/GFM, MDX, AsciiDoc, YAML/TOML, JSON/JSONL, CSV/TSV, and `.vox`/`.rs`/`.ts`/`.sql` source files (`write_doc_markdown`).
- **Attention budget:** shown only on the Chat tab (composer meter), not as a global strip.
- **Legacy inner tabs (`ParentSurface` / `SubTabs`)** are retired for primary navigation — use workbench tabs and sidebar parents instead.

## Non-Modal Multi-Format Doc Dock & Multi-Repo Switcher

<div class="vox-media-frame">
  <img src="/assets/axis/hd/doc-reader-light-2560.webp" alt="Vox Axis in the light theme with the Doc Studio drawer docked on the right in Read mode: Library and Reader, Findings Inbox, OpenWiki Self-Heal and KB Health tabs, the Read / Split / Edit toggle, the width control set to Split, frontmatter facets, a knowledge base summary and a NOTE callout, while the Memory view with its corpora and Top-K controls stays live on the left" width="1280" height="800" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
    <strong>Non-Modal Doc Studio (<code>aria-modal="false"</code>)</strong> — <em>Inspect citations, edit OpenWiki layers, or draft Scientia manuscripts via <code>+ New Doc</code> without blocking terminal or search panels.</em>
  </div>
</div>

- **Multi-Repo Switcher:** Accessible from `StatusBar` and the **Repository** surface to switch `active_repository_id` live inside `vox-orchestrator-d` across Hybrid (`docs/wiki/`) and `--read-only` (`~/.vox/repos/<id>/`) catalog entries.
- **Vox Concilium & Populi Observatory (`5 -> 2`):** Consolidates agent trajectory traces (`traceparent`), `#seq` coordination boards, and `FileAffinityMap` lock matrices.
- **Guides:** [Tutorial: Managing Knowledgebases, Self-Healing OpenWiki & the Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx) · [Tutorial: Deep Research, Knowledge Preflight & Scientia Publication](../tutorials/tut-deep-research-and-scientia.mdx)

E2E visual audit: `pnpm exec playwright test e2e/workbench-tabs.spec.ts e2e/screenshots.spec.ts --project=chromium`.

## Shell chrome

Operator surfaces share a fixed header stack inside `AppShell` (sidebar left, chrome + surface right):

```text
┌ Sidebar ─┬─ TopHud (KPI tiles, OpenRouter spend, ⌘K trigger) ─────────┐
│          ├─ WorkbenchTabBar (open surfaces)                            │
│          ├─ StatusBar (agents · queue · budget · mesh · model · live)  │
│          ├─ Active surface (`SurfaceScrollHost`)                       │
└──────────┴────────────────────────────────────────────────────────────┘
```

See [Vox Axis Workbench Guide](../how-to/how-to-axis-workbench.md) for the Chat-first composer and dock controls. Shipped v2 has **no global Loquela dock** — the composer lives only on the Chat surface; Dashboard exposes an **Open Chat** CTA (`data-testid="open-chat-cta"`).

## Composer placement (Chat vs global dock)

| Surface | Composer | Execution rail |
|---------|----------|----------------|
| Chat | Yes — Loquela embedded in `ChatSurface` | Yes — collapsible right rail |
| Dashboard (Agents › Dashboard) | No — **Open Chat** CTA navigates to Chat | No |
| Console | No — terminal is primary | Optional task strip only |
| Other surfaces | No | No |

`App.tsx` keeps `chatDocked = false` always. Chat hosts the sole shell composer; Console and other surfaces do not show Loquela at the shell level.

## Chat layout

Three columns on the Chat surface (each side rail is collapsible):

```text
┌──────────┬─────────────────────────────┬─────────────────┐
│ Sessions │ Transcript + embedded       │ Execution rail  │
│ rail     │ Loquela composer            │ (tasks, KPIs)   │
└──────────┴─────────────────────────────┴─────────────────┘
```

- **Sessions rail** (`ChatSessionRail`) — session list and create; collapse persisted under `gui.chat.sessions_collapsed.v1`.
- **Center** — transcript plus inline composer (not the global shell dock).
- **Execution rail** (`ChatExecutionRail`) — live tasks, queue/agents/mesh KPIs, active model, OpenRouter spend; collapse persisted per session UI state.

## Configurable dashboard

Agents › **Dashboard** uses `DashboardGrid` with drag-and-drop reorder (`@dnd-kit`) and a **Customize dashboard** mode that opens the widget picker drawer. Layout is validated against `contracts/gui/dashboard-layout.v1.yaml` and persisted as `gui.dashboard.layout.v1`. Widget kinds include stream, agents, alerts, KPI sparklines, charts, queue depth, budget burn, mesh peers, model active, OpenRouter spend, and task summary.

## StatusBar

A slim **StatusBar** sits below the breadcrumb in the header stack (always visible on operator surfaces; not hidden in production HUD modes). Clickable segments navigate to the related surface. **OpenRouter spend** and richer KPI sparklines live in **TopHud** tiles and the Chat **execution rail**, not in StatusBar segments.

| Segment | Navigates to | Data |
|---------|--------------|------|
| Agents | Agents | Active agent count |
| Queue | Runs & Approvals | Queue depth |
| Budget | Settings | Spend vs cap |
| Mesh | Compute | Peer count |
| Model | Compute › Models | Active routing label |
| Freshness (right) | — | Live / Poll / Offline from orchestrator events |
| Trophy (when gamify on) | Achievements drawer | XP / badges |

Full HUD mode (`TopHud`) adds configurable KPI tiles (including OpenRouter spend) above the StatusBar; cycle with ⌘/Ctrl+Shift+H.

## OmniSearch

Three entry points share one federated index (`useFederatedSearchIndex` + backend `vox_search_query`):

| Entry | Location | Behavior |
|-------|----------|----------|
| ⌘/Ctrl+K | `Omnibar` | Primary omni palette, fed by the capability index. Prefix modes: `>` commands, `@` agents, `/` docs and skills, `#` crates (`#L3` lists the layer-3 crates). The top row is the **Best match**. MCP tools and crates appear under **Tools & crates**. |
| TopHud trigger | “Search or jump…” chip | Opens the same palette (slim and full HUD modes) |
| Sidebar filter | Collapsible filter field | Narrows top-level nav and matching child tabs client-side |

Palette sections rank surfaces, settings, docs, policies, commands, actions, skills, and backend corpora. Each section shows a few rows with an "N of M" count when more match; keep typing, or use `>` (commands) or `#` (crates), to narrow. Under a capped **Commands** or **Tools & crates** facet, the narrowing hint includes a **Browse all N in the Explorer** link that closes the palette, opens the Capability Explorer, and seeds its search input with your query (with any leading `>` or `#` prefix stripped). Each row carries a kind icon and chips for the interfaces it is reachable through (CLI, GUI, MCP), its domain, and its keybind chord when it has one.

### Selecting a result

- Surfaces navigate to the surface.
- A CLI verb runs directly only when it is classified read-only and needs no arguments. A toast shows the exit status, and **View full output** opens the complete stdout and stderr. Every other verb opens its Catalog form prefilled, with an explicit **Run** button.
- Commands the capability index classifies as `destructive` ask for confirmation, and the backend refuses to run them without it, including under their clap aliases (for example `vox models preferences reset`). This covers only CLI rows classified `destructive`: a command with no `side_effect_class` is not gated by the backend, and from the palette it opens its form instead of running directly. The still-unclassified commands are listed in `contracts/capabilities/side-effect-ratchet.v1.json`, which can only shrink. MCP tools are not covered by this gate.
- MCP tools, crates, and skills that are not installed open an explain card with the same groups as `vox explain`.
- Each CLI row shows what Enter will do (runs, or opens the form).

### Search scopes (OmniSearch vs Search surface)

The **⌘/Ctrl+K palette** and the **Search** surface share `searchController.ts` scope chips, but not every chip maps to a `vox-search` backend corpus. Surface and command rows come from `contracts/capabilities/capability-index.v1.json` through the generated `capabilityIndex.generated.ts` module, which the palette loads on first open. SSOT for index kinds and the source of each kind: `contracts/gui/omnisearch-index.v1.yaml`.

| User scope | Where results come from (v1) | Backend (`vox_search_query` / `search.rs`) |
|------------|------------------------------|---------------------------------------------|
| Code | `repo`, `symbol` corpora | Yes |
| Docs | `chunk`, `knowledge` corpora | Yes |
| Chats | GUI message LIKE search | Yes (special-case in `search.rs`) |
| Memory | `memory` corpus | Yes |
| Web | `web` corpus | Yes |
| Commands | CLI catalog (`get_command_catalog`) | Client merge in Search surface; no `SearchCorpus` variant |
| Settings | `SETTINGS_INDEX` (`settingsIndex.ts` + `config-gui-codegen`) | **No — client-merged in Search surface** (same pattern as Commands) |

**Settings search is client-federated only in v1.** Rows are built at compile time from `settingsIndex.ts` and `crates/vox-gui/ui/src/config/generatedSettingsIndex.ts` (via `vox ci config-gui-codegen`). `useFederatedSearchIndex` and `federatedSearchIndex.ts` index them for the palette and sidebar filter. There is no `settings` scope in `search.rs` `scope_to_corpus` and no `SearchCorpus::Settings` variant — a backend settings corpus is explicitly out of scope for v1 (see plan task 3.4).

The Search surface **Settings** chip merges `SETTINGS_INDEX` client-side via `filterSettingsIndexHits` (mirroring **Commands** + `get_command_catalog`). Selecting a hit seeds `vox_settings_seed` for the Settings surface. **⌘/Ctrl+K** also indexes settings via the federated palette.

## Keybinds

| Key | Action |
|-----|--------|
| ⌘/Ctrl+K | Quick search palette (OmniSearch) |
| `?` (outside text fields) or ⌘/Ctrl+/ (`Mod+/`) | Keyboard shortcut sheet, generated from the keybind registry with your current rebinds |
| ⌘/Ctrl+B | Cycle sidebar width (rail → default → wide) |
| ⌘/Ctrl+Shift+H | Cycle HUD (full → slim → hidden) |
| ⌘/Ctrl+\\ | Split panel horizontally (dockview; focus must be in `DockShell`) |
| ⌘/Ctrl+W | Close focused dockview panel (when more than one panel exists) |

Every keybind is also a ⌘K action, labelled with its current chord; selecting it runs the action.

Dockview split/close is implemented in `DockShell` (`dockShellKeybindingForEvent`).

## SSOT

Surface hierarchy is defined in `contracts/gui/surface-registry.v1.yaml` and regenerated with `vox ci gui-surface-registry --write`. Shell persistence keys live in `contracts/gui/shell-persistence.v1.yaml`; dashboard widgets in `contracts/gui/dashboard-layout.v1.yaml`; federated OmniSearch kinds in `contracts/gui/omnisearch-index.v1.yaml`. See also [Search & Hybrid Retrieval Reference](ref-search.md).

## Developer bootstrap

```bash
vox ci gui-surface-registry --write
vox ci config-gui-codegen --fields --kb-facets
cd crates/vox-gui/ui && pnpm install && pnpm build
cargo run -p vox-gui
vox ci gui-smoke
```

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-gui" -->
- **Crate:** `vox-gui` · **Layer:** `L5` · **Kind:** `binary` · **Manifest:** [`crates/vox-gui/Cargo.toml`](../../../crates/vox-gui/Cargo.toml) · **API:** [`vox-gui`](../api/vox-gui.generated.md)
- **Description:** Native Tauri GUI for Vox
<!-- openwiki:auto:end -->
