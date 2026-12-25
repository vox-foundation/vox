//! Workspace target profile, coding language, spoke routing policy, and deterministic
//! 4-tier turn-context classification (`v12.1`, `DETECT-02..04`).
//!
//! Pure Layer-0 types with zero filesystem I/O so every layer (`vox-orchestrator`,
//! `vox-orchestrator-mcp`, `vox-gui`, `vox-cli`) shares one canonical context decision.

use serde::{Deserialize, Serialize};

/// Canonical developer workspace/turn target profile decoupled from MENS spoke IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceTargetProfile {
    /// Resolve dynamically from active file, prompt cues, and repository fingerprint.
    #[default]
    Auto,
    /// Developing `.vox` application or script files (`vox-lang` spoke eligible).
    VoxApp,
    /// Developing the Vox workspace/compiler/orchestrator Rust monorepo (`vox-arch` spoke eligible).
    VoxArch,
    /// Developing an external/non-Vox Rust codebase (no Vox-monorepo policy bans or `vox-arch` LoRA).
    RustExternal,
    /// TypeScript, JavaScript, TSX, or Svelte codebase.
    TypeScript,
    /// Python codebase.
    Python,
    /// Go codebase.
    Go,
    /// Language-neutral / documentation / general Q&A workspace.
    General,
}

impl WorkspaceTargetProfile {
    /// Parse a GUI/CLI/config label case-insensitively. Returns `None` for unrecognized values.
    #[must_use]
    pub fn from_label(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "vox" | "vox_app" | "vox-app" | "vox_lang" | "vox-lang" => Some(Self::VoxApp),
            "vox_arch" | "vox-arch" | "arch" | "vox_monorepo" | "vox-monorepo" => {
                Some(Self::VoxArch)
            }
            "rust" | "rust_external" | "rust-external" | "rust_ext" | "rust-ext" => {
                Some(Self::RustExternal)
            }
            "ts" | "tsx" | "typescript" | "js" | "javascript" | "svelte" => Some(Self::TypeScript),
            "py" | "python" => Some(Self::Python),
            "go" | "golang" => Some(Self::Go),
            "general" | "polyglot" | "neutral" | "none" => Some(Self::General),
            _ => None,
        }
    }

    /// Canonical snake_case identifier used in JSON/TOML/telemetry contracts.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::VoxApp => "vox_app",
            Self::VoxArch => "vox_arch",
            Self::RustExternal => "rust_external",
            Self::TypeScript => "typescript",
            Self::Python => "python",
            Self::Go => "go",
            Self::General => "general",
        }
    }

    /// Concise human-readable badge label for Axis GUI capsules and provenance pills.
    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::VoxApp => ".vox App",
            Self::VoxArch => "Vox Arch",
            Self::RustExternal => "Rust (Ext)",
            Self::TypeScript => "TypeScript",
            Self::Python => "Python",
            Self::Go => "Go",
            Self::General => "General",
        }
    }

    /// True when the resolved target is a non-Vox-ecosystem language or general coding workspace
    /// where `vox-lang` and `vox-arch` domain LoRA adapters must NOT be preferred.
    #[must_use]
    pub const fn is_foreign_or_general(self) -> bool {
        matches!(
            self,
            Self::RustExternal | Self::TypeScript | Self::Python | Self::Go | Self::General
        )
    }

    /// Default [`CodeLanguage`] implied by this profile when no concrete file extension overrides it.
    #[must_use]
    pub const fn default_language(self) -> CodeLanguage {
        match self {
            Self::VoxApp => CodeLanguage::Vox,
            Self::VoxArch | Self::RustExternal => CodeLanguage::Rust,
            Self::TypeScript => CodeLanguage::TypeScript,
            Self::Python => CodeLanguage::Python,
            Self::Go => CodeLanguage::Go,
            Self::Auto | Self::General => CodeLanguage::General,
        }
    }
}

/// Concrete source language detected for a turn or file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CodeLanguage {
    Vox,
    Rust,
    TypeScript,
    JavaScript,
    Svelte,
    Python,
    Go,
    Shell,
    Markdown,
    #[default]
    General,
}

