# Anthropic Claude Projects & Claude Code Multi-Repo Harness UX Brief

**Milestone:** `v12.4` (`project-tabs-jj-pity-mesh-v124`)  
**Phase:** `701` (Phase 1 — Live Web Research & Architecture Spec)  
**Date:** `2026-12-24`  
**Status:** Verified Synthesis (Live 2025–2026 Web Research)

---

## Executive Summary

Anthropic's evolution from single-thread chats to **Claude Projects** (persistent scoped workspaces) and **Claude Code** (`/add-dir`, `.claude/agents/`, permission rules, checkpoints, `claude agents` view) validated that developers strongly prefer **project-scoped context containers** over repetitive prompt setup ("Prompt Groundhog Day"). However, real-world developer feedback exposes three structural gaps that traditional IDE/agent harnesses fail to solve:

1. **Cross-Thread Memory Isolation:** Threads inside a Claude Project share static root instructions and uploaded files, not live discoveries or edits happening in sibling threads.
2. **Static Knowledge Drift:** Manually uploaded reference documents silently go stale against moving codebases and multi-repo API changes.
3. **Git Worktree & Terminal Sprawl:** Combining `/add-dir` with `git worktree` still hits "branch already checked out" deadlocks, shared `.git/index` or `git stash` leakage, and sprawling file/terminal tab trees.

Vox's **One-Tab-Per-Project Multi-Repo Capsule** adopts the highest-signal UX ideas from Anthropic while replacing static uploads, isolated chats, and Git worktrees with live `jj-lib 0.48` anonymous workspaces, a Cross-Tab Intent/Dedup Bus, and a calm 4-zone Command Center.

---

## 1. High-Signal Features to Adopt

| Pattern (Anthropic Origin) | Developer Reception | Vox Project-Tab Adoption |
|---|---|---|
| **Project as Context Container** (Claude Projects) | Universally praised for ending "Prompt Groundhog Day" by scoping system rules, tech stack, and style guides to a logical project. | `ProjectCapsuleV1`: **`1 Tab = 1 Logical Project = 1..N Repos`** carrying persistent scoped instructions, `WorkspaceTargetProfile`, and auto-synced KB shard bindings (`(project_id, repository_id, corpus_tier)`). |
| **Dynamic Multi-Repo Mounting** (`/add-dir`, `--add-dir` in Claude Code) | Essential for cross-repo features (shared schema crate + backend + frontend) without forcing monorepo migrations; automatically loads `.claude/agents/` and (with env flag) `CLAUDE.md`. | `repo_bindings: Vec<ProjectRepoBinding>` attaches any mix of local repos, monorepo packages, and shared libs; automatically resolves each repo's `AGENTS.md`, `.vox/skills/`, and `WorkspaceFingerprint`. |
| **Side-by-Side Artifacts & Live Previews** (Claude Artifacts) | Drastically speeds up review, architecture iteration, and prototype inspection versus trapping code/docs inline inside chat scrollback. | Non-modal docked surfaces (`DocReader`, live `VUV v2` previews, Change-ID diff & DAG inspector) scoped directly to the active Project Tab. |
| **Sub-Agent Task Visibility & Bounded Autonomy** (`Explore` / `Plan` / custom `.claude/agents/`, `claude agents`, `.claude/settings.json` deny lists, checkpoints) | High trust gain when users can distinguish read-only explorers from writers, monitor background sessions asynchronously, and roll back cleanly via checkpoints. | Unified Orchestrator observability across `Carbon` planners + `Neon`/`Helium` workspace writers, explicit read-only vs. write lease badges, `BookmarkFirewall` promotion gates, and one-click `jj op restore` undo checkpoints. |

---

## 2. Documented Friction Points to Avoid (Vox Competitive Edge)

