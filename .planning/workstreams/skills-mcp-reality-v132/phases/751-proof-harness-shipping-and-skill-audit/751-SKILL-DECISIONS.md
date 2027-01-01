# Which skills stay in Vox

A skill is a text file that Vox offers to the model as instructions for a kind of task. This table lists all 54:
45 bundled ones in `assets/skills` and 9 that come with a plugin. Each has a proposal. **You decide**, in the last
column. An empty cell means that you have not decided; no agent fills it in.

| Proposal | Meaning | Bundled | Plugin | Total |
|---|---|---|---|---|
| keep | Leave as it is | 4 | 3 | 7 |
| fixed | Repaired in plan 751-03; keep it | 4 | 0 | 4 |
| fix | Worth having, but the text is wrong somewhere; the reason says what to change | 8 | 4 | 12 |
| drop | Delete it; git keeps the history | 29 | 2 | 31 |

Dropping all 31 removes 6,799,019 bytes (6.8 MB). `canvas-design` is 5.6 MB of that and `claude-api` 0.9 MB.

**What was read.** Every skill file, at `d7486fb93` on branch `v132/751-03-skill-check`. That branch holds the repairs
of plan 751-03. Its pull request is not merged, so this is not yet `origin/main`. Paths and line numbers below refer to
that commit. Nothing was run: the statements about what a tool does come from reading its code.

**How to read the rows.**

- Size is the whole directory in bytes. For a plugin it is the whole plugin.
- Apache-2.0 "Anthropic" means github.com/anthropics/skills, MIT "Superpowers" means github.com/obra/superpowers, and
  MIT "GSD" means github.com/open-gsd/gsd-core. All three are in `SOURCES.toml` and `NOTICE`, and each directory has its
  licence file. The licence allows redistribution in every row unless the reason says otherwise.
- GSD is the planning method behind `vox gsd`. It keeps a project's plan in a `.planning` folder, split into milestones
  and phases.
- All 30 GSD skills end with a check that names internal Rust code (`vox_orchestrator::planning::gsd`), which a user
  cannot carry out. Remove that line from each GSD skill that stays. It is not repeated in the rows.

## The table

