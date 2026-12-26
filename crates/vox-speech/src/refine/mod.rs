//! Post-processing for transcripts (ITN, cleanup). Heavier rules land here over time.

pub mod llm_correction_prompt;
pub mod rules;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::runtime_config::RefineTunables;
use crate::speaker_profile::SpeakerProfile;

/// Specialization domain for STT rules (`ORATIO-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DomainMode {
    /// Auto-detect from active file path / workspace hints.
    Auto,
    /// General speech domain (default).
    #[default]
    General,
    /// Legacy Rust/code-oriented domain (alias preserved for backwards compatibility).
    Code,
    /// `.vox` application source dictation.
    Vox,
    /// Vox monorepo Rust architecture dictation.
    VoxArch,
    /// External / general Rust dictation.
    Rust,
    /// TypeScript / TSX / JavaScript / Svelte dictation.
    TypeScript,
    /// Python dictation.
    Python,
    /// Go dictation.
    Go,
    /// Shell / CLI dictation.
    Shell,
}

impl DomainMode {
    /// Canonical lowercase wire label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::General => "general",
            Self::Code => "code",
            Self::Vox => "vox",
            Self::VoxArch => "vox_arch",
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::Python => "python",
            Self::Go => "go",
            Self::Shell => "shell",
        }
    }

    /// Parse a domain label (env var, TOML config, MCP argument, or GUI selector).
    #[must_use]
    pub fn from_label(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "general" | "english" | "prose" => Some(Self::General),
            "code" => Some(Self::Code),
            "vox" | "vox_app" | "vox-app" | "vox-lang" | "vox_lang" => Some(Self::Vox),
            "vox_arch" | "vox-arch" | "monorepo" => Some(Self::VoxArch),
            "rust" | "rs" | "rust_external" | "rust-external" => Some(Self::Rust),
            "typescript" | "ts" | "tsx" | "javascript" | "js" | "jsx" | "svelte" => {
                Some(Self::TypeScript)
            }
            "python" | "py" => Some(Self::Python),
            "go" | "golang" => Some(Self::Go),
            "shell" | "sh" | "bash" | "zsh" | "pwsh" | "cli" => Some(Self::Shell),
            _ => None,
        }
    }

    /// Infer dictation domain from a file path extension.
    #[must_use]
    pub fn from_path(path: &str) -> Option<Self> {
        let ext = std::path::Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())?;
        match ext.as_str() {
            "vox" => Some(Self::Vox),
            "rs" => Some(Self::Rust),
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" | "svelte" => {
                Some(Self::TypeScript)
            }
            "py" | "pyi" => Some(Self::Python),
            "go" => Some(Self::Go),
            "sh" | "bash" | "zsh" | "ps1" => Some(Self::Shell),
            _ => None,
        }
    }

    /// Resolve [`DomainMode::Auto`] from active IDE file path or workspace fallback.
    #[must_use]
    pub fn resolve_with_ide_context(
        self,
        active_file: Option<&str>,
        workspace_fallback: Option<Self>,
    ) -> Self {
        if self != Self::Auto {
            return self;
        }
        active_file
            .and_then(Self::from_path)
            .or(workspace_fallback)
            .filter(|m| *m != Self::Auto)
            .unwrap_or(Self::General)
    }

    /// True when this domain applies programming-language symbol/syntax conventions.
    #[must_use]
    pub const fn is_code_like(self) -> bool {
        matches!(
            self,
            Self::Code
                | Self::Vox
                | Self::VoxArch
                | Self::Rust
                | Self::TypeScript
                | Self::Python
                | Self::Go
                | Self::Shell
        )
    }
}
/// Correction aggressiveness profile for deterministic transcript refinement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OratioCorrectionProfile {
    /// Apply only conservative deterministic corrections.
    Conservative,
    /// Balanced profile for command-oriented speech recognition.
    #[default]
    Balanced,
    /// Apply broader normalization and correction rules.
    Aggressive,
}