| Friction Point in Claude Projects / Claude Code | Root Cause | Vox Architectural Countermeasure |
|---|---|---|
| **Cross-chat / cross-session blindness** | Chats inside a Project do not share conversational memory or in-flight work awareness; discoveries in Chat A never reach Chat B unless manually exported to project files. | Shared `ProjectMemory` (`kb_findings` + promoted `SessionWorkingMemory`) AND global `CrossTabIntentRegistry` + `SingleFlightDedupBus` spanning every Project Tab, CLI, MCP, and cron agent. |
| **Stale uploaded reference files** | Static file uploads drift out of sync with HEAD, causing mixed-version API hallucinations until users prune them manually. | AST-anchored self-healing OpenWiki + read-only `jj` snapshot indexing (`RepoLoader::load_at_head`, equivalent to `--ignore-working-copy`) bound to live revision IDs. |
| **Ambiguous write boundaries in multi-repo sessions** | Mounting sibling repos via `/add-dir` expands context cleanly, but agents can still confuse target repos or edit generated artifacts without hard repo-scoped gates. | Explicit per-repo `ProjectRepoBinding` (`read_only` vs. `workspace_isolated`), repo-scoped path assertions, and deny rules protecting generated files and named Git bookmarks (`BookmarkFirewall`). |
| **Git worktree & terminal-tab sprawl** | Each parallel task spawns a separate branch/worktree/terminal window; Git rejects checking out the same branch twice, and `git stash` / global config leaks across worktrees. | Anonymous branchless `jj-lib 0.48` working-copy commits tracked by stable Change IDs (`ws-<project>-<repo>-<slot>`), rendered inside **one calm top-level Project Tab** per project. |
| **Team/permission opacity on shared artifacts** | Unclear edit vs. view boundaries when multiple people or autonomous agents touch shared resources. | Explicit `IntentLease` ownership + `fencing_epoch` tokens + `BookmarkFirewall` gating promotion to `main` / `proj/<slug>/integration`. |

---

## 3. Anti-Slop GUI Laws for the Project Command Center

Informed by developer fatigue with terminal/tab sprawl and Vox's existing `v7.4`/`v11.0` `VUV v2` design system:

1. **Zero Nested File-Tab Sprawl:** Top-level navigation holds **one Tab per Project** (`ProjectTabsBar`). Switching projects switches scoped instructions, pinned KB shards, multi-repo `jj` workspaces, active task DAG, and preview port bindings atomically.
2. **Bounded 4-Zone Bento Command Center:**
   - **Zone 1 — Scoped Project Knowledge & Pinned Instructions:** Active `AGENTS.md`/instructions, pinned KB shards, attached repos (`read-only` / `isolated` pills).
   - **Zone 2 — Unified Cross-Repo Task DAG & Live Change-ID Graph:** Per-repo `jj` revision DAGs, stable Change IDs, bookmark firewall markers, and first-class conflict badges.
   - **Zone 3 — Managed Per-Repo `jj` Workspace Matrix:** Slot IDs, clean/stale/conflict status, ephemeral port & preview URL bindings, and one-click `op restore` undo checkpoint button.
   - **Zone 4 — Live Mesh/Cloud Resource, Pity-Timer & Wait-Time Telemetry:** Queue depth, aging/pity accrual bar, hard-ceiling countdown, model affinity badge, and dispatch target (`Local GPU`, `LAN Mesh Peer`, `Cloud Burst`).
3. **Zero Emoji / Zero Button-Cloud Discipline:** 100% vector `<VoxIcon strokeWidth={1.5} />` semiotics (`rawEmojiCount === 0`), no spillover horizontal button rows, and no stranded mid-page dropdown menus.
4. **Progressive-Disclosure *What & Why* Tooltips:** Every VCS primitive (`Change ID`, `Bookmark Firewall`, `update-stale`, `op restore`, `absorb`), lease status, dedup hit indicator, and pity-timer metric exposes an accessible **What & Why** explanation tooltip so non-`jj` developers immediately understand the safety guarantee.

---

## Sources (2025–2026 Web Research)

- Anthropic Claude Code docs — `/add-dir`, `.claude/agents/`, `claude agents` view, checkpoints, and `.claude/settings.json` permission rules (https://claude.com / https://anthropic.com)
- Multi-repo Claude Code workflows combining `/add-dir` with isolated worktrees (https://agentkit.best, https://lendl.dev, https://elvex.ai)
- Claude Projects developer reception — persistent instructions, RAG knowledge scaling, Artifacts UX, and cross-chat isolation / stale-upload friction analyses (https://davidmbitton.com, https://aicodingpatterns.com, https://memorybase.app, https://contextbolt.com)
