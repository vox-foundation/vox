//! Which crates read which files outside the workspace crates.
//!
//! [`ROWS`] is that list, and [`check`] compares it with the tree. The check is a stage of
//! `vox ci ssot-drift`, so it runs on every PR, also when no `vox-cli-ci` test is selected.
//!
//! A crate that names a path in its Rust code must be a reader of that path or be excused. An
//! excuse needs a reason in the comment on its row. A listed crate that no longer names the path
//! is not reported: it only runs a few extra tests.
//!
//! What the check cannot see:
//! 1. A path built from a variable, such as `root.join("contracts").join(name)`.
//! 2. Code that walks the whole tree and names no path.
//! 3. A path listed in a data file that a crate then follows (`contracts/index.yaml`).
//! 4. A test that starts `vox`, or calls another crate that reads the file. Such a crate is
//!    selected only as a dependent of the reader.
//! 5. A crate that reads files of another workspace crate. The map holds outside paths only.
//! 6. Readers that are not Rust, such as shell and TypeScript.
//! 7. A real reader that is added later in an excused crate. An excuse counts for the whole
//!    crate, because excuses per file would need hundreds of lines.

use crate::affected::{CRATE_GRAPH_SENTINEL, file_to_crate, is_sentinel};
use crate::affected_cmd::CrateGraph;
use anyhow::{Context, bail};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

/// `(path, crates that read it, crates that name it but do not read it)`.
pub type Row = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

