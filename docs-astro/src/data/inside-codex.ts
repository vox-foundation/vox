// Canonical 6-Pillar Roman Architectural Codex data for <VoxInsideCodex /> ("What is inside").
// Respects SINGLE-DEMO-01 (zero multi-target CRUD or 82.0% benchmark duplication), COPY-GATE-v114
// (zero promotional adjectives, strict 4-grade honesty), and zero bare `vox-lang` crate collisions.

export type CodexMaturity = 'Working' | 'Prototype' | 'Working / Prototype';
export type CodexAccent = 'brass' | 'terracotta' | 'malachite' | 'oxblood' | 'verdigris' | 'corinthian';

export interface CodexPillar {
  id: string;
  numeral: 'I' | 'II' | 'III' | 'IV' | 'V' | 'VI';
  classicalDomain: string;
  title: string;
  /** Plain-language name a non-programmer can read. */
  plainTitle: string;
  /** One plain sentence: what this part does for you. */
  plain: string;
  /** Inner markup of a 24x24 stroke icon (currentColor), drawn for this domain. */
  icon: string;
  maturity: CodexMaturity;
  accent: CodexAccent;
  /** Concise 2-line architectural thesis (inline backticks render as <code> elements). */
  thesis: string;
  /** Three concrete, metric-anchored mechanism bullets. */
  bullets: [string, string, string];
  /** Primary workspace crates owning this domain. */
  crates: string[];
  /** Real CLI entrypoint displayed in the shared Scriptorium Proof Well header. */
  cli: string;
  /** Real .vox source and/or captured CLI diagnostic shown in the Scriptorium Proof Well. */
  proofCode: string;
  /** Provenance note under the Scriptorium Proof Well (inline backticks render as <code>). */
  proofNote: string;
  docHref: string;
  docLabel: string;
}