/// Runtime context for refinement and spelling correction.
#[derive(Debug, Clone, Default)]
pub struct CorrectionContext {
    /// Correction strictness profile.
    pub profile: OratioCorrectionProfile,
    /// Refinement domain for rules (e.g., General, Code).
    pub domain: DomainMode,
    /// Confidence / penalty tunables (defaults match historical hard-coded refine).
    pub refine_tunables: RefineTunables,
    /// Optional domain lexicon to prefer during replacements.
    pub domain_lexicon: HashSet<String>,
    /// Tokens that should never be rewritten.
    pub protected_tokens: HashSet<String>,
    /// Emit debug logs with input payloads and replacement details.
    pub debug_payload: bool,
    /// Speaker Profile dictates rules logic (e.g., dysarthric exceptions).
    pub speaker_profile: SpeakerProfile,
}

impl CorrectionContext {
    /// Build context using resolved runtime refine tunables.
    #[must_use]
    pub fn from_runtime(
        rt: &crate::runtime_config::OratioRuntimeConfig,
        profile: OratioCorrectionProfile,
        debug_payload: bool,
    ) -> Self {
        Self {
            profile,
            domain: rt.asr.domain_mode,
            refine_tunables: rt.refine,
            debug_payload,
            speaker_profile: SpeakerProfile::Standard,
            ..Default::default()
        }
    }
}

/// Trace item for one correction decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectionTrace {
    /// Rule identifier that produced this decision.
    pub rule: String,
    /// Text before the correction.
    pub before: String,
    /// Text after the correction.
    pub after: String,
    /// Why this correction fired.
    pub reason: String,
}

/// Output of transcript refinement.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefineOutput {
    /// Final refined text.
    pub text: String,
    /// Estimated confidence score for the refined output (0.0..=1.0).
    pub confidence: f32,
    /// Detailed correction decisions.
    pub trace: Vec<CorrectionTrace>,
}

/// Run deterministic refinement and spelling correction.
#[must_use]
pub fn refine_transcript(raw: &str, ctx: &CorrectionContext) -> RefineOutput {
    rules::refine_transcript(raw, ctx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_mode_label_and_path_resolution_cover_all_polyglot_domains() {
        assert_eq!(DomainMode::from_label("auto"), Some(DomainMode::Auto));
        assert_eq!(DomainMode::from_label("general"), Some(DomainMode::General));
        assert_eq!(DomainMode::from_label("code"), Some(DomainMode::Code));
        assert_eq!(DomainMode::from_label("vox"), Some(DomainMode::Vox));
        assert_eq!(
            DomainMode::from_label("vox_arch"),
            Some(DomainMode::VoxArch)
        );
        assert_eq!(DomainMode::from_label("rust"), Some(DomainMode::Rust));
        assert_eq!(
            DomainMode::from_label("typescript"),
            Some(DomainMode::TypeScript)
        );
        assert_eq!(DomainMode::from_label("ts"), Some(DomainMode::TypeScript));
        assert_eq!(DomainMode::from_label("python"), Some(DomainMode::Python));
        assert_eq!(DomainMode::from_label("shell"), Some(DomainMode::Shell));
        assert_eq!(DomainMode::from_label("bogus"), None);

        assert_eq!(DomainMode::from_path("src/app.vox"), Some(DomainMode::Vox));
        assert_eq!(DomainMode::from_path("src/lib.rs"), Some(DomainMode::Rust));
        assert_eq!(
            DomainMode::from_path("src/App.tsx"),
            Some(DomainMode::TypeScript)
        );
        assert_eq!(
            DomainMode::from_path("src/worker.py"),
            Some(DomainMode::Python)
        );
        assert_eq!(
            DomainMode::from_path("scripts/build.sh"),
            Some(DomainMode::Shell)
        );

        assert_eq!(
            DomainMode::Auto
                .resolve_with_ide_context(Some("src/worker.py"), Some(DomainMode::Rust)),
            DomainMode::Python
        );
        assert_eq!(
            DomainMode::Auto.resolve_with_ide_context(None, Some(DomainMode::TypeScript)),
            DomainMode::TypeScript
        );
        assert_eq!(
            DomainMode::Vox
                .resolve_with_ide_context(Some("src/worker.py"), Some(DomainMode::Python)),
            DomainMode::Vox
        );
        assert!(DomainMode::Python.is_code_like());
        assert!(!DomainMode::General.is_code_like());
    }
}