impl CodeLanguage {
    /// Detect a source language from a file path's extension (case-insensitive).
    #[must_use]
    pub fn from_path(path: &str) -> Option<Self> {
        let trimmed = path.trim();
        let ext = trimmed.rsplit('.').next()?;
        if ext.len() == trimmed.len() || ext.contains('/') || ext.contains('\\') {
            return None;
        }
        match ext.to_ascii_lowercase().as_str() {
            "vox" => Some(Self::Vox),
            "rs" => Some(Self::Rust),
            "ts" | "tsx" | "mts" | "cts" => Some(Self::TypeScript),
            "js" | "jsx" | "mjs" | "cjs" => Some(Self::JavaScript),
            "svelte" => Some(Self::Svelte),
            "py" | "pyi" => Some(Self::Python),
            "go" => Some(Self::Go),
            "sh" | "bash" | "zsh" | "ps1" | "nu" => Some(Self::Shell),
            "md" | "mdx" => Some(Self::Markdown),
            _ => None,
        }
    }

    /// Canonical snake_case string identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Vox => "vox",
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::JavaScript => "javascript",
            Self::Svelte => "svelte",
            Self::Python => "python",
            Self::Go => "go",
            Self::Shell => "shell",
            Self::Markdown => "markdown",
            Self::General => "general",
        }
    }

    /// Human-readable display name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Vox => "Vox",
            Self::Rust => "Rust",
            Self::TypeScript => "TypeScript",
            Self::JavaScript => "JavaScript",
            Self::Svelte => "Svelte",
            Self::Python => "Python",
            Self::Go => "Go",
            Self::Shell => "Shell",
            Self::Markdown => "Markdown",
            Self::General => "General",
        }
    }

    /// True if this language represents executable code (not prose/shell wrapper).
    #[must_use]
    pub const fn is_primary_code_lang(self) -> bool {
        matches!(
            self,
            Self::Vox
                | Self::Rust
                | Self::TypeScript
                | Self::JavaScript
                | Self::Svelte
                | Self::Python
                | Self::Go
        )
    }
}

/// Operator policy controlling how MENS domain spoke LoRAs interact with model routing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpokeRoutingPolicy {
    /// Engage domain spokes only when matched (`VoxApp -> vox-lang`, `VoxArch -> vox-arch`);
    /// exclude mismatched domain LoRAs on foreign/general turns.
    #[default]
    Auto,
    /// Disable domain-language LoRA adapters (`vox-lang`, `vox-arch`, `ui-interop`);
    /// route to unadapted base local or cloud models plus the language-agnostic `harness` spoke.
    BasePlusHarness,
    /// Explicitly pin a specific MENS spoke identifier (e.g., `vox-lang`, `vox-arch`, `harness`, `ui-interop`).
    PinSpoke(String),
}

impl SpokeRoutingPolicy {
    /// Parse a wire/GUI/config string (`"auto"`, `"base_plus_harness"`, `"pin:<spoke>"`).
    #[must_use]
    pub fn from_label(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "auto" | "" => Some(Self::Auto),
            "base_plus_harness" | "base-plus-harness" | "base" | "base_only" | "no_lora" => {
                Some(Self::BasePlusHarness)
            }
            _ => {
                let pin_id = trimmed
                    .strip_prefix("pin:")
                    .or_else(|| trimmed.strip_prefix("pin_spoke:"))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())?;
                Some(Self::PinSpoke(pin_id.to_ascii_lowercase()))
            }
        }
    }

    /// Stable wire representation round-trippable through [`Self::from_label`].
    #[must_use]
    pub fn to_label(&self) -> String {
        match self {
            Self::Auto => "auto".to_string(),
            Self::BasePlusHarness => "base_plus_harness".to_string(),
            Self::PinSpoke(id) => format!("pin:{id}"),
        }
    }
}

/// Which precedence tier produced the [`ResolvedWorkspaceContext`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextDetectionTier {
    ExplicitOverride,
    TurnSignal,
    RepoFingerprint,
    NeutralFallback,
}

impl ContextDetectionTier {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitOverride => "explicit_override",
            Self::TurnSignal => "turn_signal",
            Self::RepoFingerprint => "repo_fingerprint",
            Self::NeutralFallback => "neutral_fallback",
        }
    }
}