export const codexPillars: CodexPillar[] = [
  {
    id: 'fabrica',
    plainTitle: 'The language and its safety checks',
    plain:
      "You describe your app once; Vox checks that every piece fits before anything runs, and points to the exact line when it doesn't.",
    icon: '<path d="M12 2.5 4 5.5v6c0 4.6 3.3 8.6 8 10 4.7-1.4 8-5.4 8-10v-6z"/><path d="m8.5 12 2.5 2.5 4.5-5"/>',
    numeral: 'I',
    classicalDomain: 'FABRICA',
    title: 'Language, Capabilities & VUV v2',
    maturity: 'Working',
    accent: 'brass',
    thesis:
      'Algebraic totality (`Option[T]`, `Result[T]`, phantom `Id[T]`) paired with static `@pure` / `@uses` authority algebra and 35 compile-time WebIR UI passes.',
    bullets: [
      '`-63.7%` `Syntax-K` token surface; `@uses(...)` projects `--caps` sandboxes and Tauri 2 `capabilities/default.json` ACLs.',
      '35 blocking VUV v2 checks audit 4-theme contrast, z-layers, and handler wiring (dogfooded across 7 `.vox` Axis decks + `vox import-ui`).',
      '57 auto-exported ISO EBNF, Lark, JSON-Schema, and `XGrammar-2` productions (`vox grammar`) plus 202 typed `VoxDiagram` SVGs.',
    ],
    crates: ['vox-compiler', 'vox-codegen-svelte', 'vox-tauri-codegen', 'vox-grammar-export', 'vox-diagram'],
    cli: 'vox check examples/golden/svelte_tauri_workbench/workbench.vox',
    proofCode:
      '$ vox check MockPanel.vox\nerror[vox/vuv/hollow-handler]: Interactive event handler has an empty body:\n  wire a state mutation, state_machine transition, or typed endpoint call.\n\n$ vox grammar --format ebnf | head -n 5\n(* EBNF Grammar for Vox 0.6.0 — auto-generated from parser/descent/ *)\n(* 57 production rules — do not hand-edit *)\n(* mod.rs: parse_module, parse_decl *)\nmodule = { decl } ;',
    proofNote:
      'Captured from `validate_totality.rs` (`VUV v2`) and `vox-grammar-export`; brownfield `.tsx`/`.svelte` files lift via `vox import-ui --check`.',
    docHref: '/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026/',
    docLabel: 'VUV v2 specification',
  },
  {
    id: 'concilium',
    plainTitle: 'Work that survives restarts',
    plain:
      'Long jobs (a checkout, a nightly import, a team of AI agents) pick up where they left off after a crash, without doing anything twice.',
    icon: '<circle cx="6" cy="6" r="2.5"/><circle cx="18" cy="6" r="2.5"/><circle cx="12" cy="18" r="2.5"/><path d="M8.3 7.2 10.8 16M15.7 7.2 13.2 16M8.5 6h7"/>',
    numeral: 'II',
    classicalDomain: 'CONCILIVM',
    title: 'Durable Workflows, Actors & Signed Swarms',
    maturity: 'Prototype',
    accent: 'terracotta',
    thesis:
      'SQLite-journaled `workflow` / `activity` replay, supervised mailbox `actor`s, `#seq` + `traceparent` swarms over Iroh QUIC, and `BLAKE3` tool receipts.',
    bullets: [
      '`VoxDbTracker` (`ADR-019`) journals activity ordinals, timers, and signals beside supervised `actor` state machines so restarts skip completed side effects.',
      'Concilium stamps every bulletin and Populi QUIC envelope (`ADR-047`) with monotonic `#seq` + W3C `traceparent` and `ADR-025` hopper TTL locks.',
      'Spoke-ranks top 20 of 424 MCP tools per turn with 3 rolling KV cache breakpoints and `ADR-029` `BLAKE3` keyed-MAC execution receipts.',
    ],
    crates: ['vox-workflow-runtime', 'vox-actor-runtime', 'vox-orchestrator', 'vox-mesh-transport', 'vox-llm-egress'],
    cli: 'VOX_WORKFLOW_RUN_ID=order-42 vox run examples/golden/durable_workflow_real.vox',
    proofCode:
      'actor CheckoutSupervisor {\n    on OrderDone(order_id: str) to str {\n        return "recorded:" + order_id\n    }\n}\n\nworkflow checkout(amount: int) to Result[str] {\n    let tx = charge_card(amount)?      // ordinal 0 persisted in workflow_activity_log\n    let receipt = send_receipt(tx)?    // ordinal 1 replayed cleanly on VOX_WORKFLOW_RUN_ID resume\n    return Ok(receipt)\n}\n\n// ADR-029 ToolReceiptLedger entry audited by vox_verify_task_claims:\n{ "tool": "vox_run_tests", "swarm_seq": 42, "blake3_args": "7f83b165...", "blake3_keyed_mac": "a4e92c01..." }',
    proofNote:
      'Real `durable_workflow_real.vox` + `actor` mailbox supervision paired with `ToolReceiptLedger` (`crates/vox-orchestrator/src/tool_receipt.rs`).',
    docHref: '/tutorials/tut-workflow-durability/',
    docLabel: 'Durable workflows',
  },
  {
    id: 'bibliotheca',
    plainTitle: 'A memory for your project',
    plain:
      'Vox indexes your code and docs so people and assistants find the right answer, and keeps untrusted web text out of the instructions an assistant follows.',
    icon: '<path d="M3 5.5c3-1.3 6-1.3 9 0v14c-3-1.3-6-1.3-9 0z"/><path d="M21 5.5c-3-1.3-6-1.3-9 0v14c3-1.3 6-1.3 9 0z"/><circle cx="16.5" cy="10" r="1"/><circle cx="16.5" cy="14.5" r="1"/><path d="M16.5 11v2.5"/>',
    numeral: 'III',
    classicalDomain: 'BIBLIOTHECA',
    title: 'HippoRAG Knowledge Base, Code Graph & OpenWiki',
    maturity: 'Working / Prototype',
    accent: 'malachite',
    thesis:
      'Three isolated `VoxDb v100` knowledge shards fusing BM25, vectors, 7-language AST symbol edges, and HippoRAG PageRank under 4 fail-closed trust tiers.',
    bullets: [
      'Reciprocal Rank Fusion combines Tantivy 0.22 BM25, embeddings, symbol edges, and Personalized PageRank + Leiden communities (`vox kb eval`, Working).',
      '`ContextTrustTier` (`Untrusted < Advisory < Trusted < SystemVerified`, no `Default` impl) bars untrusted scrapes from system prompts (Working).',
      '7-language `vox graph` (404 federated nodes, Working) drives `0`-token Tier-1 `openwiki:auto` fence healing (`wiki-sync`, Prototype).',
    ],
    crates: ['vox-search', 'vox-graph-reader', 'vox-doc-pipeline', 'vox-kb-facets', 'vox-db'],
    cli: 'vox kb status',
    proofCode:
      '$ vox kb status\nKB Library index · corpus_root: docs/src · last-indexed commit: 5980cb826 (Tantivy + HippoRAG ready)\n\n<!-- openwiki:auto:start id="interface-inventory" -->\n| Symbol | Surface | Verified AST Anchor |\n| `handle_tool_call_with_receipt` | MCP Dispatch | `crates/vox-orchestrator-mcp/src/dispatch.rs` |\n<!-- openwiki:auto:end -->',
    proofNote:
      '`vox kb` and `vox graph` are Working; Tier-1 `vox ci wiki-sync --polyglot --heal` (`openwiki:auto`) is Prototype.',
    docHref: '/tutorials/tut-knowledgebase-and-openwiki/',
    docLabel: 'HippoRAG & OpenWiki',
  },
  {
    id: 'scientia',
    plainTitle: 'Research you can check',
    plain:
      'Each claim in a report is linked to its source and checked. If anyone edits the text after it is approved, it must be approved again.',
    icon: '<path d="M6 3h8l4 4v6"/><path d="M14 3v4h4M6 3v17h6"/><circle cx="16.5" cy="17" r="3"/><path d="m18.8 19.3 2.2 2.2"/>',
    numeral: 'IV',
    classicalDomain: 'SCIENTIA',
    title: 'Epistemic Research & 7-Stage Preprint Studio',
    maturity: 'Prototype',
    accent: 'oxblood',
    thesis:
      'Local-canon prior-art preflight, Socrates 3-tier NLI claim verification with Anti-Ouroboros taint tracking, and hash-bound `arXiv.org` bundle assembly.',
    bullets: [
      'Preflights local KB shards before querying `OpenAlex`, `arXiv`, `Wikipedia`, `SearXNG`, and `Tavily` across `Off | Auto | Fast | Deep` lanes.',
      'Scores atomic claims as `Supported`, `Contradicted`, or `Abstained`, blocking synthetic agent outputs from re-entering citations as prior art.',
      '7-stage manuscript pipeline binds human `ApprovalToken`s to `SHA3-256` content digests and emits LaTeX + BibTeX `.tar.gz` archives.',
    ],
    crates: ['vox-scientia', 'vox-publisher', 'vox-research-shim', 'vox-search'],
    cli: 'vox scientia publication-preflight --publication-id ppr-code-rag-2026 --with-worthiness',
    proofCode:
      '$ vox research run "Compare HippoRAG Personalized PageRank vs dense vector RAG" --lane deep --waves 3 --json\n{"preflight_kb_hits":6,"claims_supported":14,"claims_abstained":2,"anti_ouroboros_quarantined":0}\n\n$ vox scientia publication-arxiv-bundle --scaffold scaffold.json --figures-dir figures --output dist/ppr-code-rag-2026-arxiv.tar.gz --primary-category cs.SE\nVerified ORCID + DOI + dual ApprovalToken (content_sha3_256 match) -> dist/ppr-code-rag-2026-arxiv.tar.gz',
    proofNote:
      'Editing a single character of manuscript text after approval invalidates `content_sha3_256` and requires fresh reviewer sign-off.',
    docHref: '/tutorials/tut-deep-research-and-scientia/',
    docLabel: 'Scientia studio',
  },
  {
    id: 'mens',
    plainTitle: 'An AI model trained on Vox',
    plain:
      'An experimental small coding model trained on Vox, on your own machine. A new version is blocked if tests show it got worse at something it already did well.',
    icon: '<path d="M12 4.5C9 2.5 4.5 4 4.5 8c-1.8 1-2 4 0 5-.5 3 2.5 5.5 5 4.5L12 19.5"/><path d="M12 4.5c3-2 7.5-.5 7.5 3.5 1.8 1 2 4 0 5 .5 3-2.5 5.5-5 4.5L12 19.5z"/><path d="M12 4.5v15M8 9h2M14 13h2"/>',
    numeral: 'V',
    classicalDomain: 'MENS',
    title: 'Pure-Rust Candle QLoRA & Apple Silicon oMLX',
    maturity: 'Prototype',
    accent: 'verdigris',
    thesis:
      'Zero-Python Candle `--use-rslora` fine-tuning (`0.8B` to `27B`) policed by a 13-spoke scope firewall (8 codegen spokes blocked), 16-suite held-out dedup, and `oMLX` export.',
    bullets: [
      'Trains Qwen3.5 / Qwen3.8 on Metal, CUDA, or CPU; `spoke-scope-policy.v1.yaml` permits 4 active spokes (`vox-lang`, `harness`, `vox-arch`, `oratio`) while blocking 8 deterministic emitters.',
      '64-perm Tabulation MinHash AST dedup + `W-BFD` block-diagonal sequence packing + 16-suite `XXH3-128` `HeldoutFirewall` (`0` leaks).',
      'Paired McNemar (`alpha = 0.05`) + `3x32` reasoning collateral gates; byte-deterministic `oMLX` export (`1.56x` prefix-KV p50 speedup).',
    ],
    crates: ['vox-populi', 'vox-ml-cli', 'vox-plugin-mens-candle-core', 'vox-corpus', 'vox-eval'],
    cli: 'vox mens train --preset qwen35_4b --backend qlora --use-rslora --device metal',
    proofCode:
      '$ vox ci spoke-policy-guard\nActive spokes verified: [vox-lang, harness, vox-arch, oratio]; 8 deterministic codegen spokes blocked.\n\n$ vox mens eval-collateral-damage --pre-score baseline.json --post-adapter mens/runs/qwen35_4b\nHeldoutFirewall: 16/16 XXH3-128 suites clean (0 leaks) · 3x32 reasoning delta: +0.8% (<= 5.0% drop ceiling)\nExported Apple Silicon oMLX adapter: adapters.safetensors + adapter_config.json',
    proofNote:
      '`vox mens serve` refuses any checkpoint lacking a passing `collateral_damage_report.json`; published weights live on `vox-foundation/vox-mens-index`.',
    docHref: '/how-to/how-to-train-mens-macos-metal/',
    docLabel: 'MENS & oMLX guide',
  },
  {
    id: 'scriptorium-clavis',
    plainTitle: 'Data, command line and passwords',
    plain:
      'Work with spreadsheets and data files, use your usual command line, and keep passwords and keys locked in one vault instead of scattered.',
    icon: '<circle cx="8" cy="15" r="4"/><path d="m11 12 9-9M17 6l2.5 2.5M14.5 8.5 16.5 10.5"/>',
    numeral: 'VI',
    classicalDomain: 'SCRIPTORIVM & CLAVIS',
    title: 'Data Stdlib, 5-Shell PTY, Clavis Vault & Crypto',
    maturity: 'Working / Prototype',
    accent: 'corinthian',
    thesis:
      'Capability-gated Polars/Arrow/PyTorch stdlib, sub-millisecond 5-shell `OSC 633` terminal blocks, multi-account `Clavis` secrets, and `#![forbid(unsafe_code)]` crypto.',
    bullets: [
      'All 36 secret consumers route through `Clavis` (`vox-secrets`, Working); application AEAD, `BLAKE3`, `SHA3-256`, and `Ed25519` route through `vox-crypto` (Working).',
      'Lazy `std.frame` / `std.array` / `std.tensor` (`*.pt2`) plans execute only under `@uses(python, fs)` + `--caps py:allow` (`256 MB` cap, Prototype).',
      '`0.0061 ms` p50 5-shell `OSC 633` WebGL2/TUI PTY (`zsh`, `bash`, `fish`, `pwsh`, `nu` with `!nu` JSON pipelines & `VoxReplSession`, Prototype).',
    ],
    crates: ['vox-secrets', 'vox-crypto', 'vox-account', 'vox-python-bridge', 'vox-terminal-core'],
    cli: 'vox secrets doctor',
    proofCode:
      '$ vox secrets doctor && vox ci secret-env-guard\nClavis vault ready (0 raw env::var secret reads; 0 banned MD5/SHA-1/AEGIS/OpenSSL imports).\n\nimport std.frame\n\n@uses(python, fs)\nfn main() {\n    let west = frame.scan_csv("fixtures/py_frame_report.csv").filter(frame.col("region").eq("west"))\n    let rows = west.group_by(["month"]).agg([frame.col("amount").sum().alias("revenue")]).collect().unwrap()\n    assert(rows.num_rows() is 2)\n}',
    proofNote:
      '`Clavis` and `vox-crypto` are Working (`vox audit code`); `--caps py:allow` and the 5-shell `OSC 633` PTY (`contracts/reports/terminal-bench.v1.json`) are Prototype.',
    docHref: '/reference/secrets-ssot/',
    docLabel: 'Clavis & crypto SSOT',
  },
];