| Skill | Size | Licence and source | What it does | Proposal | Reason | user decision |
|---|---|---|---|---|---|---|
| `algorithmic-art` | 59784 | Apache-2.0, Anthropic | Generative art in the browser with p5.js | drop | It orders the model to keep Anthropic's branding, fonts and page layout in every artwork, and is written for claude.ai. Three desktop test files use its name as sample data and need another one. | drop, 2026-12-30 |
| `brainstorming` | 51440 | MIT, Superpowers | Agree on a design before writing code | fixed | The path of its visual guide was wrong. The optional visual part needs Node, which Vox does not ship. It hands over to `gsd-spec-phase`; if you drop that, point it only to `gsd-plan-phase`. A test requires this skill, so dropping it also means changing `vendor_skills_fixture_test.rs`. | keep, 2026-12-30 |
| `brand-guidelines` | 13580 | Apache-2.0, Anthropic | Applies Anthropic's brand colours and fonts | drop | It is another company's house style. Its description also claims any request about "brand colors" or "company design standards", so a user asking about their own brand would get Anthropic's. | drop, 2026-12-30 |
| `browser-research` | 1142 | Apache-2.0 in the catalog, Vox's own | Read, summarise and cite a page in Vox's browser | fixed | It named a tool that does not exist. The browser tools it uses exist and no other skill covers them. They need the separate `browser` plugin, marked alpha and part of only the `vox-dev` plugin bundle. | keep, 2026-12-30 |
| `canvas-design` | 5554003 | Apache-2.0, Anthropic; fonts under OFL | Posters and visual art as PNG or PDF | drop | 5.6 MB, nearly all fonts, for posters. It gives no tool or library for drawing the picture. The Instrument Serif font has no licence text of its own in the folder. | drop, 2026-12-30 |
| `claude-api` | 865778 | Apache-2.0, Anthropic | Reference for programming against Anthropic's Claude service | drop | It asks to be read for almost any language-model task and then insists on one Anthropic model, while Vox is meant to work with any vendor. Its prices are a copy from June 2026, and it has no Rust or Vox guide. See question 2. | drop, 2026-12-30 |
| `frontend-design` | 18434 | Apache-2.0, Anthropic | Guidance for distinctive user interface design | keep | Plain advice on colour, type, layout and wording. It needs no tool or extra software and suits any Vox app with a screen. | keep, 2026-12-30 |
| `gsd-add-tests` | 2202 | MIT, GSD | Add tests to a finished phase | drop | The tool it names only records a pass or fail and creates no tests. What remains is three sentences of general advice. | drop, 2026-12-30 |
| `gsd-audit-fix` | 2220 | MIT, GSD | Find failures, repair them, test again | drop | It starts from `vox audit code` and `vox audit arch`, checks for Vox's own source rules, and speaks of "affected crates". That is work on Vox itself. | drop, 2026-12-30 |
| `gsd-audit-milestone` | 2234 | MIT, GSD | Check requirements before closing a milestone | drop | `gsd-complete-milestone` already starts by confirming all phases and requirements. The tool it names only shows progress. | drop, 2026-12-30 |
| `gsd-audit-uat` | 2156 | MIT, GSD | List acceptance checks still open in all phases | drop | Its one extra step over `gsd-verify-work` is listing the verification files. It then sends the user to `gsd-audit-fix`, also proposed for dropping. | drop, 2026-12-30 |
| `gsd-autonomous` | 2339 | MIT, GSD | Run all remaining phases without stopping | drop | It promises a self-running pipeline, but its tool only returns the task list of one phase. The rest is the order of steps that `gsd-progress` already points out. | drop, 2026-12-30 |
| `gsd-capture` | 2178 | MIT, GSD | Save an idea or follow-up in `.planning` | drop | It saves to `.planning/seeds/`, and no other skill that stays reads that folder. The model can already save such a note with the document tool. | drop, 2026-12-30 |
| `gsd-code-review` | 2200 | MIT, GSD | Review the code changed in a phase | drop | It reviews against `layers.toml` and Vox's own rules on file length and secrets, which a user's project does not have. No other bundled skill covers review. A built-in prompt names it (`prompts.rs:56`) and would need an edit. | drop, 2026-12-30 |
| `gsd-complete-milestone` | 2313 | MIT, GSD | Close and archive a finished milestone | fix | Right tool, but the text says too much. The tool writes a file with only a date, does not check that phases passed and does not touch `PROJECT.md`. Its "completed" mark is lost at the next status call while `STATE.md` still names the milestone. Tell the model to do those steps. | fix, 2026-12-30 |
| `gsd-debug` | 2226 | MIT, GSD | Find the root cause of a failure | fix | The steps are sound: reproduce, one hypothesis at a time, regression test first. No other bundled skill covers debugging. Vox recommends it by name for a blocked phase (`ops_gsd.rs:452`). Remove `vox gsd health`, which has nothing to do with debugging, and let it work without a phase. | fix, 2026-12-30 |
| `gsd-discuss-phase` | 2311 | MIT, GSD | Record decisions before planning a phase | fixed | It named a search tool that does not exist. One fault is left: its last step replaces the `CONTEXT.md` just written with only the text passed to the tool. Add one line telling the model to pass the full text. | keep, 2026-12-30 |
| `gsd-execute-phase` | 2368 | MIT, GSD | Carry out the planned tasks of a phase | fix | It calls its tool last, to report progress. But that tool hands out the tasks and marks the phase as started, so it must come first. | fix, 2026-12-30 |
| `gsd-explore` | 2175 | MIT, GSD | Compare design options before committing | drop | Its first step is to use `brainstorming`, which does the same in more detail. The second is about Vox's own crate layers. | drop, 2026-12-30 |
| `gsd-extract-learnings` | 2257 | MIT, GSD | Turn finished phases into lessons | drop | It writes to Vox's own architecture documents and feeds the training data of Vox's own model. Neither belongs in a user's project. | drop, 2026-12-30 |
| `gsd-fast` | 2099 | MIT, GSD | Make a trivial edit and check it | drop | It tells the model to edit a small thing and check it, which it does without a skill. The tool it names only shows status. | drop, 2026-12-30 |
| `gsd-health` | 2210 | MIT, GSD | Diagnose a damaged `.planning` folder | fix | It promises checks of format, links between phases and stored hashes. The command only looks whether four files exist (`lifecycle.rs:56`). Say that, and what to do when one is missing. | fix, 2026-12-30 |
| `gsd-map-codebase` | 2205 | MIT, GSD | Describe a codebase in `.planning/codebase` | drop | It begins with `where-things-live.md` and `layers.toml`, files of the Vox repository. No skill that stays reads the maps it writes. | drop, 2026-12-30 |
| `gsd-mvp-phase` | 2191 | MIT, GSD | Plan a phase as one small slice | drop | This is `gsd-plan-phase` with the option `--mvp`. One line there covers it. | drop, 2026-12-30 |
| `gsd-new-milestone` | 2655 | MIT, GSD | Start a milestone and its planning files | fix | **It can destroy a plan.** It lets the model write the plan and then call a tool that replaces `ROADMAP.md`, `REQUIREMENTS.md` and `STATE.md` with placeholders (`lifecycle.rs:234`). Call the tool first, only when those files do not exist, then fill them in. A test requires this skill, so it stays unless you also accept changing `vendor_skills_fixture_test.rs`. | fix, 2026-12-30 |
| `gsd-new-project` | 2634 | MIT, GSD | Set up planning for a new project | drop | It uses the same tool and writes the same five files as `gsd-new-milestone`. Move its one extra, writing down the vision and non-goals, there. | drop, 2026-12-30 |
| `gsd-next` | 2215 | MIT, GSD | Choose and start the next step | drop | `gsd-progress` also recommends the exact next command, and its tool returns it. `gsd-progress` ends by pointing here; that line would go. | drop, 2026-12-30 |
| `gsd-pause-work` | 2187 | MIT, GSD | Write a handover note when stopping | drop | It says to save a snapshot but names a tool that only reads. What is left is "write down where you stopped". | drop, 2026-12-30 |
| `gsd-phase` | 2124 | MIT, GSD | Add, insert or reorder phases | drop | Vox has no tool to edit phases. It names the status tool, so the model edits `ROADMAP.md` by hand, as it would without the skill. | drop, 2026-12-30 |
| `gsd-plan-phase` | 2347 | MIT, GSD | Write a phase plan in ordered waves | fix | Following it can lose the plan. It names `phases/<phase>/`, but the tool reads three digits, such as `phases/005/005-01-PLAN.md`. If that file is missing, the tool writes a stub with `cargo check` and uses it. State the exact path and the task line format that the tool can read. | fix, 2026-12-30 |
| `gsd-progress` | 2209 | MIT, GSD | Show progress and the next step | keep | The text matches its tool, which returns phases, requirements and the next step. Only its last line, a pointer to `gsd-next`, changes if you drop that one. | keep, 2026-12-30 |
| `gsd-quick` | 2180 | MIT, GSD | Do one small task with a note | drop | Nearly the same as `gsd-fast`, plus a line in `STATE.md`. It names `.planning/quick/` but no step writes there. | drop, 2026-12-30 |
| `gsd-resume-work` | 2187 | MIT, GSD | Continue from the saved planning state | drop | It says to read the planning files and go on. `gsd-progress` gives the same view and the next step. | drop, 2026-12-30 |
| `gsd-ship` | 2215 | MIT, GSD | Prepare a branch for merging | drop | It is about preparing a merge, but its tool closes the milestone, which is wrong for a single phase. Its command also lacks the required version. | drop, 2026-12-30 |
| `gsd-spec-phase` | 2327 | MIT, GSD | Write down what a phase delivers | drop | `brainstorming` already ends with a reviewed written design, and this asks for a second one. Its command `vox gsd docs <phase>` is not valid. `brainstorming`, `gsd-new-milestone` and a built-in prompt (`prompts.rs:53`) name it and would need an edit. | drop, 2026-12-30 |
| `gsd-validate-phase` | 2178 | MIT, GSD | Fill test gaps in a finished phase | drop | Same subject and tool as `gsd-verify-work`. Its command uses the option `--audit`, which does not exist. | drop, 2026-12-30 |
| `gsd-verify-work` | 2391 | MIT, GSD | Check a phase against its requirements | fix | **A failed phase can be recorded as passed:** the tool assumes "passed" when the model does not say otherwise, and the skill does not mention it. The tool also replaces `VERIFICATION.md` with only the evidence passed to it. Tell the model to always pass the result and the full evidence. | fix, 2026-12-30 |
| `internal-comms` | 22393 | Apache-2.0, Anthropic | Company newsletters, team updates and FAQ answers | drop | It calls its templates "the formats that my company likes to use", but they are not the user's. The FAQ guide expects access to company Slack, email and documents. | drop, 2026-12-30 |
| `mcp-builder` | 121756 | Apache-2.0, Anthropic | Guide to building MCP servers for models | keep | Vox connects to MCP servers, so users will want to build them, and the guides are in the folder. The result needs Node or Python. The optional scoring script needs Python, Anthropic's package and a paid Anthropic key. None of this ships with Vox. | keep, 2026-12-30 |
| `skill-creator` | 224992 | Apache-2.0, Anthropic | Write, test and improve skills | fix | The part on writing a good skill is useful and nothing else covers it. Much of the rest is for Claude Code, Claude.ai and Cowork: the description optimiser runs the `claude` program and writes to `.claude/commands`. Cut it to the writing guide and use `vox skill create` and `vox skill install`. Its scripts need Python, which Vox does not ship. | fix, 2026-12-30 |
| `slack-gif-creator` | 43697 | Apache-2.0, Anthropic | Animated GIFs sized for Slack | drop | A narrow hobby task for one chat product. It needs Python with three extra packages, which Vox does not ship. | drop, 2026-12-30 |
| `theme-factory` | 144094 | Apache-2.0, Anthropic | Ten ready-made colour and font themes | drop | Made for slide decks: it shows the user a PDF and asks them to pick. `frontend-design` covers colour and type for apps, and advises against ready-made looks. | drop, 2026-12-30 |
| `vox-graph` | 2955 | Apache-2.0 in the catalog, Vox's own | Find how code connects, using Vox's graph | fixed | It named tools that do not exist. It covers a real Vox feature. In a user's own project the search returns an error until the project is indexed once; the skill lists `vox graph index` but does not say to run it first. That is worth one more line. | keep, 2026-12-30 |
| `web-artifacts-builder` | 45840 | Apache-2.0, Anthropic; bundles shadcn/ui code | Builds React pages for claude.ai | drop | Its purpose is a file to show inside a claude.ai conversation. It needs Node and downloads packages. The bundled shadcn/ui code comes without a licence text of its own. | drop, 2026-12-30 |
| `webapp-testing` | 22394 | Apache-2.0, Anthropic | Test a local web app with Playwright | keep | Testing a web app is common work for Vox users and no other bundled skill covers it. It needs Python and Playwright with a browser, which Vox does not ship. | keep, 2026-12-30 |
| `vox-plugin-populi-mesh` | 195909 | Apache-2.0, Vox's own | Send tasks to the right worker machines | fix | It tells users to put labels under `[mens]` in `Vox.toml`; Vox now warns that this name is outdated and wants `[mesh]` (`populi_toml.rs:111`). **Only the text can change here.** The plugin also holds the program code that connects machines, so dropping it needs its own plan and your permission to edit `crate-edges.allow.v1.json`. | fix, 2026-12-30 |
| `vox-plugin-skill-compiler` | 1343 | Apache-2.0, Vox's own | Check Vox files and Rust workspaces | fix | It says `vox_validate_file` also checks Rust files, but that tool only understands Vox. Say too that the other two tools need a Rust project and `cargo`. Dropping it removes the plugin from `vox-fullstack` and `vox-edge`, and a test that loads it. | fix, 2026-12-30 |
| `vox-plugin-skill-git` | 1588 | Apache-2.0, Vox's own | Reserve files among several agents | fix | The description promises status, diff, commit messages and branches. The text covers only who may edit which file. Vox does have `vox_git_status`, `vox_git_diff`, `vox_git_log` and `vox_git_blame`: add them, or change the description. Dropping it removes the plugin from `vox-fullstack`. | fix, 2026-12-30 |
| `vox-plugin-skill-memory` | 2005 | Apache-2.0, Vox's own | Store and recall facts and sessions | keep | It describes a feature people use across sessions, and its tools exist. No other skill covers it. Dropping it removes the plugin from `vox-fullstack`, `vox-server` and `vox-edge`. | keep, 2026-12-30 |
| `vox-plugin-skill-orchestrator` | 2421 | Apache-2.0, Vox's own | Hand tasks to other agents, watch cost | keep | It explains the core of Vox, running several agents, and its tools exist. Dropping it removes the plugin from `vox-fullstack`, `vox-mesh` and `vox-server`. | keep, 2026-12-30 |
| `vox-plugin-skill-rag` | 1792 | Apache-2.0, Vox's own | Answer questions about images | drop | **It cannot work.** Its only tool always answers "NOT_IMPLEMENTED" (`rag_tools.rs:31`), and the tool list says the same. Dropping it removes the plugin from `vox-fullstack`; users lose nothing that works. It can return when the tool does. | drop, 2026-12-30 |
| `vox-plugin-skill-testing` | 1184 | Apache-2.0, Vox's own | Run tests of a Rust project | fix | The description promises coverage summaries, but neither of its tools gives them. `vox_coverage_report` exists: add it. Say that all of this is for Rust projects with `cargo`. Dropping it removes the plugin from `vox-fullstack`; `vox-plugin-skill-compiler` covers half of it. | fix, 2026-12-30 |
| `vox-plugin-skill-testing-validate` | 2890 | Apache-2.0, Vox's own | Check and repair Vox files in stages | keep | The only skill about testing programs written in Vox. Its commands, options and tools exist. Dropping it removes the plugin from `vox-fullstack`. | keep, 2026-12-30 |
| `vox-plugin-skill-v0` | 1355 | Apache-2.0, Vox's own | Create user interface code from a description | drop | **The repair in plan 751-03 was not enough.** It promises React components from the v0.dev service, but its tool writes Vox code with Vox's own model choice. The catalog already marks the plugin "deprecated". Dropping it removes the plugin from `vox-fullstack` and `vox-edge`. The v0.dev support in `vox build` is separate and stays. | drop, 2026-12-30 |