/// Layer-0 copyable mirror of repository capability/fingerprint markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RepoContextHints {
    pub is_vox_monorepo: bool,
    pub vox_project: bool,
    pub has_vox_sources: bool,
    pub cargo_workspace: bool,
    pub cargo_package: bool,
    pub node_workspace: bool,
    pub typescript_project: bool,
    pub svelte_project: bool,
    pub python_project: bool,
    pub go_module: bool,
}

/// Inputs to deterministic 4-tier workspace/turn context resolution.
#[derive(Debug, Clone, Copy, Default)]
pub struct TurnContextInput<'a> {
    pub explicit_target: Option<WorkspaceTargetProfile>,
    pub spoke_policy: Option<&'a SpokeRoutingPolicy>,
    pub active_file: Option<&'a str>,
    pub context_files: &'a [String],
    pub open_files: &'a [String],
    pub prompt: &'a str,
    pub repo_hints: RepoContextHints,
}

/// Deterministic resolved workspace/turn context shared by prompts, tools, router, and Oratio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedWorkspaceContext {
    /// Concrete resolved profile (never [`WorkspaceTargetProfile::Auto`]).
    pub target: WorkspaceTargetProfile,
    /// Concrete source language detected for the turn.
    pub language: CodeLanguage,
    /// Effective spoke routing policy.
    pub spoke_policy: SpokeRoutingPolicy,
    /// Preferred domain MENS spoke id when applicable (`vox-lang`, `vox-arch`, or pinned spoke).
    pub preferred_mens_spoke: Option<String>,
    /// Domain MENS spoke ids explicitly excluded so mismatched LoRAs never fire on foreign code.
    pub excluded_mens_spokes: Vec<String>,
    /// Precedence tier that resolved `target`.
    pub detection_tier: ContextDetectionTier,
    /// Short human-readable explanation surfaced in `posture_audit` and GUI provenance pills.
    pub reason: String,
}

impl ResolvedWorkspaceContext {
    /// True when the given MENS spoke/model identifier is excluded by this turn's context policy.
    #[must_use]
    pub fn excludes_mens_model_id(&self, model_id: &str) -> bool {
        if self.excluded_mens_spokes.is_empty() {
            return false;
        }
        let lower = model_id.to_ascii_lowercase().replace('_', "-");
        self.excluded_mens_spokes.iter().any(|excl| {
            let norm = excl.to_ascii_lowercase().replace('_', "-");
            lower.contains(&norm)
                || (norm == "vox-lang" && (lower.contains("vox-gen") || lower.contains("voxlang")))
                || (norm == "vox-arch" && lower.contains("rust-workspace"))
        })
    }
}

/// Resolve the repository's static baseline [`WorkspaceTargetProfile`] from [`RepoContextHints`].
/// Used for day-stable system-prompt framing so per-turn file switches do not bust KV caches.
#[must_use]
pub fn resolve_repo_baseline_profile(hints: RepoContextHints) -> WorkspaceTargetProfile {
    if hints.is_vox_monorepo {
        WorkspaceTargetProfile::VoxArch
    } else if hints.vox_project || hints.has_vox_sources {
        WorkspaceTargetProfile::VoxApp
    } else if hints.cargo_workspace || hints.cargo_package {
        WorkspaceTargetProfile::RustExternal
    } else if hints.typescript_project || hints.svelte_project || hints.node_workspace {
        WorkspaceTargetProfile::TypeScript
    } else if hints.python_project {
        WorkspaceTargetProfile::Python
    } else if hints.go_module {
        WorkspaceTargetProfile::Go
    } else {
        WorkspaceTargetProfile::General
    }
}

fn target_for_code_language(
    lang: CodeLanguage,
    is_vox_monorepo: bool,
) -> Option<WorkspaceTargetProfile> {
    match lang {
        CodeLanguage::Vox => Some(WorkspaceTargetProfile::VoxApp),
        CodeLanguage::Rust => Some(if is_vox_monorepo {
            WorkspaceTargetProfile::VoxArch
        } else {
            WorkspaceTargetProfile::RustExternal
        }),
        CodeLanguage::TypeScript | CodeLanguage::JavaScript | CodeLanguage::Svelte => {
            Some(WorkspaceTargetProfile::TypeScript)
        }
        CodeLanguage::Python => Some(WorkspaceTargetProfile::Python),
        CodeLanguage::Go => Some(WorkspaceTargetProfile::Go),
        CodeLanguage::Shell | CodeLanguage::Markdown | CodeLanguage::General => None,
    }
}

