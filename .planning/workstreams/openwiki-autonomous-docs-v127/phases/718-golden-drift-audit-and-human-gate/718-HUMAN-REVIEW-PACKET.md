# Phase 718 Human Review Packet — Golden Drift Eval Set v2

## Summary

| Metric | Value |
|---|---|
| Schema version | `1` |
| Total cases audited | `89` |
| CleanVerified candidates | `76` (`54` drift, `22` benign; minimum `50` required) |
| FlaggedStale (withheld) | `3` |
| FlaggedMislabeled (withheld) | `3` |
| FlaggedAmbiguous (withheld) | `7` |
| Projected human-subset precision | `100.00%` (threshold `>= 80.00%`) |
| Projected human-subset false-positive rate | `0.00%` (threshold `<= 10.00%`) |

## Section 1: Flagged / Withheld Cases (Excluded from Promotion)

### GD2-0015 — `FlaggedMislabeled` (`benign` | `c2edb14ae` | `docs/src/how-to/how-to-ai-agents.md`)

- **Reasons:** labeled benign, but fixed_line repaired missing/retired mention(s): vox test-mcp
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `2ab76f1ec284dd3dcdedcdc5fbe45994a55f195e6aa82bdba1829ae082eeb0c5`
- **Stale line:** Never guess if a tool works. You can test your tool directly against the generated server. (Note: A dedicated `vox test-mcp` CLI is an aspirational future feature).
- **Fixed line:** Never guess if a tool works. Verify tool registration and surface parity against the generated server using `vox ci mcp-vox-surface-parity`.

### GD2-0108 — `FlaggedAmbiguous` (`drift` | `185893b67` | `docs/src/architecture/2026-08-01-voxdb-audit-condensation-plan.md`)

- **Reasons:** unanchored prose-only drift edit (no missing/retired mention, retired Vox decorator, or broken relative link in stale_line)
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `e164f0daae8bc05e8faf97785b3106b94f42b730cd076d79cdb201641cc473a2`
- **Stale line:** **Tech Stack:** Rust 2024, `cargo`, VoxScript (`vox run`), `turso`/SQLite, Markdown.
- **Fixed line:** **Tech Stack:** Rust 2024, `cargo`, VoxLang (`vox run`), `turso`/SQLite, Markdown.

### GD2-0368 — `FlaggedAmbiguous` (`drift` | `885fd254d` | `docs/src/adr/034-candle-qlora-stack-upgrades.md`)

- **Reasons:** unanchored prose-only drift edit (no missing/retired mention, retired Vox decorator, or broken relative link in stale_line)
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `7c90e207d53821166512bc08812eb870d2f2074cb49e132b7d546a4ba6df8c59`
- **Stale line:** - Track **one upgrade initiative** with: MSRV check, `cargo vox-cuda-release` smoke, MENS eval matrix slice, and lockfile diff review for `zip` / `rand` / `half` transitive shifts.
- **Fixed line:** - Track **one upgrade initiative** with: MSRV check, CUDA release-build smoke, and lockfile diff review for `zip` / `rand` / `half` transitive shifts.

### GD2-0972 — `FlaggedAmbiguous` (`drift` | `b670b4a62` | `docs/src/reference/oratio-speech.md`)

- **Reasons:** unanchored prose-only drift edit (no missing/retired mention, retired Vox decorator, or broken relative link in stale_line)
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `de7b5e56079ccb7357afdd1863245790a569b266cb5a0553d866eeff84b1d1b3`
- **Stale line:** - `crates/vox-codegen/src/codegen_ts/` — `Speech.transcribe` stub
- **Fixed line:** - `crates/vox-codegen-ts/src/` — `Speech.transcribe` stub

### GD2-1045 — `FlaggedAmbiguous` (`drift` | `0bb28cbff` | `docs/src/architecture/data-storage-lint-and-ci-spec-2026.md`)

- **Reasons:** unanchored prose-only drift edit (no missing/retired mention, retired Vox decorator, or broken relative link in stale_line)
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `9d8ad5bbf12913a0e669484599660f2bb562c89a9bc2b45c8b2ea6d585dfb349`
- **Stale line:** `cargo deny check` is not currently invoked by `.gitlab-ci.yml` or `.github/workflows/ci.yml` (grep confirms). M-62 adds:
- **Fixed line:** `cargo deny check` is not currently invoked by `.github/workflows/ci.yml` (grep confirms). M-62 adds:

### GD2-1639 — `FlaggedAmbiguous` (`drift` | `c2c1b9f2c` | `docs/src/architecture/eval-sandbox-deployment.md`)

- **Reasons:** unanchored prose-only drift edit (no missing/retired mention, retired Vox decorator, or broken relative link in stale_line)
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `710f042332c58767491c94b394f3a16d7e371b898aad8ada0a155cc5829ef985`
- **Stale line:** Secrets resolve through **Clavis** from canonical env vars ([`deploy-contract.md`](../ci/deploy-contract.md)):
- **Fixed line:** Secrets resolve through **vox-secrets** from canonical env vars ([`deploy-contract.md`](../ci/deploy-contract.md)):

### GD2-1702 — `FlaggedAmbiguous` (`drift` | `c2c1b9f2c` | `docs/src/architecture/scientia-mesh-integration-research-2026.md`)

- **Reasons:** unanchored prose-only drift edit (no missing/retired mention, retired Vox decorator, or broken relative link in stale_line)
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `aa66fd44f37837de96fdffef506454fedd17b1ae3bd209ffd3313ba747a94d88`
- **Stale line:** - Turn on the new `ScoringWeights` fields with conservative defaults (near-zero influence) behind a Clavis-flagged feature key.
- **Fixed line:** - Turn on the new `ScoringWeights` fields with conservative defaults (near-zero influence) behind a vox-secrets-flagged feature key.

### GD2-2026 — `FlaggedAmbiguous` (`drift` | `ce22efcf0` | `docs/src/reference/env-vars.md`)

- **Reasons:** unanchored prose-only drift edit (no missing/retired mention, retired Vox decorator, or broken relative link in stale_line)
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=false`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `0a22a88df1d3314cc7abf7fe451cf7a87e1903e8371c6c43e2cf4ef8ec2cc9dd`
- **Stale line:** | `VOX_MESH_TOKEN` / `VOX_MESH_WORKER_TOKEN` / `VOX_MESH_SUBMITTER_TOKEN` / `VOX_MESH_ADMIN_TOKEN` | Populi control-plane bearer roles (Clavis SSOT); legacy single-token mode uses `VOX_MESH_TOKEN` only. See [mens SSOT](populi.md). |
- **Fixed line:** | `VOX_MESH_TOKEN` / `VOX_MESH_WORKER_TOKEN` / `VOX_MESH_SUBMITTER_TOKEN` / `VOX_MESH_ADMIN_TOKEN` | Populi control-plane bearer roles (Secrets SSOT); legacy single-token mode uses `VOX_MESH_TOKEN` only. See [mens SSOT](populi.md). |

### GD2-2079 — `FlaggedMislabeled` (`benign` | `ce22efcf0` | `docs/src/reference/secrets-ssot.md`)

- **Reasons:** labeled benign, but fixed_line replaced retired CLI surface `vox clavis`
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=false`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `0b247475b44bbef2eb3fdb823eb111cb2dc3f5b3888dd6dec40ac6d2249fd044`
- **Stale line:** - `vox clavis get <registry>`
- **Fixed line:** - `vox secrets get <registry>`