## What dropping a plugin skill involves

Each `vox-plugin-skill-*` plugin is two files, the skill and its `Plugin.toml`. These places name it as well:

| Place | Which of the eight |
|---|---|
| `Cargo.toml` lines 18 to 25, the `exclude` list | all |
| `crates/vox-plugin-catalog/catalog.toml`, its own entry | all |
| the same file, bundle `vox-fullstack` (lines 255 and 256) | all |
| the same file, bundle `vox-mesh` (line 282) | orchestrator |
| the same file, bundle `vox-server` (line 290) | orchestrator, memory |
| the same file, bundle `vox-edge` (line 298) | compiler, memory, v0 |
| `crates/vox-cli-ci/src/reader_map.rs` lines 190 to 197 | all |
| `.github/workflows/nightly.yml` lines 285 to 287 | all but v0 |
| `crates/vox-plugin-host/tests/plugin_skill_frontmatter_migration.rs` | all |
| `crates/vox-plugin-catalog/tests/catalog_load.rs` lines 66 to 73 | all; v0 also at line 107 |
| `crates/vox-plugin-catalog/src/lib.rs` lines 142 and 143, a test | orchestrator, memory |
| `crates/vox-plugin-catalog/tests/bundle_resolution.rs` | compiler, orchestrator |
| `crates/vox-cli/tests/it/plugin_commands_smoke.rs` | compiler |
| `crates/vox-orchestrator-mcp/tests/it/skill_compiler_via_plugin.rs` | compiler |