fn dominant_file_language(paths: &[String]) -> Option<(CodeLanguage, &str)> {
    let mut counts: Vec<(CodeLanguage, usize, &str)> = Vec::new();
    for p in paths {
        if let Some(lang) = CodeLanguage::from_path(p)
            && lang.is_primary_code_lang()
        {
            if let Some(entry) = counts.iter_mut().find(|(l, _, _)| *l == lang) {
                entry.1 += 1;
            } else {
                counts.push((lang, 1, p.as_str()));
            }
        }
    }
    if counts.is_empty() {
        return None;
    }
    counts.sort_by_key(|a| std::cmp::Reverse(a.1));
    // Return None on a tie so lower-tier repo fingerprint decides honestly rather than
    // committing arbitrarily to the first attached path.
    if counts.len() >= 2 && counts[0].1 == counts[1].1 {
        return None;
    }
    Some((counts[0].0, counts[0].2))
}

fn contains_word_boundary(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let nbytes = needle.as_bytes();
    if nbytes.is_empty() || nbytes.len() > bytes.len() {
        return false;
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0;
    while i + nbytes.len() <= bytes.len() {
        if &bytes[i..i + nbytes.len()] == nbytes {
            let before_ok = i == 0 || !is_word(bytes[i - 1]);
            let after_ok = i + nbytes.len() == bytes.len() || !is_word(bytes[i + nbytes.len()]);
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Detect unambiguous programming-language cues in a prompt without substring false positives.
#[must_use]
pub fn detect_prompt_language_cue(
    prompt: &str,
    is_vox_monorepo: bool,
) -> Option<(WorkspaceTargetProfile, CodeLanguage, &'static str)> {
    let lower = prompt.to_ascii_lowercase();
    if lower.trim().is_empty() {
        return None;
    }

    // Score each concrete language only on unambiguous markers.
    let mut vox_hits = 0u32;
    let mut vox_arch_hits = 0u32;
    let mut rust_hits = 0u32;
    let mut ts_hits = 0u32;
    let mut svelte_hits = 0u32;
    let mut py_hits = 0u32;
    let mut go_hits = 0u32;

    for cue in [
        ".vox",
        "in vox",
        "write a vox",
        "bare-keyword",
        "@table",
        "@pure",
        "@uses(",
        "vuv v2",
        "vox check",
        "vox run",
    ] {
        if lower.contains(cue) {
            vox_hits += 2;
        }
    }
    for cue in [
        "vox-compiler",
        "vox-orchestrator",
        "vox-crypto",
        "vox-secrets",
        "vox-gui",
        "vox-speech",
        "vox-oratio",
        "layers.toml",
        "clavis",
        "crates/vox-",
    ] {
        if lower.contains(cue) {
            vox_arch_hits += 2;
        }
    }
    for cue in [
        ".rs",
        "in rust",
        "rustc",
        "cargo.toml",
        "cargo test",
        "cargo check",
        "cargo clippy",
        "borrow checker",
        "borrow error",
        "pub fn ",
        "impl ",
    ] {
        let matched = if cue == ".rs" || cue == "in rust" {
            contains_word_boundary(&lower, cue)
        } else {
            lower.contains(cue)
        };
        if matched {
            rust_hits += 2;
        }
    }
    for cue in [
        "svelte", "$state(", "$derived", "$effect(", "$props(", ".svelte",
    ] {
        if lower.contains(cue) {
            svelte_hits += 2;
            ts_hits += 1;
        }
    }
    for cue in [
        "typescript",
        "tsconfig",
        ".tsx",
        ".ts",
        "vitest",
        "pnpm ",
        "next.js",
        "nextjs",
        "react hook",
        "useeffect",
        "usestate",
        "package.json",
    ] {
        if lower.contains(cue) {
            ts_hits += 2;
        }
    }
    for cue in [
        "python",
        "pytest",
        "pyproject.toml",
        "pydantic",
        "fastapi",
        "django",
        "uvicorn",
        ".py",
        "pip install",
        "uv sync",
        "__init__",
    ] {
        if lower.contains(cue) {
            py_hits += 2;
        }
    }
    if contains_word_boundary(&lower, "def") && lower.contains("):") {
        py_hits += 2;
    }
    for cue in [
        "golang",
        "go.mod",
        "goroutine",
        "go test",
        "go build",
        "in go",
        ".go",
    ] {
        if cue == "in go" {
            if contains_word_boundary(&lower, "in go") {
                go_hits += 2;
            }
        } else if lower.contains(cue) {
            go_hits += 2;
        }
    }

    let candidates: [(u32, WorkspaceTargetProfile, CodeLanguage, &'static str); 7] = [
        (
            vox_hits,
            WorkspaceTargetProfile::VoxApp,
            CodeLanguage::Vox,
            "prompt cue: .vox",
        ),
        (
            vox_arch_hits,
            WorkspaceTargetProfile::VoxArch,
            CodeLanguage::Rust,
            "prompt cue: vox architecture",
        ),
        (
            rust_hits,
            if is_vox_monorepo {
                WorkspaceTargetProfile::VoxArch
            } else {
                WorkspaceTargetProfile::RustExternal
            },
            CodeLanguage::Rust,
            "prompt cue: rust",
        ),
        (
            svelte_hits.saturating_mul(2),
            WorkspaceTargetProfile::TypeScript,
            CodeLanguage::Svelte,
            "prompt cue: svelte",
        ),
        (
            ts_hits,
            WorkspaceTargetProfile::TypeScript,
            CodeLanguage::TypeScript,
            "prompt cue: typescript",
        ),
        (
            py_hits,
            WorkspaceTargetProfile::Python,
            CodeLanguage::Python,
            "prompt cue: python",
        ),
        (
            go_hits,
            WorkspaceTargetProfile::Go,
            CodeLanguage::Go,
            "prompt cue: go",
        ),
    ];

    let mut scored: Vec<_> = candidates
        .into_iter()
        .filter(|(score, ..)| *score > 0)
        .collect();
    if scored.is_empty() {
        return None;
    }
    scored.sort_by_key(|a| std::cmp::Reverse(a.0));
    // Require a strict winner so mixed-language prompts (e.g., mentioning `config.py` in a
    // Rust doc) fall through to the repository baseline rather than silently picking by order.
    if scored.len() >= 2 && scored[0].0 == scored[1].0 {
        return None;
    }
    let (_, target, lang, reason) = scored[0];
    Some((target, lang, reason))
}

fn compute_spoke_plan(
    target: WorkspaceTargetProfile,
    language: CodeLanguage,
    policy: &SpokeRoutingPolicy,
    hints: RepoContextHints,
) -> (Option<String>, Vec<String>) {
    match policy {
        SpokeRoutingPolicy::PinSpoke(id) => (Some(id.clone()), Vec::new()),
        SpokeRoutingPolicy::BasePlusHarness => (
            None,
            vec![
                "vox-lang".to_string(),
                "vox-arch".to_string(),
                "ui-interop".to_string(),
            ],
        ),
        SpokeRoutingPolicy::Auto => match target {
            WorkspaceTargetProfile::VoxApp => (Some("vox-lang".to_string()), Vec::new()),
            WorkspaceTargetProfile::VoxArch => {
                (Some("vox-arch".to_string()), vec!["vox-lang".to_string()])
            }
            WorkspaceTargetProfile::TypeScript
                if language == CodeLanguage::Svelte || hints.svelte_project =>
            {
                (None, vec!["vox-lang".to_string(), "vox-arch".to_string()])
            }
            WorkspaceTargetProfile::RustExternal
            | WorkspaceTargetProfile::TypeScript
            | WorkspaceTargetProfile::Python
            | WorkspaceTargetProfile::Go
            | WorkspaceTargetProfile::General
            | WorkspaceTargetProfile::Auto => (
                None,
                vec![
                    "vox-lang".to_string(),
                    "vox-arch".to_string(),
                    "ui-interop".to_string(),
                ],
            ),
        },
    }
}

/// Deterministic 4-tier workspace & turn context classifier (`DETECT-02..04`).
#[must_use]
pub fn resolve_workspace_turn_context(input: &TurnContextInput<'_>) -> ResolvedWorkspaceContext {
    let policy = input.spoke_policy.cloned().unwrap_or_default();
    let hints = input.repo_hints;

    // Tier 0: Explicit user/session/config override (anything other than Auto).
    if let Some(explicit) = input.explicit_target
        && explicit != WorkspaceTargetProfile::Auto
    {
        let lang = input
            .active_file
            .and_then(CodeLanguage::from_path)
            .filter(|l| l.is_primary_code_lang())
            .filter(|l| target_for_code_language(*l, hints.is_vox_monorepo) == Some(explicit))
            .unwrap_or_else(|| explicit.default_language());
        let (preferred_mens_spoke, excluded_mens_spokes) =
            compute_spoke_plan(explicit, lang, &policy, hints);
        return ResolvedWorkspaceContext {
            target: explicit,
            language: lang,
            spoke_policy: policy,
            preferred_mens_spoke,
            excluded_mens_spokes,
            detection_tier: ContextDetectionTier::ExplicitOverride,
            reason: format!("explicit target override: {}", explicit.as_str()),
        };
    }

    // Tier 1a: Active editor file extension.
    if let Some(active) = input.active_file
        && let Some(lang) = CodeLanguage::from_path(active)
        && let Some(target) = target_for_code_language(lang, hints.is_vox_monorepo)
    {
        let (preferred_mens_spoke, excluded_mens_spokes) =
            compute_spoke_plan(target, lang, &policy, hints);
        return ResolvedWorkspaceContext {
            target,
            language: lang,
            spoke_policy: policy,
            preferred_mens_spoke,
            excluded_mens_spokes,
            detection_tier: ContextDetectionTier::TurnSignal,
            reason: format!("active file `{active}` ({})", lang.as_str()),
        };
    }

    // Tier 1b: Mentioned / attached context_files or open_files.
    if let Some((lang, file)) = dominant_file_language(input.context_files)
        .or_else(|| dominant_file_language(input.open_files))
        && let Some(target) = target_for_code_language(lang, hints.is_vox_monorepo)
    {
        let (preferred_mens_spoke, excluded_mens_spokes) =
            compute_spoke_plan(target, lang, &policy, hints);
        return ResolvedWorkspaceContext {
            target,
            language: lang,
            spoke_policy: policy,
            preferred_mens_spoke,
            excluded_mens_spokes,
            detection_tier: ContextDetectionTier::TurnSignal,
            reason: format!("context file `{file}` ({})", lang.as_str()),
        };
    }

    // Tier 1c: Unambiguous language cues in prompt.
    if let Some((target, lang, cue_reason)) =
        detect_prompt_language_cue(input.prompt, hints.is_vox_monorepo)
    {
        let (preferred_mens_spoke, excluded_mens_spokes) =
            compute_spoke_plan(target, lang, &policy, hints);
        return ResolvedWorkspaceContext {
            target,
            language: lang,
            spoke_policy: policy,
            preferred_mens_spoke,
            excluded_mens_spokes,
            detection_tier: ContextDetectionTier::TurnSignal,
            reason: cue_reason.to_string(),
        };
    }

    // Tier 2: Repository fingerprint baseline.
    let baseline = resolve_repo_baseline_profile(hints);
    if baseline != WorkspaceTargetProfile::General {
        let lang = if baseline == WorkspaceTargetProfile::TypeScript && hints.svelte_project {
            CodeLanguage::Svelte
        } else {
            baseline.default_language()
        };
        let (preferred_mens_spoke, excluded_mens_spokes) =
            compute_spoke_plan(baseline, lang, &policy, hints);
        return ResolvedWorkspaceContext {
            target: baseline,
            language: lang,
            spoke_policy: policy,
            preferred_mens_spoke,
            excluded_mens_spokes,
            detection_tier: ContextDetectionTier::RepoFingerprint,
            reason: format!("repository fingerprint: {}", baseline.as_str()),
        };
    }

    // Tier 3: Neutral fallback (never silently defaults to VoxLang).
    let (preferred_mens_spoke, excluded_mens_spokes) = compute_spoke_plan(
        WorkspaceTargetProfile::General,
        CodeLanguage::General,
        &policy,
        hints,
    );
    ResolvedWorkspaceContext {
        target: WorkspaceTargetProfile::General,
        language: CodeLanguage::General,
        spoke_policy: policy,
        preferred_mens_spoke,
        excluded_mens_spokes,
        detection_tier: ContextDetectionTier::NeutralFallback,
        reason: "no language or repository markers detected (general fallback)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_and_spoke_labels_roundtrip() {
        for profile in [
            WorkspaceTargetProfile::Auto,
            WorkspaceTargetProfile::VoxApp,
            WorkspaceTargetProfile::VoxArch,
            WorkspaceTargetProfile::RustExternal,
            WorkspaceTargetProfile::TypeScript,
            WorkspaceTargetProfile::Python,
            WorkspaceTargetProfile::Go,
            WorkspaceTargetProfile::General,
        ] {
            assert_eq!(
                WorkspaceTargetProfile::from_label(profile.as_str()),
                Some(profile)
            );
            assert!(!profile.display_label().is_empty());
        }
        assert_eq!(WorkspaceTargetProfile::from_label("unknown_xyz"), None);

        for policy in [
            SpokeRoutingPolicy::Auto,
            SpokeRoutingPolicy::BasePlusHarness,
            SpokeRoutingPolicy::PinSpoke("vox-lang".to_string()),
        ] {
            assert_eq!(
                SpokeRoutingPolicy::from_label(&policy.to_label()),
                Some(policy)
            );
        }
        assert_eq!(SpokeRoutingPolicy::from_label("pin:"), None);
    }

    #[test]
    fn code_language_from_path_covers_all_supported_extensions() {
        assert_eq!(
            CodeLanguage::from_path("src/app.vox"),
            Some(CodeLanguage::Vox)
        );
        assert_eq!(
            CodeLanguage::from_path("crates/x/src/lib.rs"),
            Some(CodeLanguage::Rust)
        );
        assert_eq!(
            CodeLanguage::from_path("ui/App.tsx"),
            Some(CodeLanguage::TypeScript)
        );
        assert_eq!(
            CodeLanguage::from_path("ui/Card.svelte"),
            Some(CodeLanguage::Svelte)
        );
        assert_eq!(
            CodeLanguage::from_path("api/main.py"),
            Some(CodeLanguage::Python)
        );
        assert_eq!(
            CodeLanguage::from_path("cmd/server.go"),
            Some(CodeLanguage::Go)
        );
        assert_eq!(
            CodeLanguage::from_path("README.md"),
            Some(CodeLanguage::Markdown)
        );
        assert_eq!(CodeLanguage::from_path("Makefile"), None);
    }

    #[test]
    fn hybrid_vox_monorepo_switches_by_active_file_and_prompt() {
        let vox_monorepo = RepoContextHints {
            is_vox_monorepo: true,
            cargo_workspace: true,
            node_workspace: true,
            typescript_project: true,
            ..Default::default()
        };

        // Editing Rust in Vox monorepo -> VoxArch
        let rs_ctx = resolve_workspace_turn_context(&TurnContextInput {
            active_file: Some("crates/vox-orchestrator/src/mode.rs"),
            prompt: "tighten error handling",
            repo_hints: vox_monorepo,
            ..Default::default()
        });
        assert_eq!(rs_ctx.target, WorkspaceTargetProfile::VoxArch);
        assert_eq!(rs_ctx.preferred_mens_spoke.as_deref(), Some("vox-arch"));
        assert!(rs_ctx.excludes_mens_model_id("mens/vox-lang-4b"));

        // Editing .vox in Vox monorepo -> VoxApp
        let vox_ctx = resolve_workspace_turn_context(&TurnContextInput {
            active_file: Some("examples/golden/hello.vox"),
            prompt: "add a query handler",
            repo_hints: vox_monorepo,
            ..Default::default()
        });
        assert_eq!(vox_ctx.target, WorkspaceTargetProfile::VoxApp);
        assert_eq!(vox_ctx.preferred_mens_spoke.as_deref(), Some("vox-lang"));
        assert!(!vox_ctx.excludes_mens_model_id("mens/vox-lang-4b"));

        // Editing TSX in Vox monorepo -> TypeScript (excludes vox-lang & vox-arch!)
        let ts_ctx = resolve_workspace_turn_context(&TurnContextInput {
            active_file: Some("crates/vox-gui/ui/src/App.tsx"),
            prompt: "fix focus management",
            repo_hints: vox_monorepo,
            ..Default::default()
        });
        assert_eq!(ts_ctx.target, WorkspaceTargetProfile::TypeScript);
        assert_eq!(ts_ctx.preferred_mens_spoke, None);
        assert!(ts_ctx.excludes_mens_model_id("mens/vox-lang-4b"));
        assert!(ts_ctx.excludes_mens_model_id("mens/vox-arch-9b"));
    }

    #[test]
    fn foreign_python_and_empty_repos_never_default_to_vox_lang() {
        let py_repo = RepoContextHints {
            python_project: true,
            ..Default::default()
        };
        let py_ctx = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "refactor the auth middleware and go back to simple helpers",
            repo_hints: py_repo,
            ..Default::default()
        });
        assert_eq!(py_ctx.target, WorkspaceTargetProfile::Python);
        assert_eq!(py_ctx.language, CodeLanguage::Python);
        assert_eq!(py_ctx.detection_tier, ContextDetectionTier::RepoFingerprint);
        assert_eq!(py_ctx.preferred_mens_spoke, None);
        assert!(py_ctx.excludes_mens_model_id("mens/vox-lang-4b"));
        assert!(py_ctx.excludes_mens_model_id("mens/vox-arch-9b"));

        let empty_ctx = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "explain how red-black trees rebalance on copy",
            repo_hints: RepoContextHints::default(),
            ..Default::default()
        });
        assert_eq!(empty_ctx.target, WorkspaceTargetProfile::General);
        assert_eq!(
            empty_ctx.detection_tier,
            ContextDetectionTier::NeutralFallback
        );
        assert!(empty_ctx.excludes_mens_model_id("mens/vox-lang-4b"));
    }

    #[test]
    fn explicit_override_and_base_plus_harness_policy_win() {
        let py_repo = RepoContextHints {
            python_project: true,
            ..Default::default()
        };
        let pinned_vox = resolve_workspace_turn_context(&TurnContextInput {
            explicit_target: Some(WorkspaceTargetProfile::VoxApp),
            prompt: "translate this service",
            repo_hints: py_repo,
            ..Default::default()
        });
        assert_eq!(pinned_vox.target, WorkspaceTargetProfile::VoxApp);
        assert_eq!(
            pinned_vox.detection_tier,
            ContextDetectionTier::ExplicitOverride
        );
        assert_eq!(pinned_vox.preferred_mens_spoke.as_deref(), Some("vox-lang"));

        let base_only = SpokeRoutingPolicy::BasePlusHarness;
        let forced_base = resolve_workspace_turn_context(&TurnContextInput {
            explicit_target: Some(WorkspaceTargetProfile::VoxApp),
            spoke_policy: Some(&base_only),
            prompt: "write a .vox actor",
            repo_hints: py_repo,
            ..Default::default()
        });
        assert_eq!(forced_base.preferred_mens_spoke, None);
        assert!(forced_base.excludes_mens_model_id("mens/vox-lang-4b"));
    }

    #[test]
    fn dominant_context_files_and_prompt_ties_behave_honestly() {
        let ts_repo = RepoContextHints {
            typescript_project: true,
            ..Default::default()
        };
        // Majority (2 TS vs 1 Py) picks TypeScript even when the Python file appears first.
        let ctx_majority = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "refactor handler",
            context_files: &[
                "scripts/seed.py".to_string(),
                "src/App.tsx".to_string(),
                "src/api.ts".to_string(),
            ],
            repo_hints: RepoContextHints::default(),
            ..Default::default()
        });
        assert_eq!(ctx_majority.target, WorkspaceTargetProfile::TypeScript);

        // Tie (1 Py vs 1 TS) falls through to repo baseline instead of picking arbitrarily.
        let ctx_tie = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "refactor handler",
            context_files: &["scripts/seed.py".to_string(), "src/App.tsx".to_string()],
            repo_hints: ts_repo,
            ..Default::default()
        });
        assert_eq!(ctx_tie.target, WorkspaceTargetProfile::TypeScript);
        assert_eq!(
            ctx_tie.detection_tier,
            ContextDetectionTier::RepoFingerprint
        );

        // Bare English word "rust" ("the rust color on this diagram") must NOT trigger RustExternal.
        assert_eq!(
            detect_prompt_language_cue("the rust color on this diagram looks wrong", false),
            None
        );

        // Tied cross-language prompt cues return None so repo baseline decides.
        assert_eq!(
            detect_prompt_language_cue("config.py is referenced by rustc", false),
            None
        );
    }
}