### GD2-2354 — `FlaggedStale` (`drift` | `33e1329bf` | `docs/src/architecture/vox-packaging-research-findings-2026.md`)

- **Reasons:** doc_path `docs/src/architecture/vox-packaging-research-findings-2026.md` does not exist at HEAD
- **HEAD check:** `doc_exists_at_head=false`, `fixed_line_present_at_head=false`, `stale_flagged=true`, `fixed_flagged=false`
- **Computed `case_sha256`:** `7f9a8ca603c1275851a466074a8e44a5f20d52a94e72b1d8574d3e1dc769ec28`
- **Stale line:** - Runtime behavior for `vox install` is an explicit hard error in [crates/vox-cli/src/commands/install.rs](../../../crates/vox-cli/src/commands/install.rs).
- **Fixed line:** - **Historical (pre‑2026 wave):** `Install` had been a hidden migration-error variant; that shim is removed.

### GD2-2506 — `FlaggedStale` (`drift` | `925f74ee6` | `docs/src/reference/populi-lora-ownership.md`)

- **Reasons:** doc_path `docs/src/reference/populi-lora-ownership.md` does not exist at HEAD; fixed_line contains broken relative link(s): populi-training.md
- **HEAD check:** `doc_exists_at_head=false`, `fixed_line_present_at_head=false`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `246558538cfa736e7a69b39fc0a454822073736b83240b4a4ed873790cf509f3`
- **Stale line:** - [`populi-training-ssot.md`](populi-training-ssot.md) — CLI, kernels, manifests, CI commands.
- **Fixed line:** - [`populi-training.md`](populi-training.md) — CLI, kernels, manifests, CI commands.

### GD2-2596 — `FlaggedStale` (`benign` | `c2edb14ae` | `docs/src/architecture/docs-system-ssot.md`)