Bundles that build on `vox-fullstack` (`vox-ml`, `vox-ml-metal` and `vox-dev`) lose the plugin with it. Plan 751-06
leaves out line 282 and the four catalog and command tests, and gives the last test under `vox-orchestrator`. The list
above is right for code and settings. Some documents under `docs/` name the plugins too; they are not listed.

## The user's answer

2026-12-30: "Accept the proposals. Drop 31, fix 12 and both tool faults on a branch; ask before pushing."
A row marked `fixed` is decided `keep`. The second `brainstorming` stays, and `claude-api` goes.

## Two questions

**1. There is a second `brainstorming`, in `crates/vox-skills/skills/superpowers`. Should it go, so that there is only
one copy?**
Recommendation: keep it. It is a much shorter version written for work on Vox itself, it differs on purpose, and it is
not bundled. If you say no, that file is deleted and the bundled one is the only one left.

**2. `claude-api` is 866 KB and covers one vendor, in a product that works with many. Drop it?**
Recommendation: drop. Someone who programs against Claude can install it from Anthropic's repository. If you keep it,
its description should at least be limited to requests that name Claude or Anthropic.

## Two faults that are in the program, not only in a skill

Better text lowers the risk, but the tools behave the same when called from the command line or without a skill:

- `vox gsd new-milestone` replaces an existing roadmap, requirements list and state file without asking.
- `vox_gsd_verify_work` records "passed" when no result is given. The command line version records "failed".

