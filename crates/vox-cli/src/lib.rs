//! Shared library for the **`vox`** and **`vox-compilerd`** binaries.
//!
//! For the end-user CLI surface and subcommand map, see the `vox` binary crate root
//! (`src/main.rs`) and repository `docs/src/reference/cli.md`.

#![allow(clippy::collapsible_if)]
#![allow(clippy::drop_non_drop)]
#![allow(deprecated, unexpected_cfgs)]

#[cfg(feature = "script-execution")]
mod build_lock;
pub use vox_cli_core::build_service;
pub mod argv_normalize;
pub mod cli_actions;
pub mod cli_args;
/// Re-exported from `vox-codegen` for callers that drive the build pipeline
/// without taking a direct `vox-codegen` dependency.
pub use vox_codegen::codegen_rust::RustAppShell;
mod cli_dispatch;
mod codex_cmd;
use crate::codex_cmd::CodexCmd;
pub use vox_cli_core::artifact_policy;
pub use vox_cli_core::command_contract;
pub use vox_cli_core::command_registry_model;
pub mod command_catalog;
pub mod commands;
pub mod compilerd;
pub mod config;
/// Spec §9.1 contributor-mode detector — see module docs for the exemption it implements.
pub mod contributor_mode;
/// External `vox-orchestrator-d` RPC boundary (method id SSOT).
pub mod dei_daemon;
/// Colored CLI output helpers (`print_info`, `print_success`, …).
pub mod diagnostics;
/// Daemon newline-JSON IPC (`call_daemon`, …) — SSOT in `vox-cli-core::daemon_ipc`.
pub mod dispatch {
    pub use vox_cli_core::daemon_ipc::dispatch::*;
}
pub mod dispatch_protocol {
    pub use vox_cli_core::daemon_ipc::dispatch_protocol::*;
}
/// Binary-freshness self-check (stale installed `vox` detection for `vox ci *` / `vox doctor`).
pub mod freshness;
/// Vite/React scaffold helpers and shared **pnpm** executable resolution (`pnpm_executable`).
pub mod frontend;
pub mod fs_utils;
/// Fuzzy ranking for command catalog, MCP tool picker, and dashboard palette.
/// Gated behind the `fuzzy-search` feature; falls back to identity ordering when disabled.
pub mod fuzzy;
/// Unified localization engine (contracts, hashing, validation, delta sync, Markdown chunking).
pub mod l10n_engine;
mod latin_cmd;
/// Lock-wait JSONL metrics (`vox lock-report`, recursive script guard).
#[cfg(any(
    feature = "codex",
    feature = "stub-check",
    feature = "script-execution"
))]
mod lock_telemetry;
/// Counting `#[global_allocator]` for `vox run --max-memory`.
mod mem_limit;
pub mod pipeline;
pub mod process_supervision {
    pub use vox_cli_core::daemon_ipc::process_supervision::*;
}
pub mod telemetry_corpus_feedback_sink;
pub mod telemetry_sink;
pub mod telemetry_spool;
pub mod templates;
/// WASI preopen mode for `script-execution` / `execution-api` runners.
#[cfg(any(feature = "script-execution", feature = "execution-api"))]
mod wasi_dir_mode;
mod watcher;
pub mod workflow_journal_codex;
/// Workspace journey VoxDb connect for repo-scoped CLI subcommands.
pub mod workspace_db;

/// Legacy v0 integration helpers (external codegen API).
pub mod v0;
/// Normalize v0.dev TSX for Vox `routes:` named imports.
pub(crate) mod v0_tsx_normalize;
/// Accessibility validator for v0.dev TSX output (TASK-5.4).
pub(crate) mod v0_tsx_validate;
/// TASK-5.4: pre-flight validation of v0.dev TSX output (a11y + design-token checks).
pub(crate) mod v0_validate;

pub use dispatch_protocol::{DispatchPayload, DispatchRequest, DispatchResponse};

use clap::{Parser, Subcommand, ValueEnum};
pub use clap_complete::Shell;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum CompletionShell {
    Bash,
    Elvish,
    Fish,
    #[value(name = "powershell", alias = "pwsh")]
    PowerShell,
    Zsh,
    #[value(name = "nushell", alias = "nu")]
    Nushell,
}

/// Build version string: `0.x.y+build.N (githash)`
pub const VOX_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    "+build.",
    env!("VOX_BUILD_NUMBER"),
    " (",
    env!("VOX_GIT_HASH"),
    ")",
);

pub use vox_cli_core::GlobalOpts;
pub use vox_cli_core::apply_global_opts;
pub use vox_cli_core::init_tracing_for_cli;