- **Reasons:** superseded by GD2-2546
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=false`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `7af55873a97d70a6b5a866b5164d7eab5d8daa4e9ede829554b43a72a142ac27`
- **Stale line:** | `architecture/subsystems/*.generated.md` | `vox ci wiki-sync` (`vox-doc-pipeline` openwiki) | `docs/src/architecture/layers.toml` + `Cargo.toml` |
- **Fixed line:** | `architecture/subsystems/*.generated.md` & polyglot `docs/wiki/*.md` | `vox ci wiki-sync` (`--polyglot`, `--heal`) | `docs/src/architecture/layers.toml` + `Cargo.toml` (or polyglot source/manifests) |

### GD2-2656 — `FlaggedMislabeled` (`benign` | `e9c70f945` | `docs/src/architecture/llm-first-shell-nushell-skills-mcp-research-2026.md`)

- **Reasons:** labeled benign, but fixed_line repaired broken relative link(s): ../../../.planning/workstreams/unified/ROADMAP.md
- **HEAD check:** `doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`
- **Computed `case_sha256`:** `32c837c37600f68b8a2d71386d5b294111314d951f9701190fe1b4aeb9596069`
- **Stale line:** The architecture in this document is sequenced into three cohesive phases in [`.planning/workstreams/unified/ROADMAP.md`](../../../.planning/workstreams/unified/ROADMAP.md):
- **Fixed line:** The architecture in this document is sequenced into three cohesive phases in `.planning/workstreams/unified/ROADMAP.md`:

## Section 2: CleanVerified Promotion Candidates

### GD2-0099 — `drift` (`88057bf35` | `docs/src/reference/tavily-integration-ssot.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `fd4faae38a7ab73d970df3736071102f371906105e66f0c21e1c017ebaaddc62`
- **Stale line:** - [ ] `vox search "test query" --tavily` returns results from Tavily backend
- **Fixed line:** - [ ] Tavily integration test (`cargo test -p vox-search --test tavily_dispatcher_test`) returns results from Tavily backend

### GD2-0211 — `benign` (`185893b67` | `docs/src/architecture/vox-gui-native-roadmap-2026.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `40a97476d2181c447dfde3a67723187e3879b3b377029ef178705a596797e25a`
- **Stale line:** ```vox
- **Fixed line:** ```text

### GD2-0317 — `drift` (`43a74412b` | `docs/src/architecture/vox-as-llm-target-audit-and-plan-2026.md`)

- **Verification:** stale_line contains broken relative link(s): crates/vox-orchestrator-mcp/src/lib.rs (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `bc0a6750e4ca0d84d3d764a2054735d14835f5715adac6835b225a365c853543`
- **Stale line:** | **MCP server** with 50+ tool modules / 100+ tools | [vox-orchestrator-mcp/src/lib.rs](crates/vox-orchestrator-mcp/src/lib.rs) — code validation, VCS (with banned-command denylist + `vox.vcs.exec` telemetry), planning loop, introspection, browser, shell, memory, RAG, task management, ACI envelope, agentos telemetry. |
- **Fixed line:** | **MCP server** with 50+ tool modules / 100+ tools | [vox-orchestrator-mcp/src/lib.rs](../../../crates/vox-orchestrator-mcp/src/lib.rs) — code validation, VCS (with banned-command denylist + `vox.vcs.exec` telemetry), planning loop, introspection, browser, shell, memory, RAG, task management, ACI envelope, agentos telemetry. |

### GD2-0411 — `drift` (`e4afa966d` | `docs/src/reference/vox-web-stack.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `de486421b463104b0609cabae6346bc0e03ad280c000f7b05714d3b242b52a87`
- **Stale line:** > **`vox-dashboard` is the Single Source of Truth** for the Vox user-facing frontend experience (see [ADR 030](../adr/030-state-machine-ssot.md) and [ADR 031](../adr/031-deprecate-vox-vscode.md)).
- **Fixed line:** > **`crates/vox-gui` is the canonical primary Vox user-facing GUI and orchestration surface** (see [ADR 045](../adr/045-tauri-gui-replaces-axum-dashboard.md), ratified). The legacy Axum `vox-dashboard` this section previously described was decommissioned 2026-05-12 and no longer exists in the tree.

### GD2-0428 — `benign` (`1da20c41e` | `docs/src/architecture/2026-09-22-voxdb-turso-pooling-and-mvcc-recommendation.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=false`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `0005f64f62d009384f6fa6bc1763655633ffe6d589d105c40a511b99015b4d27`
- **Stale line:** touches the file, serialized cheaply through an in-process
- **Fixed line:** touches the file, serialized cheaply through an in-process `tokio::Mutex`.

### GD2-0476 — `drift` (`c8558b38d` | `docs/src/architecture/voxup-omnibus-installer-spec-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `abdb80ea5d56d1e516e9de131f4efcca7444a5de534c20329f99ed71b930c9fc`
- **Stale line:** 3. **WASM Sysroots:** Pre-compiled `wasm32-wasip1` standard libraries. No local Cargo/Rustup is needed for `vox run --isolation wasm`.
- **Fixed line:** 3. **Script runtime:** The `vox` binary is enough for script-shaped files (ADR-048). `cargo` / `rustc` / `wasm32-wasip1` are not required.

### GD2-0518 — `drift` (`4cbcd9db4` | `docs/src/architecture/multi-agent-vcs-replication-impl-plan-phase1-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `c8b8d24f29b6918a6f4c15e2e6c486cbd2e023d855507f7decec680203b5c23b`
- **Stale line:** - Modify: `docs/src/architecture/research-index.md`
- **Fixed line:** - Set valid frontmatter (`title`, `description`, `category`, `status`). Do not recreate `research-index.md`.

### GD2-0548 — `drift` (`58af61bfb` | `docs/src/how-to/external-app-bootstrap.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `896887cda28877502154ce3192b4b303ee681535a6a9666e7f2f54bae3d98374`
- **Stale line:** - Prefer release binaries per **`docs/src/reference/ref-installation.md`** (`scripts/install.ps1` / `scripts/install.sh`), or **`vox upgrade`** from an existing install.
- **Fixed line:** - Prefer release binaries per **`docs/src/reference/installation.md`** (`scripts/install.ps1` / `scripts/install.sh`), or **`vox upgrade`** from an existing install.

### GD2-0590 — `benign` (`d4aa2f696` | `docs/src/architecture/2026-05-08-llm-misleading-content-cleanup-plan.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `b3794687b624388ef5d7ba4cfdbbb1b55e8091854d6d34a69352dcdd6e84c1a2`
- **Stale line:** ```pwsh
- **Fixed line:** ```powershell

### GD2-0664 — `drift` (`4a7930044` | `docs/src/architecture/mesh-phase5-public-internet-plan-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `df945e80f448df4312c7870c1d49d164b45be1eaad5efbb974868886196b31f5`
- **Stale line:** - `crates/vox-secrets/src/spec.rs` — add `VoxMeshAuthScheme` (`"ed25519-envelope"` / `"jwt-hs256"` / `"both"`), `VoxMeshSpotCheckProb`, `VoxMeshGithubAttestationGistUrl`, `VoxMeshPairingX25519PrivPath`.
- **Fixed line:** - `crates/vox-secrets/src/spec/` — add `VoxMeshAuthScheme` (`"ed25519-envelope"` / `"jwt-hs256"` / `"both"`), `VoxMeshSpotCheckProb`, `VoxMeshGithubAttestationGistUrl`, `VoxMeshPairingX25519PrivPath`.

### GD2-0671 — `drift` (`4a7930044` | `docs/src/architecture/mesh-phase5-public-internet-plan-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `bd13cafb444f0c19ac09a2c21e8e41c88e00a9cc55dff4a00c41d3baa386f95d`
- **Stale line:** - Modify: `crates/vox-secrets/src/spec.rs`
- **Fixed line:** - Modify: `crates/vox-secrets/src/spec/`

### GD2-0680 — `drift` (`e9fbce20b` | `docs/src/reference/agent-quick-reference.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `1c78cbc89e436587dc09e87f35240ef8b05ff01b8f6571e27f1ae6408132dade`
- **Stale line:** Never read `std::env::var("SECRET")`; exclusively employ `vox_secrets::resolve_secret(...)` and declare it in `crates/vox-secrets/src/spec.rs`.
- **Fixed line:** Never read `std::env::var("SECRET")`; exclusively employ `vox_secrets::resolve_secret(...)` and declare it in `crates/vox-secrets/src/spec/`.

### GD2-0707 — `drift` (`c0a98de40` | `docs/src/journeys/ai-agents.md`)

- **Verification:** stale_line uses retired Vox decorator `@mcp` (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `d6a6f8ce086d8491a1e53bed48251b35ede8d7db624ef2979258c3ef6024e48b`
- **Stale line:** - **Limitation ids:** [L-001](../../../contracts/journeys/limitations.v1.yaml) (docs may oversell partial `@mcp` surfaces), [L-023](../../../contracts/journeys/limitations.v1.yaml) (MCP tool registry parity is ongoing maintenance).
- **Fixed line:** - **Limitation ids:** [L-001](../../../contracts/journeys/limitations.v1.yaml) (docs may oversell partial MCP surfaces), [L-023](../../../contracts/journeys/limitations.v1.yaml) (MCP tool registry parity is ongoing maintenance).

### GD2-0757 — `drift` (`a962268d2` | `docs/src/how-to/how-to-database.md`)

- **Verification:** stale_line uses retired Vox decorator `@endpoint` (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `2eb95051ce989c28eec62b93bcd8b6d2e395fc94c1c16a28e2b0d10c0f09dfaa`
- **Stale line:** Every function marked with `@endpoint(kind: mutation)` is automatically wrapped in a database transaction. If the function returns an `Error` or panics, the transaction is rolled back.
- **Fixed line:** Every function declared with `mutation` is automatically wrapped in a database transaction. If the function returns an `Error` or panics, the transaction is rolled back.

### GD2-0784 — `drift` (`842c03ea4` | `docs/src/architecture/agentic-version-control-automation-research-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `56e663a213f2a9c10ef29f5df2d9e749262ec9c862325c03b7ba910109f234e6`
- **Stale line:** - CLI worktree plumbing for code-review chunk PRs ([`crates/vox-cli/src/commands/review/coderabbit/github/reviews/worktree.rs`](../../../crates/vox-cli/src/commands/review/coderabbit/github/reviews/worktree.rs)).
- **Fixed line:** - CLI worktree plumbing for code-review chunk PRs ([`crates/vox-cli-review/src/coderabbit/github/reviews/worktree.rs`](../../../crates/vox-cli-review/src/coderabbit/github/reviews/worktree.rs)).

### GD2-0842 — `drift` (`b670b4a62` | `docs/src/adr/027-dual-track-ui-surfaces.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `c1158ec69fc3434e51b32973f47694fd6c4aefe0b6b4adc3085ef02f654aeea6`
- **Stale line:** - `crates/vox-codegen/src/codegen_ts/reactive.rs` and `codegen_ts/island_emit.rs`
- **Fixed line:** - `crates/vox-codegen-ts/src/reactive/mod.rs` and `codegen_ts/island_emit.rs`

### GD2-0857 — `drift` (`b670b4a62` | `docs/src/architecture/boilerplate-reduction-gap-analysis-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `3adaa3038e7c8db634b2112c31b808a5a8172a91804339e769e6e7e6b3eda14d`
- **Stale line:** - `crates/vox-codegen/src/codegen_ts/form_emit.rs` — current React emit, the model for the additions.
- **Fixed line:** - `crates/vox-codegen-ts/src/form_emit.rs` — current React emit, the model for the additions.

### GD2-0900 — `drift` (`b670b4a62` | `docs/src/architecture/planning-meta/03-weighted-deep-planning-manual.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `6f43d31ca6489582e9070f938facc9bd27d4d3cb911a0c39280523234c672f38`
- **Stale line:** - `crates/vox-codegen/src/codegen_ts/emitter.rs` (`VOX_WEBIR_VALIDATE` gate behavior),
- **Fixed line:** - `crates/vox-codegen-ts/src/emitter.rs` (`VOX_WEBIR_VALIDATE` gate behavior),

### GD2-0902 — `drift` (`b670b4a62` | `docs/src/architecture/rust-warning-audit-backlog-2026.md`)

- **Verification:** stale_line references missing crate path(s): vox-codegen/src/codegen_ts/mod.rs (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `5eedeacbabf18216151bfacca73c06e0fd875c08ff1d3efb6a60a0c55b326d7c`
- **Stale line:** | `vox-codegen/src/codegen_ts/mod.rs` | `clippy::collapsible_if` | Same. |
- **Fixed line:** | `vox-codegen-ts/src/mod.rs` | `clippy::collapsible_if` | Same. |

### GD2-0943 — `drift` (`b670b4a62` | `docs/src/architecture/vox-gui-native-roadmap-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `3497f29d729e7d2443f9ca990ac2deee690d5c3dfdd9740366421f735e026779`
- **Stale line:** - `crates/vox-codegen/src/codegen_ts/state_machine_emit.rs` — emit a
- **Fixed line:** - `crates/vox-codegen-ts/src/state_machine_emit.rs` — emit a

### GD2-0953 — `drift` (`b670b4a62` | `docs/src/architecture/webir-hir-split-brain-inventory-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `db78ea25f2846e9324e382ad14db568170a1325b12313427ab2337de093772ff`
- **Stale line:** - **Files:** [`crates/vox-codegen/src/codegen_ts/reactive.rs`](../../../crates/vox-codegen/src/codegen_ts/reactive.rs), [`crates/vox-codegen/src/web_ir/emit_tsx.rs`](../../../crates/vox-codegen/src/web_ir/emit_tsx.rs), [`crates/vox-codegen/src/codegen_ts/hir_emit/mod.rs`](../../../crates/vox-codegen/src/codegen_ts/hir_emit/mod.rs).
- **Fixed line:** - **Files:** [`crates/vox-codegen-ts/src/reactive/mod.rs`](../../../crates/vox-codegen-ts/src/reactive/mod.rs), [`crates/vox-codegen/src/web_ir/emit_tsx.rs`](../../../crates/vox-codegen/src/web_ir/emit_tsx.rs), [`crates/vox-codegen-ts/src/hir_emit/mod.rs`](../../../crates/vox-codegen-ts/src/hir_emit/mod.rs).

### GD2-0994 — `drift` (`5a9ed7495` | `docs/src/architecture/burn-necessity-audit-2026-05-08.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `bda9956487f18e1dbb2aa95ef66cb25d7c0d3e495c7126412b497d2f917e05a0`
- **Stale line:** | `crates/vox-mens/src/commands/mens/merge_weights.rs` | Merge Burn LoRA checkpoints into a Burn `VoxTransformer` | ~120 |
- **Fixed line:** | `vox-mens (removed) src/commands/mens/merge_weights.rs` | Merge Burn LoRA checkpoints into a Burn `VoxTransformer` | ~120 |

### GD2-1018 — `drift` (`5463bc16c` | `docs/src/architecture/mesh-phase1-language-spine-plan-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `0892d17515076ebcd521b5dc2041de00c75fcdfef58343cdf725ce1cfe43e13d`
- **Stale line:** - `crates/vox-compiler/src/ast/decl/fundecl.rs` — add `is_remote: bool`, `with_id: Option<HirExpr>`.
- **Fixed line:** - `crates/vox-ast/src/decl/fundecl.rs` — add `is_remote: bool`, `with_id: Option<HirExpr>`.

### GD2-1032 — `drift` (`5463bc16c` | `docs/src/architecture/vox-gui-scientia-coverage-audit-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `e41a15d1442ac0f3367ed801f39cf11cb5921f37f557fc9c0ca2b7b30b20a2ad`
- **Stale line:** **Pipeline A — deep-research runtime** (`crates/vox-dei-shim/src/research/orchestrator/pipeline.rs`). The GUI
- **Fixed line:** **Pipeline A — deep-research runtime** (`crates/vox-research-shim/src/research/orchestrator/pipeline.rs`). The GUI

### GD2-1108 — `drift` (`12d81b630` | `docs/src/architecture/tauri-convergence-migration-plan-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `b847bbbfffa9fd7490202f92888e6fad2cbbf6c1faa02876ac1c12ac7b8fa4e0`
- **Stale line:** 4. **Sherpa split:** Codegen + [`vox-tauri-sherpa`](../../../crates/vox-tauri-sherpa/) own Rust registration, ACL, and TS invoke surface; Kotlin/Swift on-device backends are separate port tasks until wired into the `transcribe` command.
- **Fixed line:** 4. **Sherpa split:** Codegen + [`vox-tauri-stt`](../../../crates/vox-tauri-stt/) own Rust registration, ACL, and TS invoke surface; Kotlin/Swift on-device backends are separate port tasks until wired into the `transcribe` command.

### GD2-1120 — `drift` (`12d81b630` | `docs/src/architecture/tauri-convergence-migration-plan-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `2c09cfe95f52c35efef6ee7f0ccbaff9747a3cacf27930d4c1f200abf3167c86`
- **Stale line:** - `crates/vox-tauri-sherpa/src/lib.rs`
- **Fixed line:** - `crates/vox-tauri-stt/src/lib.rs`

### GD2-1161 — `drift` (`3456cc901` | `docs/src/architecture/autonomous-orchestration-policy-research-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `08fce702100c8f14ce4b22733134a0301bb38e6763105f029ab8d15e4afbdd7f`
- **Stale line:** Each layer combines rule-based (deterministic, fast) and ML-based (catches paraphrased attacks). Vox's `vox-clavis` already enforces secret-egress prevention; the missing piece is **input PII detection** that *informs the routing decision* (not just blocks it).
- **Fixed line:** Each layer combines rule-based (deterministic, fast) and ML-based (catches paraphrased attacks). Vox's `vox-secrets` already enforces secret-egress prevention; the missing piece is **input PII detection** that *informs the routing decision* (not just blocks it).

### GD2-1183 — `drift` (`3456cc901` | `docs/src/architecture/data-storage-migration-backlog-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `d984faa647e97af31610fed077aa174b705051de50a96d8a6c0b5b3c2b09617f`
- **Stale line:** - **Ludus**: owners of `vox-ludus`.
- **Fixed line:** - **Ludus**: owners of `vox-gamify`.

### GD2-1201 — `drift` (`3456cc901` | `docs/src/architecture/durability-runtime-audit-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `c5d2bef0d81ca7eaff9b423407f70086af9addc9af70055fda1b0ac680d72aec`
- **Stale line:** | `crates/vox-runtime/src/scheduler.rs` | Actor mailbox (partial); no cron loop |
- **Fixed line:** | `crates/vox-actor-runtime/src/scheduler.rs` | Actor mailbox (partial); no cron loop |

### GD2-1231 — `drift` (`3456cc901` | `docs/src/architecture/plugin-system-redesign-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `7ece89a7d1316bf5a36bd5192d6735aaa83a28976bc9ddfabb66e84ac9e91f14`
- **Stale line:** 1. `vox-populi`, `vox-tensor`, `vox-mens` (if still present), and any other identified crate: `default = []`.
- **Fixed line:** 1. `vox-populi`, `vox-tensor`, `vox-ml-cli` (if still present), and any other identified crate: `default = []`.

### GD2-1256 — `drift` (`3456cc901` | `docs/src/ci/crate-hardening-matrix.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `31b5de39362ac83e7a3e09553f8d8384ec3a90ca69c63d3ff473e2a12a819ab1`
- **Stale line:** | `vox-pm` | default | unit + `schema::migration_chain_tests` + `schema::manifest::tests` | same | Arca **manifest** (`SCHEMA_FRAGMENTS` → baseline V1); `execute_batch` only |
- **Fixed line:** | `vox-package` | default | unit + `schema::migration_chain_tests` + `schema::manifest::tests` | same | Arca **manifest** (`SCHEMA_FRAGMENTS` → baseline V1); `execute_batch` only |

### GD2-1268 — `drift` (`3456cc901` | `docs/src/explanation/zig-inspired-deployment.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `86f652e296fb9c20c98125617fbd549e6c1c65e5dc79ebf0b2c7e57dd237679c`
- **Stale line:** | `vox-pm` | `ArtifactCache` (content-addressed build cache), `VoxManifest`/`DeploySection` |
- **Fixed line:** | `vox-package` | `ArtifactCache` (content-addressed build cache), `VoxManifest`/`DeploySection` |

### GD2-1281 — `drift` (`3456cc901` | `docs/src/how-to/how-to-model-routing.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `2825d1e181e090484ace48e4175963b4f6e8d6374630c406eb8d81fcfec64a38`
- **Stale line:** `vox_runtime::inference_env::probe_populi_capabilities(base_url)` (and `PopuliClient::probe_capabilities`) call Ollama-compatible **`/api/tags`** and **`/api/version`**. `gpu_capable` is `Some(true)` only when version JSON (string match) suggests CUDA, ROCm, or Metal; otherwise `None` if unknown.
- **Fixed line:** `vox_actor_runtime::inference_env::probe_populi_capabilities(base_url)` (and `PopuliClient::probe_capabilities`) call Ollama-compatible **`/api/tags`** and **`/api/version`**. `gpu_capable` is `Some(true)` only when version JSON (string match) suggests CUDA, ROCm, or Metal; otherwise `None` if unknown.

### GD2-1283 — `drift` (`3456cc901` | `docs/src/how-to/populi-quickstart.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `a172536bab5f98d79e1abdc7f6c0693551d25ad25df44284e09b5bb2e1a63ad7`
- **Stale line:** - `vox-mens` built with the `populi` feature: `cargo build -p vox-mens --features populi`
- **Fixed line:** - `vox-ml-cli` built with the `populi` feature: `cargo build -p vox-ml-cli --features populi`

### GD2-1304 — `drift` (`3295a3bee` | `docs/src/adr/012-internal-web-ir-strategy.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `3eba8b3c96a0a8a74540cac5c27267a3191159f7d225b77aab2c9267bd3fc6de`
- **Stale line:** - `crates/vox-compiler/src/web_ir/emit_tsx.rs`
- **Fixed line:** - `crates/vox-codegen/src/web_ir/emit_tsx.rs`

### GD2-1354 — `drift` (`3295a3bee` | `docs/src/architecture/mesh-dashboard-and-distributed-compute-research-2026.md`)

- **Verification:** stale_line contains missing/retired mention(s): vox vcs conflicts list (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `da81a7ed572a939134df247b3b67847caefcde7c3ce91049ede78ff08200f2fc`
- **Stale line:** 4. **Manual escalation.** `vox vcs conflicts list` materializes navigable artifact (spec Phase 2); human ack required for path-policy class (e.g., [`vox-secrets/src/spec.rs`](../../../crates/vox-secrets/src/spec.rs)).
- **Fixed line:** 4. **Manual escalation.** `vox vcs conflicts list` materializes navigable artifact (spec Phase 2); human ack required for path-policy class (e.g., [`vox-secrets/src/spec/mod.rs`](../../../crates/vox-secrets/src/spec/mod.rs)).

### GD2-1385 — `drift` (`3295a3bee` | `docs/src/architecture/shiki-mdbook-doc-platform-research-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `149e3b7e7af21079b104a3e591f82bc98c030afb81835e438c143730e3ba2579`
- **Stale line:** - **Current highlight.js grammar:** [`docs/theme/highlight-vox.js`](../../theme/highlight-vox.js) — the drift-prone file to be eliminated.
- **Fixed line:** - **Current highlight.js grammar:** Legacy mdBook `highlight-vox.js` — retired with the Astro migration.

### GD2-1432 — `drift` (`3295a3bee` | `docs/src/architecture/vox-gui-native-roadmap-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `0b604ffd406c12f0b908e4035d7d2466df06f00ded9a94a2760806e7a02ce105`
- **Stale line:** - `crates/vox-compiler/src/web_ir/validate_overlay.rs` — DAG +
- **Fixed line:** - `crates/vox-codegen/src/web_ir/validate_overlay.rs` — DAG +

### GD2-1482 — `benign` (`3295a3bee` | `docs/src/reference/cli.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `6713eafcdbe8343b78da62df77aace4baa2dbde5a2d2732563951d8f1a844afb`
- **Stale line:** ## `vox-compilerd` RPC (not CLI variants)
- **Fixed line:** ### `vox-compilerd` RPC (not CLI variants)

### GD2-1507 — `drift` (`3295a3bee` | `docs/src/reference/external-repositories.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `45313d7475243355d2ea8cd7fbf4b34b56bc1b130196f82c78f5bdddd1e2f9f8`
- **Stale line:** - ADR 004 (`docs/src/adr/004-codex-arca-turso.md`) — Codex env and Turso.
- **Fixed line:** - ADR 004 (`docs/src/adr/004-codex-arca-turso-ssot.md`) — Codex env and Turso.

### GD2-1514 — `drift` (`3295a3bee` | `docs/src/reference/mens-measurement-gap-analysis.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `31415736ba9c0771c6af206127bb094bc24c7341b319d0ba1601bbc1999b0751`
- **Stale line:** - [`crates/vox-cli/src/commands/ai/generate.rs`](../../../crates/vox-cli/src/commands/ai/generate.rs)
- **Fixed line:** - [`crates/vox-cli/src/commands/generate.rs`](../../../crates/vox-cli/src/commands/generate.rs)

### GD2-1528 — `drift` (`3295a3bee` | `docs/src/reference/populi-coordination.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `2a15c2517991660526d5ba7c5fa7dec4e6e979b46f252f58b26c2b5a54eb57fd`
- **Stale line:** - `docs/src/adr/004-codex-arca-turso.md` — Turso naming conventions
- **Fixed line:** - `docs/src/adr/004-codex-arca-turso-ssot.md` — Turso naming conventions

### GD2-1558 — `drift` (`1fc31fec5` | `docs/src/architecture/telemetry-trust-ssot.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=false`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `8eb4c23e26b9c8b3bd263b81787b881c784fbe916d6d80c84e3990b6eeaa3e54`
- **Stale line:** 2. **Local-First Analysis**: The primary consumer of `vox` telemetry is the local `vox-dei` orchestrator.
- **Fixed line:** 2. **Local-First Analysis**: The primary consumer of `vox` telemetry is the local **`vox-orchestrator`** stack (CLI + optional `vox-orchestrator-d`).

### GD2-1582 — `drift` (`1fc31fec5` | `docs/src/explanation/expl-ai-orchestration.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `087172cb71b0edf3aacf038ecb0f96827f5b3894bcba996bb5f7aa30fd02db74`
- **Stale line:** The **Distributed Execution Intelligence (DEI)** orchestrator (sometimes referred to as `vox-dei`) is the runtime engine that manages these agents and tools.
- **Fixed line:** The **Distributed Execution Intelligence (DEI)** orchestrator (historically confused with older crate naming; canonical crate is `vox-orchestrator`) is the runtime engine that manages these agents and tools.

### GD2-1602 — `drift` (`a5296b7ac` | `docs/src/architecture/mesh-phase6-grand-network-plan-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=false`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `5049fab66a981c7a6eb05fa9cc956a2654a297d8a3576d994b795a1eadc65252`
- **Stale line:** - **Auto-generated file discipline.** No edits to `SUMMARY.md`, `architecture-index.md`, `research-index.md`, or `feed.xml`. The howto in `docs/src/howto/grand-network-quickstart.md` is a hand-authored content file that the indexer will pick up on the next regeneration.
- **Fixed line:** - **Auto-generated file discipline.** No edits to `SUMMARY.md`, `architecture-index.md`, `research-index.md`, or `feed.xml`. The howto in `docs/src/how-to/grand-network-quickstart.md` is a hand-authored content file that the indexer will pick up on the next regeneration.

### GD2-1631 — `drift` (`c2c1b9f2c` | `docs/src/architecture/data-storage-migration-backlog-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `73085f2343961c0d0d899049df5dc98365ed7193492de6b85002c1c734608894`
- **Stale line:** 4. Extend existing `vox ci clavis-parity` to cross-check in the reverse direction: every `SecretId` that carries the `llm` tag has exactly one referencing entry in `providers.v1.yaml`.
- **Fixed line:** 4. Extend existing `vox ci secrets-parity` to cross-check in the reverse direction: every `SecretId` that carries the `llm` tag has exactly one referencing entry in `providers.v1.yaml`.

### GD2-1645 — `drift` (`c2c1b9f2c` | `docs/src/architecture/ludus-identity-github-integration-research-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `7953a295a57d52be736a64d47a5dcb07618aca4990bb9b02f3079bb40faa3412`
- **Stale line:** `vox-clavis` (`spec/ids.rs`) has `VoxDbUrl` and `VoxDbToken` secrets — these suggest Turso/libsql remote sync capability exists in `vox-db`, but it is **not plumbed into the gamification write paths yet**.
- **Fixed line:** `vox-secrets` (`spec/ids.rs`) has `VoxDbUrl` and `VoxDbToken` secrets — these suggest Turso/libsql remote sync capability exists in `vox-db`, but it is **not plumbed into the gamification write paths yet**.

### GD2-1701 — `drift` (`c2c1b9f2c` | `docs/src/architecture/scientia-mesh-integration-research-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `eee65250ac0c9d86a034df5020629b9879a50184e7e6c9610a1760a72c67154b`
- **Stale line:** | Secrets | `vox-clavis` | `resolve_secret(SecretId::*)` — Vault / Infisical / env |
- **Fixed line:** | Secrets | `vox-secrets` | `resolve_secret(SecretId::*)` — Vault / Infisical / env |

### GD2-1787 — `drift` (`c2c1b9f2c` | `docs/src/reference/populi.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `6d5437fda32c40374becc62545ebae2d65ff194f6a9cee031cc06ddb7c976ceb`
- **Stale line:** 1. Edit [`docs/src/reference/populi.md`](populi.md) and [`docs/src/reference/clavis-ssot.md`](clavis-ssot.md) first (contract SSOT).
- **Fixed line:** 1. Edit [`docs/src/reference/populi.md`](populi.md) and [`docs/src/reference/secrets-ssot.md`](secrets-ssot.md) first (contract SSOT).

### GD2-1869 — `drift` (`ce22efcf0` | `docs/src/architecture/classification-ssot-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `0a96489c4d36c4f74548c22be8874d2e54851875adf86dc1683c466e3526476b`
- **Stale line:** | **Security/Secrets**| `vox-clavis` | Secret management, API key resolution. |
- **Fixed line:** | **Security/Secrets**| `vox-secrets` | Secret management, API key resolution. |

### GD2-1879 — `drift` (`ce22efcf0` | `docs/src/architecture/data-storage-ssot-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `9f831146286e26ff2f22d263c73f99e594f7d8e925c132b427b64d149ad60341`
- **Stale line:** - **Secret plane** (`vox-clavis`, Infisical / Vault / cloudless vault). Not a Vox-owned persistence tier; Clavis mediates access.
- **Fixed line:** - **Secret plane** (`vox-secrets`, Infisical / Vault / cloudless vault). Not a Vox-owned persistence tier; vox-secrets mediates access.

### GD2-1900 — `drift` (`ce22efcf0` | `docs/src/architecture/model-orchestration-ssot-audit-2026.md`)

- **Verification:** stale_line uses retired CLI surface `vox-clavis` (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `1fe8762b2965375ec5989cffa84fc2795869d412955cef5168bd547743d37914`
- **Stale line:** - Add **`vox-clavis sync`** with X25519-sealed-box pairing so secrets installed on one mesh node propagate to a user's other nodes without re-entry.
- **Fixed line:** - Add **`vox secrets sync`** with X25519-sealed-box pairing so secrets installed on one mesh node propagate to a user's other nodes without re-entry.

### GD2-1909 — `drift` (`ce22efcf0` | `docs/src/architecture/model-orchestration-ssot-audit-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `2fb71e5656e42bce6114b25ffd3dabd3a78b601ac0ec15647d9d7ac0c4f25c02`
- **Stale line:** - *Operation.* Decide: if secret, add `SecretId::TogetherFinetuneModel` to `crates/vox-clavis/src/spec/registry/llm.rs` and migrate. If it is non-secret model name, add to `OPERATOR_TUNING_ENVS` in `crates/vox-clavis/src/lib.rs` (line ~59).
- **Fixed line:** - *Operation.* Decide: if secret, add `SecretId::TogetherFinetuneModel` to `crates/vox-secrets/src/spec/registry/llm.rs` and migrate. If it is non-secret model name, add to `OPERATOR_TUNING_ENVS` in `crates/vox-secrets/src/lib.rs` (line ~59).

### GD2-2006 — `drift` (`ce22efcf0` | `docs/src/reference/cli.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `82a7ec35c815f4b5514ceaa970e2b367cb290fc4a9579c8a4b75b6b63f560054`
- **Stale line:** Sign in for **VoxDB / Turso** cloud sync: writes URL + token to the OS keyring (`vox-clavis-env` / `turso-url`, `turso-token`) and optional `account_id` + `clavis_backend` to `~/.vox/login.toml`. Same implementation as `vox auth connect`, `vox auth login`, and `vox clavis login`.
- **Fixed line:** Sign in for **VoxDB / Turso** cloud sync: writes URL + token to the OS keyring (`vox-secrets-env` / `turso-url`, `turso-token`) and optional `account_id` + `secrets_backend` to `~/.vox/login.toml`. Same implementation as `vox auth connect`, `vox auth login`, and `vox secrets login`.

### GD2-2085 — `drift` (`ce22efcf0` | `docs/src/reference/tavily-integration-ssot.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `bb8977d6e6aa0b13d2fb9b833a23d2cf3066ff79bbe93c3af68694cc701b3181`
- **Stale line:** 4. Update this doc at `docs/src/reference/clavis-ssot.md`
- **Fixed line:** 4. Update this doc at `docs/src/reference/secrets-ssot.md`

### GD2-2112 — `drift` (`0d3162192` | `docs/src/architecture/ludus-adjudication-implementation-plan-2026.md`)

- **Verification:** stale_line flagged by resolver; fixed_line clean (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=true`, `fixed_flagged=false`)
- **`case_sha256`:** `73b65ae0dd55dbd370853627b7e91f7046fe4d904b95a98a26e04a4af78253d9`
- **Stale line:** - [x] MODIFY `crates/vox-ludus/src/db/mod.rs`:
- **Fixed line:** - [x] MODIFY `crates/vox-gamify/src/db/mod.rs`:

### GD2-2214 — `drift` (`0a34fbb1a` | `docs/src/tutorials/tut-ui-integration.md`)

- **Verification:** stale_line uses retired Vox decorator `@island` (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `684f4867620eeeeb37b7a088757d4e4d94de94002b55fd78d237a7a9b49fab3f`
- **Stale line:** Vox interactive UI components are defined with the `@island` decorator. They look and feel like React components but are compiled and hydrated for maximum performance.
- **Fixed line:** Vox UI components are declared with the `component` keyword. The body holds state, derived values, effects, and a `view:` expression that produces the rendered tree.

### GD2-2268 — `drift` (`a9874490c` | `docs/src/journeys/fullstack-data.md`)

- **Verification:** stale_line contains broken relative link(s): ../architecture/vox-web-stack-ssot.md (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `210c40fbc1584f2db3a9250493a3667defb790f00a146089fe9f3e5be319c373`
- **Stale line:** - **[Explanation: Vox Web Architecture and TypeScript Interop](../architecture/vox-web-stack-ssot.md)**: SSOT explaining the compilation boundaries between Vox AST and `.tsx` file emission.
- **Fixed line:** - **[Explanation: Vox Web Architecture and TypeScript Interop](../reference/vox-web-stack.md)**: SSOT explaining the compilation boundaries between Vox AST and `.tsx` file emission.

### GD2-2516 — `benign` (`0c694a8b1` | `docs/src/contributors/vox-deep-research-primer.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `b6c9196c62d29338f6df2cfbbf3925ce70913d20bfd48cbbf00d72c2a7d064e0`
- **Stale line:** - Published QLoRA adapters: Qwen3 0.6B, 1.7B, and 4B under `brbrainerd/vox-mens-*`.
- **Fixed line:** - Published QLoRA adapters: Qwen3 0.6B, 1.7B, and 4B under `vox-foundation/vox-mens-*`.

### GD2-2526 — `benign` (`0c694a8b1` | `docs/src/index.mdx`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=false`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `fc122e05fbffe09dba3c39172772a0ec4e448a6aa68ead78674c0a0a7d6cfefa`
- **Stale line:** | Local model training (`vox mens`) | Prototype | Metal, CUDA and CPU training, with adapters on [Hugging Face](https://huggingface.co/brbrainerd/vox-mens-index). |
- **Fixed line:** | Local model training (`vox mens`) | Prototype | Metal, CUDA and CPU training, with adapters on [Hugging Face](https://huggingface.co/vox-foundation/vox-mens-index). |

### GD2-2536 — `benign` (`0c694a8b1` | `docs/src/reference/mens-models.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `228bb573af894d4088879eb372b9564be95287790449bb14e62590258f0f1519`
- **Stale line:** - **Cloud Inference (Hugging Face Router):** Set `HF_TOKEN` and `HF_CHAT_MODEL` (for example `brbrainerd/vox-mens-qwen3.5-4b:auto`), or resolve a route with `vox_actor_runtime::inference_env::resolve_huggingface_router`.
- **Fixed line:** - **Cloud Inference (Hugging Face Router):** Set `HF_TOKEN` and `HF_CHAT_MODEL` (for example `vox-foundation/vox-mens-qwen3.5-4b:auto`), or resolve a route with `vox_actor_runtime::inference_env::resolve_huggingface_router`.

### GD2-2546 — `benign` (`77347841b` | `docs/src/architecture/docs-system-ssot.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `28b1cb9e08d83ee9e2fd8b5a37ddd6ecdc2bc8340faab7da3afa17d2ae040c9a`
- **Stale line:** | `architecture/subsystems/*.generated.md` & polyglot `docs/wiki/*.md` | `vox ci wiki-sync` (`--polyglot`, `--heal`) | `docs/src/architecture/layers.toml` + `Cargo.toml` (or polyglot source/manifests) |
- **Fixed line:** | `architecture/subsystems/*.generated.md` & polyglot pages in the repo docs root (`docs/src/openwiki/` on Vox) | `vox ci wiki-sync` (`--polyglot`, `--heal`) | `docs/src/architecture/layers.toml` + `Cargo.toml` (or polyglot source/manifests) |

### GD2-2556 — `benign` (`77347841b` | `docs/src/reference/cli.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `54e366ed0051fb5392b9d3d7d7d27baca9dcac04af2d205d0ecd835c80d48bda`
- **Stale line:** | `toestub-self-apply` | `cargo build -p vox-code-audit --release` then full-repo `toestub` scan (replaces `scripts/toestub_self_apply.*`) |
- **Fixed line:** | `toestub-self-apply` | `cargo build -p vox-code-audit --release` then full-repo code-audit scan |

### GD2-2566 — `benign` (`77347841b` | `docs/src/tutorials/tut-deep-research-and-scientia.mdx`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `8ee056a59a5c236a1bebef0216d78ca6bc1230511f2b43709759df7d50e997b3`
- **Stale line:** | **`Index Now` (`Repo-Local KB`)** | `docs/wiki/` in the active repo | Yes — instant BM25 + HNSW + Graphify recall | Verified architecture notes, benchmark takeaways, repo decisions |
- **Fixed line:** | **`Index Now` (`Repo-Local KB`)** | the active repo's docs root (`docs/src/` on Vox) | Yes — instant BM25 + HNSW + Graphify recall | Verified architecture notes, benchmark takeaways, repo decisions |

### GD2-2576 — `benign` (`77347841b` | `docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `ffdd75acd9318ab3ca50edb99247f1cb3c49261327aebd4e40fbad2f9de1c73e`
- **Stale line:** | **Layer 3: Repo-Local Wiki** | `docs/wiki/` + `.vox/cache/` (or `--read-only` `~/.vox/repos/<id>/`) | Tracked Markdown + gitignored shards | Repo OpenWiki 5-layer hubs, local architecture decisions, symbol citations |
- **Fixed line:** | **Layer 3: Repo-Local Wiki** | the repo's docs root (`docs/src/` on Vox, else `docs/wiki/` if present, else `docs/`) + `.vox/cache/` (or `--read-only` `~/.vox/repos/<id>/`) | Tracked Markdown + gitignored shards | Repo OpenWiki 5-layer hubs, local architecture decisions, symbol citations |

### GD2-2586 — `benign` (`19d94c2ee` | `docs/src/tutorials/tut-fullstack-walkthrough.mdx`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `382cb6319400944db73b59c0cec7c107ecda52dc916ade54294a98fe4413af3e`
- **Stale line:** Run Prior-Art Preflight, steer `+1 Wave Refinement`, and stage `arXiv.org` bundles in [Deep Research, Preflight &amp; Scientia Publication](tut-deep-research-and-scientia.mdx).
- **Fixed line:** Run Prior-Art Preflight, steer waves, and stage `arXiv.org` bundles in [Deep Research &amp; Scientia](tut-deep-research-and-scientia.mdx).

### GD2-2606 — `benign` (`c2edb14ae` | `docs/src/architecture/where-things-live.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `47ae4bb9ef523bcc53318f4b929d7d2163417ac84772c0c246e8ec1dde281755`
- **Stale line:** | [`vox-graph-reader`](../../../crates/vox-graph-reader/) | Vox Graph structural reader: BFS traversal, shortest path, god-nodes ranking, and cross-manifest diff. |
- **Fixed line:** | [`vox-graph-reader`](../../../crates/vox-graph-reader/) | Polyglot Graphify structural reader & AST/Markdown/SQL/API extractor (`polyglot`, `polyglot_edges`), Code ↔ Doc ↔ Decision cross-edges, BFS/shortest-path, god-nodes ranking, and Personalized PageRank (`personalized_pagerank`). |

### GD2-2616 — `benign` (`c2edb14ae` | `docs/src/architecture/where-things-live.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `ebe696ca99de725786598d39f532220d1fa27d8708d5e571566b73859387c3ce`
- **Stale line:** | [`vox-repository`](../../../crates/vox-repository/) | Repository discovery, stable identity, layout probes, and agent scope helpers for external and internal Vox workspaces. |
- **Fixed line:** | [`vox-repository`](../../../crates/vox-repository/) | Repository discovery, Two-Tier Hybrid onboarding (`onboard_repository_harness`), `.vox/repositories.yaml` multi-repo catalog, zero-footprint `--read-only` cache layout, and cross-repo read/query helpers. |

### GD2-2626 — `benign` (`c2edb14ae` | `docs/src/architecture/where-things-live.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `18302dc0df64843b35c0cd625b4a84fbd1765f3ce2695da591779179e8f9fb18`
- **Stale line:** | [`vox-db`](../../../crates/vox-db/) | Codex / VoxDb facade: schema migrations, store ops, Turso/libSQL access for the Vox workspace. |
- **Fixed line:** | [`vox-db`](../../../crates/vox-db/) | Codex / VoxDb facade: schema migrations, partitioned `(repository_id, corpus_tier)` KB/search store ops, `kb_heal_proposals` staging, Turso/libSQL access for the Vox workspace. |

### GD2-2636 — `benign` (`0ebdbd782` | `docs/src/architecture/agentic-vcs-automation-impl-plan-phase3-2026.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `4f9971050f5e9614cd573ebc86c6cf717e61064f2242ee37ba1e33a39a463b61`
- **Stale line:** **Tech stack:** `axum` 0.8 (already a dep), `askama` for templates if not already present, `tokio::sync::broadcast` for the telemetry channel, `tracing-subscriber` 0.3 (likely already used somewhere — check), no new client-side framework — HTMX over the existing dashboard's HTML surface.
- **Fixed line:** **Tech stack:** `axum` 0.8 (already a dep), `askama` for templates if not already present, `tokio::sync::broadcast` for the telemetry channel, `tracing-subscriber` 0.3 (likely already used somewhere — check), WebSocket streams over the existing dashboard's React surface.

### GD2-2646 — `benign` (`e9c70f945` | `docs/src/architecture/graphify-duplicate-corpus-bytes-findings-2026.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `583f5c76a2fc76f44f380e10e752d2412205b0ae8e7db78e95169e66aa0fc37d`
- **Stale line:** `/Users/brbrainerd/dev/vox/.vox/cache/graphify/` on 2026-09-04:
- **Fixed line:** `.vox/cache/graphify/` on 2026-09-04:

### GD2-2666 — `benign` (`e9c70f945` | `docs/src/architecture/mesh-phase0-foundations-plan-2026.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `7e87ab70ee026b68378b2b771bde6d97530b1bb4983c697e8ce176bdf36596f1`
- **Stale line:** **Working directory.** Worktree at `C:\Users\Owner\vox\.claude\worktrees\zealous-ardinghelli-b01e11`. All paths in this plan are relative to the repo root.
- **Fixed line:** **Working directory.** Worktree at `.claude/worktrees/zealous-ardinghelli-b01e11`. All paths in this plan are relative to the repo root.

### GD2-2676 — `benign` (`e9c70f945` | `docs/src/architecture/mesh-phase1-language-spine-plan-2026.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `cd58d1b480f010e9393311e8b8583553bcba3384ac6f8e35c4511dcf2b26fdea`
- **Stale line:** **Working directory.** Worktree at `C:\Users\Owner\vox\.claude\worktrees\zealous-ardinghelli-b01e11`. All paths below are relative to this worktree.
- **Fixed line:** **Working directory.** Worktree at `.claude/worktrees/zealous-ardinghelli-b01e11`. All paths below are relative to this worktree.

### GD2-2686 — `benign` (`e9c70f945` | `docs/src/architecture/monorepo-to-multirepo-flywheel-ssot-2026.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `9b3ad4a4926de213e207092f205a27cbb2ac0d2bbe0c4e6de8330b7b5546ea31`
- **Stale line:** ## 1. Four-Repository Physical Topology (`~/dev`)
- **Fixed line:** ## 1. Hybrid Four-Repository Federation Topology (`.vox/repositories.yaml`)

### GD2-2696 — `benign` (`e9c70f945` | `docs/src/architecture/populi-mesh-probe-correctness-plan-2026.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `c15837c31ddd08efcaca4d40d295e83c178005e8a1caab555741446320c263fd`
- **Stale line:** **Working directory.** Worktree at `C:\Users\Owner\vox\.claude\worktrees\brave-tharp-b57e7b`. All paths below are relative to this worktree.
- **Fixed line:** **Working directory.** Worktree at `.claude/worktrees/brave-tharp-b57e7b`. All paths below are relative to this worktree.

### GD2-2706 — `benign` (`e9c70f945` | `docs/src/architecture/portfolio-domain-gap-audit-research-2026.md`)

- **Verification:** verified benign editorial edit at HEAD (`doc_exists_at_head=true`, `fixed_line_present_at_head=true`, `stale_flagged=false`, `fixed_flagged=false`)
- **`case_sha256`:** `608896aa659283901b48db965283abf7dec1de9d012b120fae5c19ecfb8726c1`
- **Stale line:** We audited the active repository portfolio under `~/dev` against `/Users/brbrainerd/dev/vox` (`crates/vox-compiler/src/feature_matrix.rs`, `crates/vox-ast/`, `crates/vox-codegen/`, `crates/vox-db/`, `crates/vox-actor-runtime/`, and `.planning/ROADMAP.md` Waves 0–4 / Phases 01–54):
- **Fixed line:** We audited the active repository portfolio under `~/dev` against `.` (`crates/vox-compiler/src/feature_matrix.rs`, `crates/vox-ast/`, `crates/vox-codegen/`, `crates/vox-db/`, `crates/vox-actor-runtime/`, and `.planning/ROADMAP.md` Waves 0–4 / Phases 01–54):

## Section 3: Human Sign-Off Instructions

This packet is read-only: `contracts/reports/docs-freshness/golden-drift-eval-set.v2.json` is not modified until explicit human confirmation.

To attest the Section 2 `CleanVerified` cases, reply with:

- `approved as human:<handle>-<YYYY-MM-DD>`
- Or with exclusions (keeping `>= 50` verified cases): `approved as human:<handle>-<YYYY-MM-DD> excluding GD2-XXXX,GD2-YYYY`
- Or to reject promotion: `rejected: <reason>`

## Human Sign-Off Receipt

- **Reviewer stamp:** `human:brbrainerd-2026-12-25`
- **Authorization:** User explicitly approved all `76` `CleanVerified` pairs as `human:brbrainerd-2026-12-25` and excluded the `13` flagged cases (`GD2-0015`, `GD2-0108`, `GD2-0368`, `GD2-0972`, `GD2-1045`, `GD2-1639`, `GD2-1702`, `GD2-2026`, `GD2-2079`, `GD2-2354`, `GD2-2506`, `GD2-2596`, `GD2-2656`).
- **Attestation command output:**
  `Golden Drift Attestation: selected=76, human_reviewed=76, promotion_eligible=true`
- **Live `--eval-golden-drift` output:**
  `Golden Drift Eval v2: cases=89 (human=76, agent=13, pending=0), scored=89, precision=100.0%, recall=74.6%, fp_rate=0.0%, promotion_eligible=true, technical_thresholds_met=true`
- **Live `--self-heal-plan --dry-run` output:**
  `Self-Heal Bot Ready: open_drafts=0, precision=100.0%, auto_paused=false`
- **Dataset integrity check:** `x-vox-version: 2`, `89` total cases preserved in order, `76` cases stamped with `human:brbrainerd-2026-12-25` + 64-hex `case_sha256` (`267` insertions / `191` deletions in `contracts/reports/docs-freshness/golden-drift-eval-set.v2.json`).