They need a code change, which no plan covers yet.

## Accepted leftovers

The check of plan 751-06 does not look in three places, because they are history: `.planning/`, `archive/` folders and changelogs. The files below still name a dropped skill and stay as they are.

- algorithmic-art contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- algorithmic-art docs/src/architecture/skill-ecosystem-audit-2026-08-01.md: dated document; it describes how things were on its date
- algorithmic-art docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- algorithmic-art docs/superpowers/specs/2026-08-01-skill-ecosystem-improvements-design.md: dated design; it describes how things were on its date
- brand-guidelines contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- brand-guidelines docs/src/architecture/skill-ecosystem-audit-2026-08-01.md: dated document; it describes how things were on its date
- brand-guidelines docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- brand-guidelines docs/superpowers/specs/2026-08-01-skill-ecosystem-improvements-design.md: dated design; it describes how things were on its date
- canvas-design contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- canvas-design docs/src/architecture/skill-ecosystem-audit-2026-08-01.md: dated document; it describes how things were on its date
- canvas-design docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- canvas-design docs/superpowers/specs/2026-08-01-skill-ecosystem-improvements-design.md: dated design; it describes how things were on its date
- claude-api contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- claude-api docs/src/architecture/skill-ecosystem-audit-2026-08-01.md: dated document; it describes how things were on its date
- claude-api docs/src/architecture/skill-ecosystem-interop-research-2026-06-12.md: dated document; it describes how things were on its date
- claude-api docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- claude-api docs/superpowers/plans/2026-09-22-chat-research-real-e2e.md: dated plan; it describes how things were on its date
- claude-api docs/superpowers/specs/2026-08-01-skill-ecosystem-improvements-design.md: dated design; it describes how things were on its date
- gsd-add-tests docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-audit-fix docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-audit-milestone docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-audit-uat docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-autonomous docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-capture docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-code-review docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-code-review docs/src/architecture/axis-cli-ergonomics-and-surface-consolidation-research-2026.md: dated plan or record of a review run with the command of that name; it does not point to the bundled skill
- gsd-code-review docs/src/architecture/self-healing-openwiki-and-docs-reality-findings-2026.md: dated plan or record of a review run with the command of that name; it does not point to the bundled skill
- gsd-code-review docs/src/architecture/unified-workstream-execution-plan-2026.md: dated plan or record of a review run with the command of that name; it does not point to the bundled skill
- gsd-code-review docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md: dated plan or record of a review run with the command of that name; it does not point to the bundled skill
- gsd-explore docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-extract-learnings docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-fast docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-map-codebase docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-mvp-phase docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-new-project docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-next docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-pause-work docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-phase docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-quick docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-resume-work docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-ship docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-spec-phase docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- gsd-validate-phase docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- internal-comms contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- internal-comms docs/src/architecture/skill-ecosystem-audit-2026-08-01.md: dated document; it describes how things were on its date
- internal-comms docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- internal-comms docs/superpowers/specs/2026-08-01-skill-ecosystem-improvements-design.md: dated design; it describes how things were on its date
- skill-rag contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- skill-rag contracts/reports/docs-freshness/ledger.v1.json: generated report; the scheduled refresh writes it
- skill-rag docs/src/architecture/plugin-system-deep-audit-2026-05-08.md: dated document; it describes how things were on its date
- skill-rag docs/src/architecture/plugin-system-redesign-2026.md: dated document; it describes how things were on its date
- skill-rag docs/src/architecture/plugin-system-redesign-sp1-plan-2026.md: dated document; it describes how things were on its date
- skill-rag docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- skill-v0 contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- skill-v0 contracts/reports/docs-freshness/ledger.v1.json: generated report; the scheduled refresh writes it
- skill-v0 docs/src/architecture/plugin-system-deep-audit-2026-05-08.md: dated document; it describes how things were on its date
- skill-v0 docs/src/architecture/plugin-system-redesign-2026.md: dated document; it describes how things were on its date
- skill-v0 docs/src/architecture/plugin-system-redesign-sp1-plan-2026.md: dated document; it describes how things were on its date
- skill-v0 docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- slack-gif-creator contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- slack-gif-creator docs/src/architecture/skill-ecosystem-audit-2026-08-01.md: dated document; it describes how things were on its date
- slack-gif-creator docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- slack-gif-creator docs/superpowers/specs/2026-08-01-skill-ecosystem-improvements-design.md: dated design; it describes how things were on its date
- theme-factory contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- theme-factory docs/src/architecture/skill-ecosystem-audit-2026-08-01.md: dated document; it describes how things were on its date
- theme-factory docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- vox-plugin-skill-rag contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- vox-plugin-skill-rag docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- vox-plugin-skill-rag docs/src/architecture/plugin-system-redesign-sp1-plan-2026.md: dated document; it describes how things were on its date
- vox-plugin-skill-rag docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- vox-plugin-skill-rag graphify-out/COVERAGE_MAP.md: generated report of 2026-06-07; it records that run
- vox-plugin-skill-v0 contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- vox-plugin-skill-v0 docs/agents/doc-inventory.json: generated list of files that was already out of date in many other places; refreshing it is a change of its own
- vox-plugin-skill-v0 docs/src/architecture/plugin-system-redesign-sp1-plan-2026.md: dated document; it describes how things were on its date
- vox-plugin-skill-v0 docs/superpowers/plans/2026-06-20-vox-telemetry-coolify-deployment.md: dated plan; it describes how things were on its date
- vox-plugin-skill-v0 docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
- vox-plugin-skill-v0 graphify-out/COVERAGE_MAP.md: generated report of 2026-06-07; it records that run
- web-artifacts-builder contracts/kb/eval/corpus.jsonl: fixed snapshot of the docs that the search quality tests measure against
- web-artifacts-builder docs/src/architecture/skill-ecosystem-audit-2026-08-01.md: dated document; it describes how things were on its date
- web-artifacts-builder docs/superpowers/plans/2026-08-01-skill-ecosystem-phase1-consolidation.md: dated plan; it describes how things were on its date