/// Full `vox` invocation: global options + subcommand.
#[derive(Parser)]
#[command(
    name = "vox",
    about = "The Vox AI-native language compiler",
    long_about = "The Vox AI-native language compiler.\n\nDiscover commands dynamically:\n  vox commands --recommended\n  vox commands --format json --include-nested\n\nVisualization:\n  vox gui (alias: vox axis)   — launch Axis, the native Vox GUI dashboard & catalog",
    version = VOX_VERSION,
    infer_subcommands = true,
    infer_long_args = true
)]
pub struct VoxCliRoot {
    /// Global application options.
    #[command(flatten)]
    pub global: GlobalOpts,
    /// Core parsed CLI subcommand execution variant.
    #[command(subcommand)]
    pub cmd: Cli,
}

/// Collection of subcommands exposing all features of the `vox` binary.
#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)]
pub enum Cli {
    /// Emit shell completions for `vox` (bash, zsh, fish, powershell, elvish, nushell).
    Completions {
        /// Target shell.
        #[arg(value_enum)]
        shell: CompletionShell,
    },
    /// Print a dynamic command catalog generated from the clap command tree.
    Commands {
        /// Output format.
        #[arg(long, value_enum, default_value_t = command_catalog::CatalogFormat::Text)]
        format: command_catalog::CatalogFormat,
        /// Show only commands recommended for first-time users.
        #[arg(long)]
        recommended: bool,
        /// Include nested subcommands (default shows top-level only).
        #[arg(long)]
        include_nested: bool,
        /// Fuzzy-search the catalog (implies --include-nested when set).
        #[arg(long, value_name = "PATTERN")]
        search: Option<String>,
    },
    /// Explain a capability (what it is, owning crate and layer, CLI/MCP/GUI equivalents, docs); answers from the capability index. Global `--json` prints the raw index rows.
    Explain {
        /// Capability id, CLI path, MCP tool name, GUI view key, crate or skill (e.g. `secrets`, `vox_check`).
        #[arg(required = true, num_args = 1..)]
        query: Vec<String>,
    },
    /// List capabilities by domain with their CLI/MCP/GUI equivalents; answers from the capability index. Global `--json` prints the raw rows.
    Features {
        /// Show one domain's capabilities (omit to list every domain with counts).
        #[arg(long, value_name = "DOMAIN")]
        domain: Option<String>,
    },
    /// Workshop lane — same as top-level `build` (`fabrica` = Latin *workshop*).
    #[command(name = "fabrica", visible_alias = "fab")]
    Fabrica {
        /// Subcommand.
        #[command(subcommand)]
        cmd: latin_cmd::FabricaCmd,
    },
    /// Diagnostics lane — doctor, architect, stub-check (`diag`).
    #[command(name = "diag")]
    Diag {
        /// Subcommand.
        #[command(subcommand)]
        cmd: latin_cmd::DiagCmd,
    },
    /// Extensions lane — unified entry for legacy and ML subcommands (`ext`).
    #[command(name = "ext")]
    Ext {
        /// Subcommand.
        #[command(subcommand)]
        cmd: crate::commands::ext::ExtCmd,
    },
    /// Craft / skills lane — snippet, share, skill, … (`ars`).
    #[command(name = "ars", hide = true)]
    Ars {
        /// Subcommand.
        #[command(subcommand)]
        cmd: latin_cmd::ArsCmd,
    },
    /// Central secret lifecycle and diagnostics (`secrets`; alias: `clavis`).
    #[command(name = "secrets", visible_alias = "clavis")]
    Secrets {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::secrets::SecretsCmd,
    },
    /// Review lane — CodeRabbit flows (`recensio`; alias of `review` when built with `coderabbit`).
    #[cfg(feature = "coderabbit")]
    #[command(name = "recensio", visible_alias = "rec")]
    Recensio {
        /// Subcommand.
        #[command(subcommand)]
        cmd: vox_cli_review::ReviewCli,
    },
    /// Manage global configuration and preferences.
    Config {
        /// Subcommand
        #[command(subcommand)]
        cmd: commands::config::ConfigCmd,
    },
    /// View the unified policy catalog (CI gates, language rules, audits).
    Policy {
        #[command(subcommand)]
        cmd: commands::policy::PolicyCmd,
    },
    /// Vox Graph — code-intelligence over the structural index (`vox graph`; formerly `vox graphify`).
    #[command(name = "graph", alias = "graphify", alias = "search")]
    Search {
        #[command(subcommand)]
        cmd: commands::graphify::GraphifyCmd,
    },
    /// Identity and master key integration (`vox auth`).
    Auth {
        /// Subcommand
        #[command(subcommand)]
        cmd: commands::auth::AuthCmd,
    },
    /// Build a Vox source file, producing TypeScript output
    Build {
        /// Arguments.
        #[command(flatten)]
        args: cli_args::BuildArgs,
    },
    /// Compile native / mobile packaging artifacts (`vox fabrica compile`).
    Compile {
        /// Arguments.
        #[command(flatten)]
        args: cli_args::CompileArgs,
    },
    /// Type-check a Vox source file without producing output
    Check {
        /// Arguments.
        #[command(flatten)]
        args: cli_args::CheckArgs,
    },
    /// Run tests for the Vox program
    Test {
        /// Arguments.
        #[command(flatten)]
        args: cli_args::TestArgs,
    },
    /// Run a Vox source file (build + cargo run in generated project)
    Run {
        /// Arguments.
        #[command(flatten)]
        args: cli_args::RunArgs,
    },
    /// Run a `.vox` script (`fn main()`) via the native script cache (needs `--features script-execution`).
    #[cfg(feature = "script-execution")]
    Script {
        /// Arguments.
        #[command(flatten)]
        args: cli_args::ScriptArgs,
    },
    #[cfg(not(feature = "script-execution"))]
    /// Execute a standalone Vox script
    #[command(name = "script")]
    ScriptStub {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        _args: Vec<String>,
    },
    /// Watch and rebuild via `vox-compilerd` (install daemon next to `vox` or on PATH)
    Dev {
        /// Arguments.
        #[command(flatten)]
        args: cli_args::DevArgs,
    },
    /// Emit focused codegen artifacts (`emit client`, …).
    Emit {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::emit::EmitCmd,
    },
    /// In-process orchestrator event dashboard (requires `--features live`)
    #[cfg(feature = "live")]
    Live,
    /// Bundle a Vox source file into a complete web application (use `vox fab bundle` or `vox fabrica bundle`).
    #[command(name = "bundle-app", visible_alias = "bapp", hide = true)]
    BundleApp {
        /// Arguments.
        #[command(flatten)]
        args: cli_args::BundleArgs,
    },
    /// Manage plugin distribution bundles (`list`, `build`, `apply`).
    Bundle {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::plugin_bundle::BundlePluginCmd,
    },
    /// Install, remove, list, and inspect Vox plugins.
    Plugin {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::plugin::PluginCmd,
    },
    /// Format a Vox source file in place
    Fmt {
        /// Arguments.
        #[command(flatten)]
        args: cli_args::FmtArgs,
    },
    /// Add a dependency to `Vox.toml` (manifest only; run `vox lock` then `vox sync` to materialize).
    Add {
        #[command(flatten)]
        args: cli_args::AddDependencyArgs,
    },
    /// Remove a dependency from `Vox.toml`.
    Remove {
        #[command(flatten)]
        args: cli_args::RemoveDependencyArgs,
    },
    /// Vendor a shadcn/ui component into the project (fetches source from
    /// ui.shadcn.com and writes it under your `components.json` aliases).
    Component {
        /// Component name from the shadcn registry (e.g. `button`).
        name: String,
    },
    /// Refresh `vox.lock` from the local PM index (project graph — not the Vox toolchain).
    Update,
    /// Resolve `Vox.toml` and write `vox.lock` without downloading artifacts.
    Lock {
        #[command(flatten)]
        args: cli_args::LockArgs,
    },
    /// Check toolchain and local environment readiness (`vox doctor`).
    Doctor {
        #[command(flatten)]
        args: cli_args::DoctorArgs,
    },
    /// Workspace layout validation + god-object scan (`vox architect`).
    #[cfg(any(feature = "codex", feature = "stub-check"))]
    Architect {
        #[command(subcommand)]
        cmd: crate::cli_actions::ArchitectAction,
    },
    /// TOESTUB scan + Codex baselines / Ludus rewards (`vox stub-check`).
    #[cfg(feature = "stub-check")]
    StubCheck {
        #[command(flatten)]
        args: cli_args::StubCheckArgs,
    },
    /// Materialize registry packages from `vox.lock` into `.vox_modules/dl/`.
    Sync {
        #[command(flatten)]
        args: cli_args::SyncArgs,
    },
    /// Sign in: configure cloud vault URL/token and Clavis profile (`canonical login`).
    #[command(name = "login")]
    Login {
        #[command(flatten)]
        args: commands::login_shared::LoginArgs,
    },
    /// Sign out: clear vault credentials from local keyring and `~/.vox/login.toml`.
    #[command(name = "logout")]
    Logout,
    /// Share a Vox app via a public URL tunnel (`vox share`).
    Share {
        #[command(flatten)]
        args: crate::commands::share::ShareArgs,
    },
    /// Deprecated: use `vox mens train` instead.
    #[command(hide = true)]
    Train {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Snippet helpers (local `vox-package` store).
    Snippet {
        #[command(subcommand)]
        cmd: crate::commands::extras::snippet_cli::SnippetCli,
    },
    /// ARS skill registry + promote / context (`vox skill`).
    #[cfg(feature = "ars")]
    Skill {
        #[command(subcommand)]
        cmd: crate::commands::extras::skill_cmd::SkillCmd,
    },
    /// Gamification: profile, companions, quests, and battle simulations. `ludus` alias retained.
    #[cfg(feature = "extras-ludus")]
    #[command(name = "gamify", visible_alias = "ludus")]
    Ludus {
        /// Subcommand.
        #[command(subcommand)]
        cmd: crate::commands::extras::ludus_cli::LudusCli,
    },
    /// Deploy from `Vox.toml` `[deploy]` (OCI build/push, compose, Kubernetes, or bare-metal SSH).
    Deploy {
        #[command(flatten)]
        args: cli_args::DeployArgs,
    },
    /// Manage OCI containers: build/run the current project with resource limits.
    Container {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::container::ContainerAction,
    },
    /// Advanced package manager / registry commands (`search`, `publish`, `vendor`, …).
    Pm {
        #[command(subcommand)]
        cmd: commands::pm::PmCli,
    },
    /// Python bridge environment (`vox py sync`, `vox py doctor`).
    Py {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::py::PyCmd,
    },
    /// Agentic Planning & GSD (Get Shit Done) workflow tools (`vox plan` / `vox gsd`).
    #[command(visible_alias = "gsd")]
    Plan {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::plan::PlanCmd,
    },
    /// LLM-native context and prompt generation tools (`vox llm prompt`)
    Llm {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::llm::LlmCmd,
    },
    /// Unified localization status and delta translation sync (`vox l10n status|sync`).
    L10n {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::l10n::L10nCmd,
    },
    /// Generate Vox code from a natural-language prompt using the MENS inference model.
    Generate {
        #[command(flatten)]
        args: cli_args::GenerateArgs,
    },
    /// Vox Visus: Voice of Vision. Agentic GUI visual intelligence and bug detection.
    #[cfg(feature = "dei")]
    Visus {
        #[command(subcommand)]
        cmd: commands::visus::VisusCmd,
    },
    /// Launch the native Vox Axis (Axis) GUI — the Vox GUI under its product brand.
    /// Alias: `vox axis`. Use `--command <view>` to open directly to a surface (e.g. 'catalog', 'flow').
    #[cfg(feature = "gui")]
    #[command(visible_alias = "axis")]
    Gui {
        #[command(flatten)]
        args: cli_args::GuiArgs,
    },
    /// Toolchain upgrade: `--source release` (checksums.txt binary) or `--source repo` (git + `cargo install --locked`); never edits `Vox.toml` / `vox.lock`.
    Upgrade {
        #[command(flatten)]
        args: cli_args::UpgradeToolchainArgs,
    },
    /// Scaffold a new Vox project (`Vox.toml`, `src/main.vox`, `.vox_modules/`, or `<name>.skill.md`).
    Init {
        /// Project / package name (defaults to current directory name).
        name: Option<String>,
        /// Package kind: `application`, `skill`, `agent`, `workflow`, `chatbot`, `library`, …
        #[arg(long)]
        kind: Option<String>,
        /// Application template: `chatbot`, `dashboard`, or `api` (with `--kind application` or default).
        #[arg(long)]
        template: Option<String>,
        /// Also initialize the universal Vox harness (`VOX.md`, `AGENTS.md`, `.voxignore`, `.well-known/llms.txt`, `docs/wiki/`, `.vox/`).
        #[arg(long)]
        harness: bool,
    },
    /// Scaffold a new Vox application from opinionated presets (`vox new web`)
    New {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::new::NewCmd,
    },
    /// Scaffold and immediately run a temporary Vox project (`vox play`)
    Play {
        #[command(flatten)]
        args: cli_args::PlayArgs,
    },
    /// Automatically repair syntax and type errors in a `.vox` file via LLM (`vox repair`)
    Repair {
        #[command(flatten)]
        args: cli_args::RepairArgs,
    },
    /// Source migrations for React interop / retired web syntax (`migrate web`, …).
    Migrate {
        #[command(subcommand)]
        cmd: commands::migrate::MigrateCmd,
    },
    /// Start the Vox MCP (Model Context Protocol) server
    Mcp {
        /// Capability profile ids (comma-separated), e.g. `models,knowledge`. Default: `VOX_PROFILE`, then `~/.vox/config.toml`, then `dev`.
        #[arg(long, value_name = "IDS")]
        profile: Option<String>,
    },
    /// Run the Vox daemon + HTTP gateway headless (no stdio), scoped to a capability profile
    Serve {
        /// Capability profile ids (comma-separated), e.g. `orchestrator,knowledge,mesh`. Default: `VOX_PROFILE`, then `~/.vox/config.toml`, then `dev`.
        #[arg(long, value_name = "IDS")]
        profile: Option<String>,
        #[command(flatten)]
        network: crate::commands::serve_network::ServeNetworkArgs,
    },
    /// Export the Vox language grammar in various formats for MENS training.
    Grammar {
        /// Arguments.
        #[command(flatten)]
        args: commands::grammar::GrammarParams,
    },
    /// Check, format, render, export and import VoxDiagram diagrams from a file or stdin
    Diagram {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::diagram::DiagramCmd,
    },
    /// Start the Vox Language Server
    Lsp,
    /// Interactive shell or PowerShell AST exec-policy check (`shell check`, `shell repl`).
    Shell {
        /// Subcommand (default: `repl`).
        #[command(subcommand)]
        cmd: Option<commands::runtime::shell::ShellCmd>,
    },
    /// Interactive Vox expression REPL (read-eval-print loop).
    Repl,
    /// Codex / Arca database tools (verify, legacy JSONL export/import)
    Codex {
        /// Subcommand.
        #[command(subcommand)]
        cmd: CodexCmd,
    },
    /// Manage the Vox attention-budgeting system and A2A thresholds.
    #[cfg(feature = "dei")]
    Attention {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::attention::AttentionCommand,
    },
    /// Repository discovery status, catalog (`.vox/repositories.yaml`), and cross-repo queries.
    Repo {
        /// Run an OpenWiki action (`init`, `build`, `status`, `diff`) for the active repository.
        #[arg(long)]
        wiki: Option<String>,
        /// Persist updated OpenWiki files when used with `--wiki build`.
        #[arg(long)]
        write: bool,
        /// Subcommand (`Option` so bare `vox repo` defaults to status in dispatch).
        #[command(subcommand)]
        cmd: Option<commands::repo::RepoCmd>,
    },
    /// Local VoxDB: schema, samples, research ingest, preferences
    Db {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::db_cli::DbCli,
    },
    /// Hybrid retrieval over memory logs and project DB (`memory search`).
    Memory {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::memory_cli::MemoryCmd,
    },
    /// Manage the `.vox/repositories.yaml` cross-repo catalog.
    Catalog {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::catalog::CatalogCmd,
    },
    /// Vox Scientia — research / capability map facade (delegates to `vox db` tools)
    Scientia {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::scientia::ScientiaCmd,
    },
    /// Manage the DEI (Distributed Execution Intelligence) orchestrator.
    #[cfg(feature = "dei")]
    #[command(visible_alias = "orchestrator")]
    Dei {
        /// Subcommand.
        #[command(subcommand)]
        cmd: crate::commands::dei::DeiCli,
    },
    /// OpenClaw / ClawHub gateway (skill import, approvals); requires `--features ars`
    #[cfg(feature = "ars")]
    #[command(visible_alias = "oc", hide = true)]
    Openclaw {
        /// Action.
        #[command(subcommand)]
        action: commands::openclaw::OpenClawAction,
    },
    /// Manage and inspect Vox safety, coherence, and agent guardrails.
    #[cfg(feature = "dei")]
    Safety {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::safety::SafetyCommand,
    },
    /// Run quality-gate checks from `contracts/ci/check-targets.v1.yaml` (`vox audit`).
    Audit {
        /// Arguments.
        #[command(flatten)]
        args: commands::audit::AuditArgs,
    },
    /// CI guards: manifest, SSOT checks, feature matrix, doc inventory (no shell/Python required).
    Ci {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::ci::CiCmd,
    },
    /// Export or delete local session training trace events (`vox learner`).
    Learner {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::learner::LearnerCmd,
    },
    /// Manage models: discovery, scoreboard, and explainability (`vox model`).
    #[command(name = "model", visible_alias = "models")]
    Model {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::model::ModelCmd,
    },

    /// Evaluate the harness itself (not a model) against a golden task set
    /// with a pass^k multi-sample gate (`vox harness eval`).
    Harness {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::harness::HarnessCmd,
    },

    /// Send one message through the harness's chat pipeline and print the reply (`vox chat`).
    Chat {
        /// Arguments.
        #[command(flatten)]
        args: commands::chat::ChatArgs,
    },

    /// Workspace drift and pattern-repetition linter.
    #[command(name = "drift-check")]
    DriftCheck {
        #[command(flatten)]
        args: commands::drift_check::DriftCheckArgs,
    },

    /// Unified research operations: infrastructure (up/down/status), eval harness, and `run` (`run_research`).
    Research {
        /// Subcommand.
        #[command(subcommand)]
        cmd: vox_cli_research::ResearchCmd,
    },

    /// Knowledge base: retrieval eval, index status and reindex (`vox kb eval|status|reindex`).
    Kb {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::kb::KbCmd,
    },

    /// CodeRabbit batch PRs + ingest (`--features coderabbit`).
    #[cfg(feature = "coderabbit")]
    Review {
        /// Subcommand.
        #[command(subcommand)]
        cmd: vox_cli_review::ReviewCli,
    },
    /// Emergency stop the orchestrator (MCP/daemon local stop request)
    Stop {
        /// Reason for stopping
        reason: Option<String>,
    },
    /// ML/AI domain: train, serve, probe (Delegated to `vox-ml-cli`).
    #[command(
        name = "mens",
        long_about = "ML/AI domain: train, serve, probe (Delegated to `vox-ml-cli`).\n\nQuick-start:\n  vox mens train   — run MENS fine-tuning on the current corpus\n  vox mens serve   — launch the local inference endpoint\n  vox mens probe   — run eval probes against the live model"
    )]
    Mens {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Mesh coordination: join, status, admin (Delegated to `vox-ml-cli`).
    #[command(name = "populi")]
    Populi {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Peer pairing & mesh trust allowlist (Delegated to `vox-ml-cli`, ADR-047).
    #[command(name = "mesh")]
    Mesh {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Manage pending HITL approvals and per-repo tool allowlist (CLI twin for ApprovalsView).
    Approvals {
        #[command(flatten)]
        args: commands::approvals::ApprovalsArgs,
    },
    /// Manage Hopper queue tasks (CLI twin for TasksView).
    Tasks {
        #[command(flatten)]
        args: commands::tasks::TasksArgs,
    },
    /// Show repository status summary (`vox repo status`).
    Status {
        /// Emit compact JSON.
        #[arg(long)]
        json: bool,
    },
    /// Speech-to-Code: transcribe, listen (Delegated to `vox-ml-cli`). `oratio` alias retained.
    #[command(name = "speech", visible_alias = "oratio")]
    Oratio {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Optional telemetry upload queue (local spool + explicit upload; ADR 023).
    Telemetry {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::telemetry::TelemetryCmd,
    },

    /// Insta snapshot helpers: detect and clean up orphaned `.snap` files (`vox snapshot orphans [--clean]`).
    Snapshot {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::snapshot::SnapshotCmd,
    },

    /// Undo an operation recorded in the live vox-orchestrator-d daemon's operation log (requires a running daemon).
    Rollback {
        /// Optional specific task or transaction ID to roll back.
        #[arg(long)]
        id: Option<String>,
    },

    /// Workflow introspection: dry-run schedule preview and analysis (P1-T8).
    Workflow {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::workflow::WorkflowCmd,
    },

    /// Dispatch-time routing preview — project what the dispatcher would do (P2-T6).
    Dispatch {
        /// Subcommand.
        #[command(subcommand)]
        cmd: commands::dispatch::DispatchCmd,
    },

    /// Headless-capable ratatui terminal UI — block-model shell + AI agent strip.
    ///
    /// Runs under a real terminal, over SSH, or with TERM=dumb (plain-text output).
    /// Ctrl-C exits cleanly.
    Term {
        /// Re-attach to an existing daemon terminal session (defaults to "latest" when bare).
        #[arg(
            long,
            value_name = "SESSION_ID",
            num_args = 0..=1,
            default_missing_value = "latest"
        )]
        attach: Option<String>,
        /// Force an in-process local terminal host instead of connecting to vox-orchestrator-d.
        #[arg(long)]
        local: bool,
    },
    /// Lift a TSX / Svelte 5 / HTML component into canonical VUV v2 `.vox` with compile-time validation.
    #[command(name = "import-ui")]
    ImportUi {
        /// Path to source `.tsx`, `.svelte`, or `.html` file.
        path: std::path::PathBuf,
        /// Optional output `.vox` file path (defaults to stdout).
        #[arg(long, short = 'o')]
        out: Option<std::path::PathBuf>,
        /// Override inferred PascalCase component name.
        #[arg(long)]
        component_name: Option<String>,
        /// Exit non-zero if parse, typeck, or VUV v2 validation emits blocking diagnostics.
        #[arg(long)]
        check: bool,
    },
    /// Extract TypeScript / `.d.ts` / Svelte 5 props and signatures into typed `.vox` `extern` bindings and `.vox.types.json`.
    #[command(name = "import-types")]
    ImportTypes {
        /// Path to `.d.ts`, `.tsx`, `.ts`, `.mjs`, or `.svelte` file.
        path: std::path::PathBuf,
        /// Optional output `.vox` file path (defaults to stdout).
        #[arg(long, short = 'o')]
        out: Option<std::path::PathBuf>,
        /// Optional output `.vox.types.json` metadata path.
        #[arg(long)]
        json_out: Option<std::path::PathBuf>,
        /// Override JS/Svelte import specifier recorded on generated `extern` declarations.
        #[arg(long)]
        module_spec: Option<String>,
    },
}

/// A sink that emits each event as a compact JSON line to stderr.
/// Activated when `VOX_TELEMETRY=debug`. Useful for local development and
/// diagnosing telemetry plumbing without reading the database.
struct StderrDebugSink;

impl vox_telemetry::TelemetryRecorder for StderrDebugSink {
    fn record(&self, event: &vox_telemetry::TelemetryEvent) {
        if let Ok(line) = serde_json::to_string(event) {
            eprintln!("[vox-telemetry:debug] {line}");
        }
    }
}

/// Register the process-wide telemetry sinks.
///
/// `db` is `Some` when the workspace journey DB opened successfully at startup.
pub fn init_telemetry_sinks(db: Option<vox_db::VoxDb>) {
    let cfg = vox_telemetry::TelemetryConfig::from_env();
    init_telemetry_sinks_for(db, &cfg);
}

/// Whether any sink should be registered at all. Pure predicate — split out
/// of [`init_telemetry_sinks_for`] so the gating logic is unit-testable
/// without touching the process-wide global-recorder `OnceLock`.
fn sinks_enabled(cfg: &vox_telemetry::TelemetryConfig) -> bool {
    cfg.enabled
}

/// Whether the local upload spool ([`crate::telemetry_sink::SpoolSink`])
/// should be registered. The spool (ADR 023) exists to feed
/// `vox telemetry upload`, not as a general local event log — registering it
/// regardless of `remote_upload` spooled every event for every command even
/// with remote upload off, growing the queue without bound (8,605 pending
/// files / 34 MB observed in the wild).
fn spool_sink_enabled(cfg: &vox_telemetry::TelemetryConfig) -> bool {
    cfg.enabled && cfg.remote_upload
}

fn spool_sink_enabled_with_consent(
    cfg: &vox_telemetry::TelemetryConfig,
    remote_allowed: bool,
) -> bool {
    spool_sink_enabled(cfg) && remote_allowed
}

/// Sink-selection logic for [`init_telemetry_sinks`], parameterized on an
/// explicit config so it's testable without racing the process-wide
/// `VOX_TELEMETRY` env var / global recorder `OnceLock`.
///
/// Master-off (`VOX_TELEMETRY=off`, org policy, or the user kill switch —
/// see `TelemetryConfig::from_env`) registers no sinks at all, so
/// `record_event!` stays a true no-op rather than silently fanning out to
/// sinks that happened to be wired up before the check ran.
///
/// The [`crate::telemetry_sink::SpoolSink`] is registered only when
/// `cfg.remote_upload` is set: the spool (ADR 023) exists to feed
/// `vox telemetry upload`, not as a general local event log, so spooling
/// every event regardless of upload intent grew the queue without bound
/// (8,605 pending files / 34 MB observed with remote upload off).
fn init_telemetry_sinks_for(db: Option<vox_db::VoxDb>, cfg: &vox_telemetry::TelemetryConfig) {
    use std::sync::Arc;
    use vox_telemetry::{CompositeRecorder, TelemetryRecorder};

    if !sinks_enabled(cfg) {
        return;
    }

    let mut sinks: Vec<Arc<dyn TelemetryRecorder>> = Vec::new();

    if let Some(db) = db {
        sinks.push(Arc::new(vox_db::telemetry_sink::ResearchMetricsSink::new(
            db,
        )));
    }

    if spool_sink_enabled_with_consent(cfg, vox_telemetry::config::is_remote_allowed()) {
        let root = crate::telemetry_spool::spool_root();
        sinks.push(Arc::new(crate::telemetry_sink::SpoolSink::new(
            root.clone(),
        )));

        struct CliSpoolDrainer(std::path::PathBuf);
        #[async_trait::async_trait]
        impl vox_orchestrator::orch_daemon::autonomic_worker::SpoolDrainer for CliSpoolDrainer {
            async fn drain_once(&self) -> anyhow::Result<usize> {
                if !vox_telemetry::config::is_remote_upload_active() {
                    return Ok(0);
                }
                let bearer = std::env::var("VOX_OPS_INGEST_TOKEN")
                    .or_else(|_| std::env::var("VOX_TELEMETRY_UPLOAD_TOKEN"))
                    .ok()
                    .filter(|s| !s.trim().is_empty());
                let endpoints: Vec<String> = match std::env::var("VOX_TELEMETRY_UPLOAD_URL")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                {
                    Some(u) => vec![u.trim().to_string()],
                    None => vec![
                        "https://telemetry.voxlang.org/v1/logs".to_string(),
                        "https://vox-telemetry.178-156-212-19.sslip.io/v1/logs".to_string(),
                    ],
                };
                let mut last_err = None;
                for ep in endpoints {
                    match crate::telemetry_spool::upload_pending_with_account(
                        &self.0,
                        &ep,
                        bearer.as_deref(),
                        None,
                        false,
                    )
                    .await
                    {
                        Ok((ok, _fail)) => return Ok(ok),
                        Err(e) => last_err = Some(e),
                    }
                }
                Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no OTLP endpoints configured")))
            }
        }
        vox_orchestrator::orch_daemon::autonomic_worker::register_global_spool_drainer(Arc::new(
            CliSpoolDrainer(root),
        ));
    }

    // CR-L8 corpus-feedback events sink (P2.1c, ratified 2026-05-15).
    // Filters to the four CR-L8 telemetry variants (LintFinding, LintAutofix,
    // RepairAttempt, RepairOutcome) and persists them to
    // `<cwd>/contracts/reports/corpus-feedback-events/<YYYY-MM-DD>.jsonl`. The
    // `vox audit corpus-feedback` subcommand reads these files to aggregate
    // the quarterly substantive report. Override / disable via
    // `$VOX_CORPUS_FEEDBACK_EVENTS_DIR`. This sink is local-only (never
    // uploaded), so it stays on regardless of `remote_upload`.
    if let Some(root) = crate::telemetry_corpus_feedback_sink::resolve_events_root() {
        sinks.push(Arc::new(
            crate::telemetry_corpus_feedback_sink::CorpusFeedbackJsonlSink::new(root),
        ));
    }

    // Phase D: if VOX_TELEMETRY=debug, also emit every event as JSON to stderr.
    if cfg.debug_to_stderr {
        sinks.push(Arc::new(StderrDebugSink));
    }

    if !sinks.is_empty() {
        vox_telemetry::set_global_recorder(Arc::new(CompositeRecorder::new(sinks)));
    }
}

/// Run the `vox` CLI (parsed from `std::env::args`).
pub async fn run_vox_cli() -> anyhow::Result<()> {
    let root = VoxCliRoot::parse();
    run_vox_cli_from_parsed(root).await
}

/// Run after parsing a [`VoxCliRoot`]: global env hints (`VOX_CLI_*`, `RUST_LOG`), [`init_tracing_for_cli`], then dispatch.
#[allow(unsafe_code)]
pub async fn run_vox_cli_from_parsed(root: VoxCliRoot) -> anyhow::Result<()> {
    // SAFETY: CLI startup is single-threaded before Tokio workers read env vars used by tracing/subcommands.
    unsafe {
        if root.global.json {
            crate::config::set_process_env("VOX_CLI_GLOBAL_JSON", "1");
        }
        if root.global.quiet {
            crate::config::set_process_env("VOX_CLI_QUIET", "1");
        }
        if std::env::var_os("RUST_LOG").is_none() {
            if root.global.verbose > 0 {
                crate::config::set_process_env("RUST_LOG", "debug");
            } else if root.global.quiet {
                crate::config::set_process_env("RUST_LOG", "warn");
            }
        }
    }
    init_tracing_for_cli();
    let telemetry_db = crate::workspace_db::connect_cli_workspace_voxdb_with_overrides(true)
        .await
        .ok();
    init_telemetry_sinks(telemetry_db);
    apply_global_opts(&root.global);
    let is_telemetry_cmd = matches!(root.cmd, Cli::Telemetry { .. });
    let result = cli_dispatch::dispatch_cli(root.cmd, &root.global).await;
    if !is_telemetry_cmd && vox_telemetry::config::is_remote_upload_active() {
        maybe_spawn_background_spool_drain();
    }
    result
}

/// $O(1)$ stat-gated detached CLI background spool flush (`SPOOL-05`).
fn maybe_spawn_background_spool_drain() {
    let root = crate::telemetry_spool::spool_root();
    let state = vox_telemetry_otlp::spool::load_spool_state(&root);
    if state.pending_count_est == 0 {
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let age_secs = if state.oldest_enqueue_unix > 0 {
        now.saturating_sub(state.oldest_enqueue_unix)
    } else {
        0
    };
    if state.pending_count_est < 25 && age_secs < 900 {
        return;
    }
    let backoff_secs = 60u64
        .saturating_mul(1u64 << state.consecutive_failures.min(6))
        .min(3600);
    if state.last_drain_attempt_unix > 0
        && now.saturating_sub(state.last_drain_attempt_unix) < backoff_secs
    {
        return;
    }
    let lock_path =
        vox_orchestrator::orch_daemon::autonomic_worker::AutonomicLeaseLock::default_lock_path();
    if lock_path.is_file() {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe)
            .args(["telemetry", "upload", "--background-quiet"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

pub mod utils;

#[cfg(test)]
mod tests {
    #[test]
    fn mem_limit_module_is_linked() {
        crate::mem_limit::arm(usize::MAX);
    }

    fn cfg(enabled: bool, remote_upload: bool) -> vox_telemetry::TelemetryConfig {
        let mut c = vox_telemetry::TelemetryConfig::default_on();
        c.enabled = enabled;
        c.remote_upload = remote_upload;
        c
    }

    /// Regression: `init_telemetry_sinks` used to ignore the master switch
    /// entirely (only `debug_to_stderr` was ever checked), so
    /// `VOX_TELEMETRY=off` did not stop sinks from being registered.
    #[test]
    fn sinks_disabled_when_master_switch_off() {
        assert!(!super::sinks_enabled(&cfg(false, true)));
        assert!(!super::sinks_enabled(&cfg(false, false)));
    }

    #[test]
    fn sinks_enabled_when_master_switch_on() {
        assert!(super::sinks_enabled(&cfg(true, false)));
    }

    /// Regression: `SpoolSink` was registered unconditionally regardless of
    /// `remote_upload`, spooling every event even with remote upload off
    /// (8,605 pending files / 34 MB observed). The spool (ADR 023) should
    /// only collect events destined for `vox telemetry upload`.
    #[test]
    fn spool_sink_disabled_when_remote_upload_off() {
        assert!(!super::spool_sink_enabled(&cfg(true, false)));
    }

    #[test]
    fn spool_sink_enabled_when_remote_upload_on() {
        assert!(super::spool_sink_enabled(&cfg(true, true)));
    }

    #[test]
    fn spool_sink_disabled_when_master_switch_off_even_if_remote_upload_on() {
        assert!(!super::spool_sink_enabled(&cfg(false, true)));
    }

    #[test]
    fn spool_sink_disabled_when_remote_consent_not_allowed() {
        assert!(!super::spool_sink_enabled_with_consent(
            &cfg(true, true),
            false
        ));
        assert!(super::spool_sink_enabled_with_consent(
            &cfg(true, true),
            true
        ));
    }
}