/// A row covers its path and everything below it. The longest matching row wins.
///
/// The `scope` step of `ci.yml` reads these lines as text before `vox` exists: one row per line,
/// written like the others. `ci_workflow_contract` compares its answer with [`row_for`].
#[rustfmt::skip]
pub const ROWS: &[Row] = &[
    (".actrc", &[], &[]),
    (".agents", &["vox-actor-runtime", "vox-build-queue", "vox-cli-ci", "vox-cli-research", "vox-cli-review", "vox-config", "vox-openclaw-runtime", "vox-orchestrator-mcp", "vox-plugin-host"], &[]),
    (".aiexclude", &["vox-cli-ci", "vox-orchestrator-mcp"], &[]),
    (".aiignore", &["vox-cli-ci", "vox-orchestrator-mcp"], &[]),
    (".claude", &["vox-build-queue", "vox-cli-ci", "vox-cli-review", "vox-config", "vox-drift-check", "vox-effort-audit", "vox-ml-cli", "vox-openclaw-runtime", "vox-orchestrator-mcp", "vox-plugin-host"], &[]),
    (".coderabbit.yaml", &[], &[]),
    (".cursor", &["vox-build-queue", "vox-cli", "vox-cli-ci", "vox-cli-review", "vox-config", "vox-gamify", "vox-orchestrator-mcp", "vox-plugin-host"], &[]),
    (".cursorignore", &["vox-cli-ci", "vox-orchestrator-mcp"], &[]),
    (".devcontainer", &[], &[]),
    (".dockerignore", &[], &[]),
    (".editorconfig", &[], &[]),
    (".env.example", &["vox-orchestrator-mcp"], &["vox-gui"]), // a name check
    (".git-blame-ignore-revs", &[], &[]),
    (".gitattributes", &["vox-cli-ci", "vox-graph-reader"], &[]),
    (".github", &["vox-cli", "vox-cli-ci", "vox-cli-research", "vox-cli-review", "vox-doc-inventory", "vox-doc-pipeline"], &[]),
    (".gitignore", &["vox-cli-review", "vox-doc-pipeline", "vox-graph-reader", "vox-integration-tests", "vox-orchestrator", "vox-orchestrator-mcp", "vox-vcs"], &[]),
    (".gitleaks.toml", &[], &[]),
    (".lycheeignore", &["vox-cli"], &[]),
    (".markdownlint.jsonc", &[], &[]),
    (".planning", &[], &["vox-build-queue", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-corpus", "vox-db", "vox-doc-pipeline", "vox-gui", "vox-orchestrator", "vox-orchestrator-mcp", "vox-populi"]), // temp folders and path prefixes; the real folder only with an opt-in variable (corpus), a live ignored test (populi) or a path from the caller (cli-research, orchestrator)
    (".superpowers", &[], &[]),
    (".vox", &["vox-audit", "vox-build-queue", "vox-cli", "vox-cli-ci", "vox-cli-core", "vox-cli-research", "vox-cli-review", "vox-codegen", "vox-compiler", "vox-config", "vox-corpus", "vox-db", "vox-doc-pipeline", "vox-drift-check", "vox-identity", "vox-ml-cli", "vox-orchestrator", "vox-orchestrator-d", "vox-orchestrator-mcp", "vox-orchestrator-types", "vox-plugin-host", "vox-populi", "vox-project-scaffold", "vox-publisher", "vox-repository", "vox-runtime", "vox-scientia", "vox-search", "vox-secrets", "vox-speech", "vox-terminal-core", "vox-workflow-runtime", "voxup"], &["vox-gui", "vox-telemetry-otlp"]), // folders in the home folder or a temp folder
    (".voxignore", &["vox-cli", "vox-cli-ci", "vox-doc-pipeline", "vox-project-scaffold", "vox-repository", "vox-vcs"], &[]),
    (".voxindexingignore", &[], &[]),
    (".vscode", &[], &[]),
    ("AGENTS.md", &["vox-arch-check", "vox-audit", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-cli-review", "vox-compiler", "vox-doc-inventory", "vox-doc-pipeline", "vox-ml-cli", "vox-orchestrator", "vox-orchestrator-mcp", "vox-project-scaffold", "vox-repository", "vox-search", "vox-test-harness"], &[]),
    ("CHANGELOG.md", &["vox-arch-check", "vox-test-harness"], &[]),
    ("CITATION.cff", &["vox-publisher"], &[]),
    ("CLAUDE.md", &["vox-arch-check", "vox-cli", "vox-cli-ci", "vox-doc-pipeline", "vox-search"], &[]),
    ("CNAME", &[], &[]),
    ("CODE_OF_CONDUCT.md", &[], &[]),
    ("CONTRIBUTING.md", &["vox-cli", "vox-cli-ci", "vox-doc-pipeline"], &[]),
    ("Dockerfile", &["vox-audit", "vox-cli", "vox-cli-ci", "vox-integration-tests", "vox-skills"], &[]),
    ("Formula", &[], &[]),
    ("GEMINI.md", &["vox-arch-check", "vox-cli", "vox-cli-ci", "vox-doc-pipeline"], &[]),
    ("LANGUAGE_DESIGN_PRIORITIES.md", &[], &[]),
    ("LICENSE", &["vox-cli-research", "vox-orchestrator-mcp", "vox-plugin-host"], &[]),
    ("NOTICE", &[], &[]),
    ("README.md", &["vox-cli", "vox-cli-ci", "vox-cli-research", "vox-cli-review", "vox-cli-tests", "vox-corpus", "vox-doc-pipeline", "vox-effort-audit", "vox-effort-route", "vox-graph-reader", "vox-integration-tests", "vox-orchestrator-mcp", "vox-populi", "vox-repository", "vox-scientia", "vox-search"], &["vox-codegen", "vox-compiler", "vox-db", "vox-gui", "vox-orchestrator", "vox-orchestrator-types", "vox-publisher"]), // temp folders, database keys and sample file names
    ("RELEASE_NOTES.md", &[], &[]),
    ("SECURITY.md", &[], &[]),
    ("Vox.toml", &["vox-audit", "vox-cli", "vox-cli-core", "vox-cli-research", "vox-cli-review", "vox-compiler", "vox-config", "vox-db", "vox-doc-inventory", "vox-doc-pipeline", "vox-gui", "vox-integration-tests", "vox-orchestrator", "vox-orchestrator-d", "vox-orchestrator-mcp", "vox-package", "vox-package-types", "vox-populi", "vox-project-scaffold", "vox-repository", "vox-secrets"], &[]),
    ("apps", &["vox-audit", "vox-cli", "vox-cli-ci", "vox-cli-review", "vox-config", "vox-corpus", "vox-doc-inventory", "vox-doc-pipeline", "vox-drift-check", "vox-graph-reader", "vox-gui", "vox-integration-tests", "vox-orchestrator"], &[]),
    ("assets", &["vox-cli", "vox-cli-ci", "vox-cli-research", "vox-codegen", "vox-config", "vox-corpus", "vox-doc-pipeline", "vox-openclaw-runtime", "vox-plugin-catalog", "vox-plugin-host", "vox-populi", "vox-rn-codegen", "voxup"], &[]),
    ("biome.json", &[], &[]),
    ("ci", &["vox-build-queue", "vox-cli", "vox-cli-ci", "vox-cli-core", "vox-cli-research", "vox-config", "vox-corpus", "vox-db", "vox-db-types", "vox-doc-pipeline", "vox-effort-audit", "vox-graph-reader", "vox-orchestrator", "vox-plugin-host", "vox-scientia", "vox-secrets", "vox-terminal-core"], &["vox-gui", "vox-telemetry-otlp"]), // a command name, surface label, and rule ids
    ("clients", &["vox-cli", "vox-cli-ci", "vox-cli-tests", "vox-graph-reader"], &[]),
    ("cliff.toml", &[], &[]),
    ("contracts/README.md", &[], &[]),
    ("contracts/accounts", &["vox-repository"], &[]),
    ("contracts/aci", &["vox-orchestrator-mcp"], &[]),
    ("contracts/agentos", &["vox-cli-ci"], &[]),
    ("contracts/benchmarks", &["vox-integration-tests"], &[]),
    ("contracts/budgets", &["vox-cli", "vox-cli-ci"], &[]),
    ("contracts/bundle", &[], &[]),
    ("contracts/capabilities", &["vox-capability-registry", "vox-cli"], &[]),
    ("contracts/capability", &["vox-capability-registry", "vox-cli", "vox-cli-research", "vox-codegen", "vox-orchestrator-mcp"], &[]),
    ("contracts/channels", &["vox-cli-ci"], &[]),
    ("contracts/channels.v1.yaml", &["vox-codegen"], &[]),
    ("contracts/ci", &["vox-arch-check", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-graph-reader", "vox-orchestrator-mcp"], &[]),
    ("contracts/cli", &["vox-capability-registry", "vox-cli", "vox-cli-ci", "vox-cli-core", "vox-cli-research", "vox-doc-pipeline", "vox-ml-cli", "vox-orchestrator-mcp"], &["vox-gui"]), // the running app reads it, but no test does
    ("contracts/code-audit", &["vox-audit", "vox-cli", "vox-cli-ci", "vox-code-audit", "vox-compiler", "vox-config", "vox-rule-pack"], &["vox-gui"]), // a text field in a test
    ("contracts/codex-api.openapi.yaml", &["vox-cli", "vox-cli-ci"], &[]),
    ("contracts/communication", &["vox-orchestrator", "vox-orchestrator-mcp"], &[]),
    ("contracts/config", &["vox-cli", "vox-cli-ci", "vox-cli-research", "vox-doc-pipeline", "vox-test-harness"], &[]),
    ("contracts/crypto", &[], &[]),
    ("contracts/dashboard", &[], &[]),
    ("contracts/db", &["vox-cli", "vox-cli-ci", "vox-cli-research", "vox-db"], &[]),
    ("contracts/dei", &["vox-cli-core"], &[]),
    ("contracts/diagnostics", &[], &[]),
    ("contracts/distribution", &["vox-cli", "vox-cli-ci", "voxup"], &[]),
    ("contracts/documentation", &["vox-cli", "vox-cli-ci", "vox-code-audit", "vox-doc-pipeline", "vox-kb-facets", "vox-orchestrator-mcp", "vox-repository", "vox-search"], &["vox-gui"]), // a sample path in a test
    ("contracts/eval", &["vox-audit", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-codegen", "vox-corpus", "vox-integration-tests", "vox-ml-cli", "vox-orchestrator-mcp", "vox-publisher"], &[]),
    ("contracts/frontend", &["vox-cli", "vox-cli-ci", "vox-codegen"], &[]),
    ("contracts/gamify", &["vox-config", "vox-gamify"], &[]),
    ("contracts/governance", &[], &[]),
    ("contracts/gui", &["vox-cli", "vox-cli-ci", "vox-codegen", "vox-gui", "vox-orchestrator", "vox-orchestrator-mcp", "vox-repository"], &[]),
    ("contracts/hir", &[], &[]),
    ("contracts/index.schema.json", &["vox-cli-ci", "vox-jsonschema-util"], &[]),
    ("contracts/index.yaml", &["vox-cli-ci", "vox-cli-research", "vox-doc-pipeline", "vox-jsonschema-util", "vox-orchestrator"], &[]),
    ("contracts/intelligence", &[], &[]),
    ("contracts/journeys", &[], &[]),
    ("contracts/kb", &["vox-cli", "vox-cli-ci", "vox-cli-research", "vox-db-types", "vox-orchestrator-mcp", "vox-populi", "vox-search"], &[]),
    ("contracts/l10n", &["vox-audit", "vox-cli", "vox-foundation"], &[]),
    ("contracts/ludus", &["vox-gamify"], &[]),
    ("contracts/manifest", &[], &[]),
    ("contracts/market", &["vox-cli-core"], &[]),
    ("contracts/marquee", &["vox-audit"], &[]),
    ("contracts/mcp", &["vox-cli", "vox-cli-research", "vox-doc-pipeline", "vox-mcp-registry", "vox-orchestrator-mcp"], &[]),
    ("contracts/mens", &["vox-cli-research", "vox-corpus", "vox-ml-cli", "vox-orchestrator-mcp", "vox-populi"], &[]),
    ("contracts/naming", &["vox-arch-check", "vox-compiler"], &[]),
    ("contracts/openclaw", &["vox-audit", "vox-cli-ci", "vox-openclaw-runtime"], &[]),
    ("contracts/operations", &["vox-cli", "vox-cli-ci", "vox-cli-research", "vox-gui", "vox-mcp-registry", "vox-orchestrator-mcp"], &[]),
    ("contracts/orchestration", &["vox-arch-check", "vox-audit", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-code-audit", "vox-config", "vox-corpus", "vox-orchestrator", "vox-orchestrator-mcp", "vox-orchestrator-queue", "vox-orchestrator-types"], &[]),
    ("contracts/pipeline", &["vox-cli-research", "vox-codegen"], &[]),
    ("contracts/plugin", &["vox-cli-ci"], &[]),
    ("contracts/policy", &["vox-cli", "vox-config", "vox-orchestrator-mcp"], &["vox-gui"]), // temp folder
    ("contracts/populi", &["vox-populi"], &[]),
    ("contracts/profiles", &["vox-mcp-registry", "vox-plugin-catalog"], &[]),
    ("contracts/proximity", &["vox-search"], &[]),
    ("contracts/python", &["vox-codegen", "vox-compiler"], &[]),
    ("contracts/reports", &[], &["vox-arch-check", "vox-audit", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-corpus", "vox-doc-pipeline", "vox-gui", "vox-ml-cli", "vox-orchestrator", "vox-orchestrator-mcp", "vox-populi", "vox-terminal-core"]), // output paths, temp folders and path rules; a file that a test reads has its own row, or the linux job checks it: arch-check (closure-budgets, evidence-ledger), or ssot-drift stages operations_catalog, gui_surface_coverage, gui_surface_registry, capability_index, scientia_novelty_ledger_contract, completion_quality
    ("contracts/reports/ai-fixture-holes", &["vox-compiler"], &[]),
    ("contracts/reports/docs-freshness", &["vox-cli", "vox-cli-ci", "vox-doc-pipeline"], &["vox-arch-check", "vox-cli-research", "vox-orchestrator-mcp"]), // arch-check checks a doc mention; cli-research and orchestrator-mcp use temp dirs / runtime paths
    ("contracts/reports/docs-reality-audit", &["vox-cli-ci", "vox-doc-pipeline"], &[]),
    ("contracts/reports/mens", &["vox-gui", "vox-ml-cli", "vox-orchestrator", "vox-populi"], &[]),
    ("contracts/reports/mens-before-after-comparison.v1.json", &["vox-corpus", "vox-gui"], &[]),
    ("contracts/reports/mens-corpus-v7-provenance.json", &["vox-ml-cli"], &[]),
    ("contracts/reports/mens-flywheel-burnin.v1.json", &["vox-corpus"], &[]),
    ("contracts/reports/mens-organic-search-spoke-scorecard.v1.json", &["vox-audit", "vox-corpus", "vox-gui"], &[]),
    ("contracts/reports/mens-predict-ttft-s1.v1.json", &["vox-populi"], &[]),
    ("contracts/reports/mens-prefix-kv-benchmark-v97.json", &["vox-populi"], &[]),
    ("contracts/reports/mens-spoke-scorecard.v1.json", &["vox-audit", "vox-gui"], &[]),
    ("contracts/reports/mens-v11-spoke-summary.json", &["vox-corpus"], &[]),
    ("contracts/reports/mens-v97-harness-bakeoff.json", &["vox-populi"], &[]),
    ("contracts/reports/mens-v97-rust-spoke-summary.json", &["vox-populi"], &[]),
    ("contracts/reports/mens-v97-spoke-baselines.json", &["vox-populi"], &[]),
    ("contracts/reports/predict-offline", &["vox-ml-cli", "vox-orchestrator-mcp"], &[]),
    ("contracts/reports/research", &["vox-research-shim"], &[]),
    ("contracts/reports/research-eval", &["vox-cli-research"], &[]),
    ("contracts/reports/scaling-audit", &["vox-cli-ci"], &[]),
    ("contracts/reports/scientia-v76-after-closure.v1.json", &["vox-cli-research", "vox-orchestrator-mcp"], &["vox-gui"]), // a field in a fake reply
    ("contracts/reports/scientia-v76-audit.v1.schema.json", &["vox-cli-research"], &[]),
    ("contracts/reports/scientia-v76-before-baseline.v1.json", &["vox-cli-research", "vox-orchestrator-mcp"], &["vox-gui"]), // a field in a fake reply
    ("contracts/reports/stdlib-coverage", &["vox-audit"], &[]),
    ("contracts/reports/test-inventory.v1.json", &["vox-cli", "vox-cli-ci"], &[]),
    ("contracts/reports/toestub-remediation", &["vox-cli-ci"], &[]),
    ("contracts/reports/v79-universal-kb-openwiki-flywheel-proof.v1.json", &["vox-cli"], &[]),
    ("contracts/repository", &[], &[]),
    ("contracts/retirement", &["vox-audit", "vox-cli-ci", "vox-code-audit"], &[]),
    ("contracts/retrieval", &["vox-cli", "vox-config", "vox-doc-pipeline", "vox-orchestrator-mcp", "vox-publisher"], &["vox-gui"]), // temp folder
    ("contracts/review", &["vox-cli-review"], &[]),
    ("contracts/rust", &["vox-compiler"], &[]),
    ("contracts/scaling", &["vox-cli-ci", "vox-scaling-policy"], &[]),
    ("contracts/scientia", &["vox-audit", "vox-cli-ci", "vox-cli-research", "vox-publisher", "vox-research-shim", "vox-scientia", "vox-search"], &[]),
    ("contracts/secrets", &["vox-cli-research", "vox-doc-pipeline"], &[]),
    ("contracts/spec", &["vox-compiler"], &[]),
    ("contracts/speech-to-code", &["vox-cli-ci", "vox-compiler", "vox-integration-tests", "vox-orchestrator-mcp"], &[]),
    ("contracts/telemetry", &["vox-arch-check", "vox-cli-research", "vox-db", "vox-publisher", "vox-repository", "vox-telemetry", "vox-telemetry-otlp"], &[]),
    ("contracts/terminal", &["vox-audit", "vox-cli", "vox-cli-research", "vox-corpus", "vox-doc-pipeline", "vox-orchestrator"], &[]),
    ("contracts/toestub", &["vox-audit", "vox-cli", "vox-cli-ci", "vox-code-audit"], &[]),
    ("contracts/tokens", &["vox-codegen"], &["vox-cli"]), // a sample path in a test
    ("contracts/workflow", &["vox-workflow-runtime"], &[]),
    ("crates/_frozen.md", &["vox-doc-pipeline"], &[]),
    ("crates/_public.toml", &["vox-cli", "vox-cli-ci", "voxup"], &[]),
    ("crates/vox-cargo-shim", &[], &["vox-build-queue", "vox-cli"]), // a sample argument in a test; the CI contract test names its command
    ("crates/vox-codegen-svelte", &["vox-codegen"], &[]),
    ("crates/vox-codegen-ts", &["vox-arch-check", "vox-cli-ci", "vox-cli-research", "vox-codegen", "vox-compiler"], &["vox-cli"]), // a sample path in a test
    ("crates/vox-plugin-skill-compiler", &["vox-cli-ci", "vox-plugin-host"], &[]),
    ("crates/vox-plugin-skill-git", &["vox-cli-ci", "vox-plugin-host"], &[]),
    ("crates/vox-plugin-skill-memory", &["vox-plugin-host"], &[]),
    ("crates/vox-plugin-skill-orchestrator", &["vox-plugin-host"], &[]),
    ("crates/vox-plugin-skill-testing", &["vox-plugin-host"], &[]),
    ("crates/vox-plugin-skill-testing-validate", &["vox-plugin-host"], &[]),
    ("crates/vox-scientia-jsonschema-codegen", &[], &[]),
    ("deny.toml", &[], &[]),
    ("docker", &["vox-cli", "vox-cli-research", "vox-container", "vox-container-types", "vox-deploy-codegen", "vox-doc-pipeline", "vox-integration-tests", "vox-orchestrator-mcp", "vox-plugin-runtime-container", "vox-skill-runtime", "vox-terminal-core"], &[]),
    ("docker-compose.yml", &["vox-cli"], &[]),
    ("docs-astro", &["vox-cli", "vox-cli-ci", "vox-cli-research", "vox-doc-pipeline", "vox-repository", "vox-research-shim"], &[]),
    ("docs/agents", &["vox-cli", "vox-cli-ci", "vox-cli-research", "vox-doc-inventory"], &[]),
    ("docs/audits", &["vox-doc-pipeline"], &[]),
    ("docs/ci", &["vox-cli", "vox-cli-ci"], &[]),
    ("docs/design-system", &["vox-cli-ci"], &[]),
    ("docs/examples", &[], &[]),
    ("docs/harness-eval-history", &["vox-cli-research"], &[]),
    ("docs/i18n", &["vox-cli"], &[]),
    ("docs/news", &["vox-cli-ci", "vox-orchestrator", "vox-publisher"], &[]),
    ("docs/plans", &["vox-doc-pipeline"], &[]),
    ("docs/src", &["vox-arch-check", "vox-audit", "vox-capability-registry", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-cli-review", "vox-code-audit", "vox-codegen", "vox-corpus", "vox-diagram", "vox-doc-inventory", "vox-doc-pipeline", "vox-drift-check", "vox-integration-tests", "vox-ml-cli", "vox-orchestrator-mcp", "vox-plugin-mens-candle-core", "vox-populi", "vox-publisher", "vox-repository", "vox-scientia", "vox-search", "vox-terminal-core", "vox-wire-format-validator"], &["vox-db", "vox-eval", "vox-gui", "vox-kb-facets", "vox-orchestrator", "vox-plugin-host", "vox-test-harness"]), // database keys, path rules and help text; test-harness: a temp folder; gui: sample paths, and a layers.toml in a temp folder
    ("docs/src/.well-known", &["vox-arch-check", "vox-cli", "vox-cli-ci", "vox-doc-pipeline"], &["vox-cli-research", "vox-cli-review", "vox-corpus", "vox-diagram", "vox-integration-tests", "vox-ml-cli", "vox-orchestrator-mcp", "vox-repository", "vox-scientia", "vox-search"]), // cli-research, scientia: temp dirs; cli-review, search: path string checks; corpus, ml-cli: CLI default --dir; diagram, integration-tests: scan .md/.mdx only; orchestrator-mcp: runtime MCP resource; repository: dir existence check
    ("docs/superpowers", &["vox-cli", "vox-cli-ci", "vox-codegen", "vox-doc-pipeline", "vox-orchestrator-mcp", "vox-search"], &[]),
    ("drift-patterns.toml", &["vox-drift-check"], &[]),
    ("examples", &["vox-audit", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-cli-review", "vox-code-audit", "vox-codegen", "vox-compiler", "vox-corpus", "vox-doc-pipeline", "vox-drift-check", "vox-eval", "vox-integration-tests", "vox-ml-cli", "vox-orchestrator", "vox-orchestrator-mcp", "vox-populi", "vox-repository", "vox-research-shim", "vox-rn-codegen", "vox-workflow-runtime"], &["vox-db", "vox-gui", "vox-orchestrator-types", "vox-telemetry"]), // sample paths in memory
    ("graphify-out", &["vox-cli", "vox-config", "vox-publisher"], &[]),
    ("infra", &["vox-cli-ci", "vox-cli-research", "vox-cli-review", "vox-deploy-codegen", "vox-orchestrator-queue"], &[]),
    ("lefthook.yml", &["vox-build-queue", "vox-cli", "vox-cli-ci"], &[]),
    ("mens", &["vox-cli", "vox-cli-ci", "vox-cli-core", "vox-cli-research", "vox-cli-review", "vox-codegen", "vox-compiler", "vox-corpus", "vox-effort-route", "vox-eval", "vox-gui", "vox-integration-tests", "vox-ml-cli", "vox-orchestrator", "vox-orchestrator-mcp", "vox-plugin-mens-candle-cuda", "vox-plugin-mens-candle-metal", "vox-populi", "vox-search", "vox-speech", "vox-telemetry-otlp", "vox-workflow-runtime"], &["vox-actor-runtime", "vox-config", "vox-db", "vox-gamify", "vox-orchestrator-types", "vox-plugin-host", "vox-repository", "vox-scaling-policy", "vox-terminal-core"]), // model names such as `mens/x`, a label, or a default output path that no test opens
    ("packaging", &[], &["vox-cli-ci"]), // a sample path in tests
    ("patches/README.md", &[], &[]),
    ("patches/aegis-0.9.8", &["vox-cli", "vox-codegen", "vox-corpus", "vox-db", "vox-gamify", "vox-gui", "vox-integration-tests", "vox-orchestrator", "vox-package", "vox-plugin-populi-mesh", "vox-populi", "vox-research-shim", "vox-scientia", "vox-secrets", "vox-sql", "vox-workflow-runtime"], &[]),
    ("patches/candle-core-0.10.2", &["vox-cli", "vox-ml-cli", "vox-plugin-mens-candle-core", "vox-plugin-mens-candle-cuda", "vox-plugin-mens-candle-metal", "vox-plugin-speech", "vox-populi", "vox-quantize"], &[]),
    ("patches/candle-kernels-0.9.2", &[], &[]),
    ("patches/candle-metal-kernels-0.10.2", &["vox-ml-cli", "vox-plugin-mens-candle-core", "vox-plugin-mens-candle-cuda", "vox-plugin-mens-candle-metal", "vox-plugin-speech", "vox-populi", "vox-quantize"], &[]),
    ("patches/peft-rs-1.0.3", &["vox-plugin-mens-candle-core", "vox-plugin-mens-candle-cuda", "vox-plugin-mens-candle-metal", "vox-populi"], &[]),
    ("patches/qlora-rs-1.0.5", &["vox-corpus", "vox-plugin-mens-candle-core", "vox-plugin-mens-candle-cuda", "vox-plugin-mens-candle-metal", "vox-populi"], &[]),
    ("patches/webview2-com-sys-0.38.2", &[], &[]),
    ("rustfmt.toml", &["vox-cli"], &[]),
    ("scripts", &["vox-arch-check", "vox-audit", "vox-capability-registry", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-cli-review", "vox-code-audit", "vox-compiler", "vox-config", "vox-corpus", "vox-doc-inventory", "vox-doc-pipeline", "vox-graph-reader", "vox-ml-cli", "vox-openclaw-runtime", "vox-rn-codegen", "vox-speech", "vox-terminal-core"], &["vox-cli-core", "vox-codegen", "vox-gui", "vox-orchestrator-types", "vox-scientia"]), // sample paths, temp folders, and the `scripts` field of package.json
    ("tests", &["vox-arch-check", "vox-audit", "vox-cli", "vox-cli-ci", "vox-cli-research", "vox-cli-review", "vox-cli-tests", "vox-code-audit", "vox-codegen", "vox-compiler", "vox-config", "vox-corpus", "vox-diagram", "vox-doc-pipeline", "vox-drift-check", "vox-effort-audit", "vox-effort-route", "vox-eval", "vox-graph-reader", "vox-integration-tests", "vox-langtool", "vox-ml-cli", "vox-orchestrator", "vox-orchestrator-mcp", "vox-plugin-browser", "vox-populi", "vox-publisher", "vox-scientia", "vox-search"], &["vox-gui"]), // one recording, opened only when a speech model is installed, which CI does not have
    ("tools", &["vox-cli-ci", "vox-cli-research", "vox-corpus", "vox-doc-pipeline", "vox-eval", "vox-llm-egress", "vox-ml-cli", "vox-orchestrator", "vox-orchestrator-mcp", "vox-plugin-host", "vox-research-shim", "vox-scientia"], &["vox-gui"]), // a JSON field in a test
    ("tree-sitter-vox", &["vox-cli-ci", "vox-cli-review", "vox-grammar-export"], &[]),
    ("vox-agent.json", &[], &[]),
    ("vox-eval.compose.yml", &["vox-cli-ci"], &[]),
    ("vox-schema.json", &["vox-cli-research", "vox-orchestrator-mcp", "vox-package"], &[]),
    ("vox.tokens.json", &["vox-codegen", "vox-compiler", "vox-orchestrator-mcp"], &[]),
];

/// Folders that need one row per entry. A row for the whole folder would hide new entries.
const SPLIT: &[&str] = &["contracts", "crates", "docs", "patches"];

/// Their path texts are the rule itself and its test data.
const NOT_SCANNED: &[&str] = &[
    "crates/vox-cli-ci/src/affected.rs",
    "crates/vox-cli-ci/src/reader_map.rs",
];

fn covers(key: &str, path: &str) -> bool {
    path.strip_prefix(key)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The row that covers `path`, if there is one.
pub fn row_for(path: &str) -> Option<&'static Row> {
    find_row(ROWS, path)
}

fn find_row<'a>(rows: &'a [Row], path: &str) -> Option<&'a Row> {
    rows.iter()
        .filter(|r| covers(r.0, path))
        .max_by_key(|r| r.0.len())
}

/// Every string in Rust source that can be a repository path, with its line number.
fn path_texts(source: &str) -> Vec<(usize, String)> {
    static TEXT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""((?:[^"\\\n]|\\.)*)""#).expect("valid regex"));
    static CHAIN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"\.join\(\s*"[^"\n]*"\s*,?\s*\)(?:\s*\.join\(\s*"[^"\n]*"\s*,?\s*\))+"#)
            .expect("valid regex")
    });
    // Keep the line breaks, so that offsets still give the line.
    let code: String = source
        .split_inclusive('\n')
        .map(|l| {
            if l.trim_start().starts_with("//") {
                "\n"
            } else {
                l
            }
        })
        .collect();
    let mut out = Vec::new();
    let mut line = (1, 0); // line number at a byte offset, moved forward only
    let mut line_at = |at: usize| {
        line.0 += code[line.1..at].matches('\n').count();
        line.1 = at;
        line.0
    };
    let mut chains = CHAIN.find_iter(&code).peekable();
    let mut done = 0;
    for m in TEXT.captures_iter(&code) {
        let start = m.get(0).map_or(0, |m| m.start());
        if start < done {
            continue;
        }
        while chains.next_if(|c| c.end() <= start).is_some() {}
        let text = match chains.next_if(|c| c.start() < start) {
            Some(chain) => {
                done = chain.end();
                TEXT.captures_iter(chain.as_str())
                    .map(|c| c[1].trim_matches('/').to_string())
                    .collect::<Vec<_>>()
                    .join("/")
            }
            None => m[1].to_string(),
        };
        let line = line_at(start);
        out.extend(repo_paths(&text).into_iter().map(|p| (line, p)));
    }
    out
}

/// Drop what comes before the repository path: `../`, `./`, `/` and format placeholders.
/// `../x` can also mean `crates/x`, so it gives both.
fn repo_paths(text: &str) -> Vec<String> {
    let (up, mut rest) = match text.rfind("../") {
        Some(i) => (true, &text[i + 3..]),
        None => (false, text),
    };
    loop {
        let next = rest
            .strip_prefix("./")
            .or_else(|| rest.strip_prefix('/'))
            .or_else(|| {
                rest.strip_prefix('{')
                    .and_then(|r| r.split_once("}/"))
                    .map(|(_, r)| r)
            });
        match next {
            Some(n) => rest = n,
            None => break,
        }
    }
    let path = rest.trim_end_matches('/');
    if path.is_empty() || SPLIT.contains(&path) {
        return Vec::new();
    }
    let mut out = vec![path.to_string()];
    if up {
        out.push(format!("crates/{path}"));
    }
    out
}

/// Fails if [`ROWS`] does not fit the tree at `root`. Reports every problem at once.
pub fn check(root: &Path) -> anyhow::Result<()> {
    let found = problems(root, ROWS)?;
    if !found.is_empty() {
        bail!("reader map:\n  {}", found.join("\n  "));
    }
    Ok(())
}

fn problems(root: &Path, rows: &[Row]) -> anyhow::Result<Vec<String>> {
    let read = |rel: &str| {
        std::fs::read_to_string(root.join(rel)).with_context(|| format!("reading {rel}"))
    };
    let graph: CrateGraph = serde_json::from_str(&read(CRATE_GRAPH_SENTINEL)?)
        .with_context(|| format!("parsing {CRATE_GRAPH_SENTINEL}"))?;
    let is_crate = |name: &str| graph.crates.contains_key(name);
    let listing = vox_git::read_only(root, &["ls-files", "-z"])?;
    let tracked: Vec<&str> = listing.split('\0').filter(|f| !f.is_empty()).collect();

    let mut out = row_problems(rows, &is_crate);
    out.extend(paths_without_row(rows, &tracked, &is_crate));
    out.extend(patch_problems(
        rows,
        &read("Cargo.toml")?,
        &read("Cargo.lock")?,
        &is_crate,
    )?);
    out.extend(unlisted_readers(root, rows, &tracked, &is_crate)?);
    out.sort();
    Ok(out)
}

fn row_problems(rows: &[Row], is_crate: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (key, readers, excused) in rows {
        if SPLIT.contains(key) {
            out.push(format!(
                "row `{key}` is too wide: give each entry below it a row"
            ));
        }
        if !seen.insert(key) {
            out.push(format!("row `{key}` occurs twice"));
        }
        for name in readers.iter().chain(*excused).filter(|n| !is_crate(n)) {
            out.push(format!("row `{key}` lists `{name}`, which is not a crate"));
        }
    }
    out
}

fn paths_without_row(
    rows: &[Row],
    tracked: &[&str],
    is_crate: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let homeless: BTreeSet<String> = tracked
        .iter()
        .filter(|f| {
            !file_to_crate(f).is_some_and(is_crate)
                && !is_sentinel(f)
                && find_row(rows, f).is_none()
        })
        .map(|f| {
            let depth = if SPLIT.iter().any(|s| covers(s, f)) {
                2
            } else {
                1
            };
            f.split('/').take(depth).collect::<Vec<_>>().join("/")
        })
        .collect();
    homeless
        .into_iter()
        .map(|key| {
            format!("`{key}` has no row; add one to crates/vox-cli-ci/src/reader_map.rs, with no readers if nothing reads it")
        })
        .collect()
}

fn unlisted_readers(
    root: &Path,
    rows: &[Row],
    tracked: &[&str],
    is_crate: &dyn Fn(&str) -> bool,
) -> anyhow::Result<Vec<String>> {
    let mut found: BTreeMap<(&str, &str), String> = BTreeMap::new();
    // Most strings are not paths. A row and a text can only match if they start with the same name.
    fn top(p: &str) -> &str {
        p.split_once('/').map_or(p, |(first, _)| first)
    }
    let tops: BTreeSet<&str> = rows.iter().map(|r| top(r.0)).collect();
    static INCLUDED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"#\[path = "(?:\.\./)+([^/"]+)/"#).expect("valid regex"));
    let mut queue: Vec<(&str, &str)> = tracked
        .iter()
        .filter_map(|f| Some((*f, file_to_crate(f).filter(|n| is_crate(n))?)))
        .collect();
    let own_files = queue.len();
    let mut next = 0;
    while let Some(&(file, name)) = queue.get(next) {
        next += 1;
        if !file.ends_with(".rs")
            || file.starts_with("crates/vox-gui/ui/")
            || NOT_SCANNED.contains(&file)
        {
            continue;
        }
        let source = match std::fs::read(root.join(file)) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            // Deleted, but not committed yet.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e).with_context(|| format!("reading {file}")),
        };
        // A folder below `crates/` that is no crate can be compiled into one (`vox-codegen-ts`).
        // What that code reads, the crate reads.
        if next <= own_files {
            for m in INCLUDED.captures_iter(&source).filter(|m| !is_crate(&m[1])) {
                let of_folder = |f: &&&str| file_to_crate(f) == Some(&m[1]);
                queue.extend(tracked.iter().filter(of_folder).map(|f| (*f, name)));
            }
        }
        for (line, text) in path_texts(&source) {
            if !tops.contains(top(&text)) {
                continue;
            }
            let own = find_row(rows, &text);
            // An excuse for a folder also holds for the rows below it, if only the folder is named.
            let excused_here = own.is_some_and(|r| r.0 == text && r.2.contains(&name));
            let below = rows
                .iter()
                .filter(|r| !excused_here && r.0.len() > text.len() && covers(&text, r.0));
            for (key, readers, excused) in own.into_iter().chain(below) {
                if !readers.contains(&name) && !excused.contains(&name) {
                    found
                        .entry((name, key))
                        .or_insert_with(|| format!("{file}:{line}"));
                }
            }
        }
    }
    Ok(found
        .into_iter()
        .map(|((name, key), at)| {
            format!("crate `{name}` names `{key}` ({at}); add it to that row in crates/vox-cli-ci/src/reader_map.rs")
        })
        .collect())
}

/// Every folder in `[patch.crates-io]` needs a row with the crates that build with it.
fn patch_problems(
    rows: &[Row],
    manifest: &str,
    lock: &str,
    is_crate: &dyn Fn(&str) -> bool,
) -> anyhow::Result<Vec<String>> {
    let manifest: toml::Value = toml::from_str(manifest).context("parsing Cargo.toml")?;
    let lock: toml::Value = toml::from_str(lock).context("parsing Cargo.lock")?;
    let packages = lock
        .get("package")
        .and_then(|p| p.as_array())
        .context("Cargo.lock has no packages")?;
    let field = |p: &toml::Value, name: &str| -> String {
        p.get(name)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    // A dependency is written `name`, `name version` or `name version (source)`.
    let uses = |user: &toml::Value, name: &str, version: &str| {
        user.get("dependencies")
            .and_then(|d| d.as_array())
            .into_iter()
            .flatten()
            .filter_map(|d| d.as_str())
            .any(|d| {
                let mut words = d.split(' ');
                words.next() == Some(name) && words.next().is_none_or(|v| v == version)
            })
    };
    let mut out = Vec::new();
    let patches = manifest
        .get("patch")
        .and_then(|p| p.get("crates-io"))
        .and_then(|p| p.as_table());
    for (alias, spec) in patches.into_iter().flatten() {
        let Some(path) = spec.get("path").and_then(|p| p.as_str()) else {
            continue;
        };
        let name = spec
            .get("package")
            .and_then(|p| p.as_str())
            .unwrap_or(alias);
        // A package built from a folder has no `source`.
        let mut todo: Vec<(String, String)> = packages
            .iter()
            .filter(|p| field(p, "name") == name && p.get("source").is_none())
            .map(|p| (field(p, "name"), field(p, "version")))
            .collect();
        let mut seen: BTreeSet<_> = todo.iter().cloned().collect();
        let mut users = BTreeSet::new();
        while let Some((name, version)) = todo.pop() {
            for user in packages.iter().filter(|p| uses(p, &name, &version)) {
                let next = (field(user, "name"), field(user, "version"));
                if is_crate(&next.0) {
                    users.insert(next.0);
                } else if seen.insert(next.clone()) {
                    todo.push(next);
                }
            }
        }
        let readers = find_row(rows, path).map_or(&[][..], |r| r.1);
        out.extend(
            users
                .iter()
                .filter(|u| !readers.contains(&u.as_str()))
                .map(|u| format!("crate `{u}` builds with `{path}`; add it to that row in crates/vox-cli-ci/src/reader_map.rs")),
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn texts(source: &str) -> Vec<String> {
        path_texts(source).into_iter().map(|(_, t)| t).collect()
    }

    /// The real rows, without `gone` as a reader of `key`.
    fn rows_without(key: &str, gone: &str) -> Vec<Row> {
        ROWS.iter()
            .map(|&(k, readers, excused)| {
                if k != key {
                    return (k, readers, excused);
                }
                assert!(readers.contains(&gone), "{gone} is not a reader of {key}");
                let rest: Vec<&str> = readers.iter().copied().filter(|r| *r != gone).collect();
                (k, &*rest.leak(), excused)
            })
            .collect()
    }

    #[test]
    fn reader_map_reads_path_texts() {
        let want = "contracts/operations/a.yaml".to_string();
        for source in [
            r#"include_str!("../../../contracts/operations/a.yaml")"#,
            r#"root.join("contracts/operations/a.yaml")"#,
            r#"format!("{}/contracts/operations/a.yaml", root)"#,
            r#"format!("{root}/contracts/operations/a.yaml")"#,
            r#"concat!(env!("X"), "/../../contracts/operations/a.yaml")"#,
            r#"root.join("..").join("..").join("contracts/operations/a.yaml")"#,
            "root\n    .join(\"contracts\")\n    .join(\"operations\")\n    .join(\"a.yaml\")",
        ] {
            assert!(texts(source).contains(&want), "{source}");
        }
        assert_eq!(
            texts(r#"r.join("contracts").join("operations")"#),
            ["contracts/operations"]
        );
        assert!(
            texts(r#"include!("../../vox-codegen-ts/src/a.rs")"#)
                .contains(&"crates/vox-codegen-ts/src/a.rs".to_string())
        );
        for nothing in [
            "// \"contracts/operations\"",
            "    /// \"contracts/operations\"",
            r#""contracts" "docs/" "../crates" "patches""#,
        ] {
            assert_eq!(texts(nothing), Vec::<String>::new(), "{nothing}");
        }
    }

    #[test]
    fn reader_map_gives_the_line_of_a_text() {
        let source = "// \"mens/a\"\nlet a = \"mens/b\";\n\nr\n.join(\"mens\")\n.join(\"c\");\nlet d = \"mens/d\";";
        let got = path_texts(source);
        assert_eq!(
            got,
            [
                (2, "mens/b".to_string()),
                (5, "mens/c".to_string()),
                (7, "mens/d".to_string())
            ]
        );
    }

    #[test]
    fn reader_map_matches_whole_names_and_the_longest_row() {
        let rows: &[Row] = &[
            ("contracts/operations", &[], &[]),
            ("contracts/reports", &[], &[]),
            ("contracts/reports/mens", &[], &[]),
        ];
        let key = |p| find_row(rows, p).map(|r| r.0);
        assert_eq!(key("contracts/operations"), Some("contracts/operations"));
        assert_eq!(
            key("contracts/operations/a.yaml"),
            Some("contracts/operations")
        );
        assert_eq!(key("contracts/operations-old/a.yaml"), None);
        assert_eq!(
            key("contracts/reports/mens/a.json"),
            Some("contracts/reports/mens")
        );
        assert_eq!(key("contracts/reports/a.json"), Some("contracts/reports"));
        assert!(row_for("contracts/operations/catalog.v1.yaml").is_some());
        assert!(row_for("brand-new/x").is_none());
    }

    #[test]
    fn reader_map_counts_a_parent_folder_for_the_rows_below_it() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("crates/a/src")).unwrap();
        std::fs::write(
            dir.path().join("crates/a/src/lib.rs"),
            r#"const R: &str = "contracts/reports";"#,
        )
        .unwrap();
        let rows: &[Row] = &[
            ("contracts/reports", &["a"], &[]),
            ("contracts/reports/mens", &[], &[]),
        ];
        let got = unlisted_readers(dir.path(), rows, &["crates/a/src/lib.rs"], &|n| n == "a");
        let got = got.unwrap();
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("`contracts/reports/mens`"), "{got:?}");

        // Excused for the folder: also excused below it.
        let rows: &[Row] = &[
            ("contracts/reports", &[], &["a"]),
            ("contracts/reports/mens", &[], &[]),
        ];
        let got = unlisted_readers(dir.path(), rows, &["crates/a/src/lib.rs"], &|n| n == "a");
        assert_eq!(got.unwrap(), Vec::<String>::new());
    }

    #[test]
    fn reader_map_fits_the_tree() {
        check(&repo_root()).unwrap();
    }

    #[test]
    fn reader_map_reports_a_missing_reader() {
        let rows = rows_without("contracts/operations", "vox-orchestrator-mcp");
        let got = problems(&repo_root(), &rows).unwrap();
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            got[0].starts_with(
                "crate `vox-orchestrator-mcp` names `contracts/operations` (crates/vox-orchestrator-mcp/"
            ) && got[0].contains(".rs:"),
            "{got:?}"
        );
    }

    /// `vox-codegen` compiles the folder `vox-codegen-ts`, which is not a crate.
    #[test]
    fn reader_map_reports_a_reader_in_an_included_folder() {
        let rows = rows_without("contracts/channels.v1.yaml", "vox-codegen");
        let got = problems(&repo_root(), &rows).unwrap();
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            got[0].starts_with(
                "crate `vox-codegen` names `contracts/channels.v1.yaml` (crates/vox-codegen-ts/"
            ),
            "{got:?}"
        );
    }

    #[test]
    fn reader_map_reports_a_path_without_a_row() {
        let got = paths_without_row(ROWS, &["brand-new/x", "README.md"], &|_| false);
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].starts_with("`brand-new` has no row"), "{got:?}");
        let got = paths_without_row(ROWS, &["contracts/brand-new/x/y.json"], &|_| false);
        assert!(
            got[0].starts_with("`contracts/brand-new` has no row"),
            "{got:?}"
        );
    }

    #[test]
    fn reader_map_reports_bad_rows() {
        let rows: &[Row] = &[
            ("docs", &["a"], &[]),
            ("mens", &["gone"], &["gone-too"]),
            ("mens", &[], &[]),
        ];
        let got = row_problems(rows, &|n| n == "a");
        assert_eq!(got.len(), 4, "{got:?}");
        for want in [
            "`docs` is too wide",
            "`mens` occurs twice",
            "`gone`,",
            "`gone-too`,",
        ] {
            assert!(got.iter().any(|g| g.contains(want)), "{want}: {got:?}");
        }
    }

    #[test]
    fn reader_map_reports_a_missing_user_of_a_patch() {
        let rows = rows_without("patches/qlora-rs-1.0.5", "vox-populi");
        let got = problems(&repo_root(), &rows).unwrap();
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            got[0].starts_with("crate `vox-populi` builds with `patches/qlora-rs-1.0.5`"),
            "{got:?}"
        );
    }

    #[test]
    fn reader_map_finds_a_reader_for_each_family() {
        for (path, reader) in [
            (
                "contracts/operations/catalog.v1.yaml",
                "vox-orchestrator-mcp",
            ),
            ("docs/src/reference/cli.md", "vox-doc-pipeline"),
            ("mens/config/x.yaml", "vox-populi"),
            ("scripts/ssot-regen.vox", "vox-cli"),
            ("apps/editor/x", "vox-config"),
            ("examples/golden/x.vox", "vox-eval"),
            ("README.md", "vox-doc-pipeline"),
            ("AGENTS.md", "vox-doc-pipeline"),
            (".github/workflows/docs-quality.yml", "vox-cli"),
        ] {
            let row = row_for(path).unwrap_or_else(|| panic!("no row for {path}"));
            assert!(row.1.contains(&reader), "{path}: {:?}", row.1);
        }
    }

    /// CI may skip all tests for a change in `.planning`, so nothing may read it.
    #[test]
    fn reader_map_has_no_reader_for_planning() {
        assert!(row_for(".planning/ROADMAP.md").unwrap().1.is_empty());
    }

    #[test]
    fn reader_map_gives_a_reason_for_every_excuse() {
        let source = include_str!("reader_map.rs");
        for (key, _, excused) in ROWS.iter().filter(|r| !r.2.is_empty()) {
            let start = format!("    (\"{key}\", ");
            let line = source.lines().find(|l| l.starts_with(&start)).unwrap();
            let reason = line.split_once("]), // ").map_or("", |(_, r)| r);
            assert!(
                !reason.trim().is_empty(),
                "{key} excuses {excused:?} without a reason"
            );
        }
    }
}
