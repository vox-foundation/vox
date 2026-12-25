//! DomainMode — copied verbatim from vox-speech `src/refine/mod.rs` for use inside the
//! vox-plugin-oratio cdylib without pulling in the full refine module.

use serde::{Deserialize, Serialize};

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

#[allow(dead_code)] // Verbatim parity mirror of vox-speech::refine::DomainMode; exercised by plugin parity tests.
impl DomainMode {
    /// Canonical snake_case identifier.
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

    /// Parse a domain label (env var, config, or plugin arg).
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

    /// Infer a concrete domain mode from a source file path extension.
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
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" | "svelte" => {
                Some(Self::TypeScript)
            }
            "py" | "pyi" => Some(Self::Python),
            "go" => Some(Self::Go),
            "sh" | "bash" | "zsh" | "ps1" | "nu" => Some(Self::Shell),
            _ => None,
        }
    }

    /// Resolve `Auto` against an active file path and optional workspace baseline domain.
    #[must_use]
    pub fn resolve_with_ide_context(
        self,
        active_file: Option<&str>,
        workspace_default: Option<Self>,
    ) -> Self {
        if self != Self::Auto {
            return self;
        }
        if let Some(path) = active_file
            && let Some(from_file) = Self::from_path(path)
        {
            if from_file == Self::Rust && workspace_default == Some(Self::VoxArch) {
                return Self::VoxArch;
            }
            return from_file;
        }
        match workspace_default {
            Some(Self::Auto) | None => Self::General,
            Some(other) => other,
        }
    }

    /// True when this domain represents code/shell dictation rather than general prose.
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

#[cfg(test)]
mod tests {
    use super::DomainMode;

    #[test]
    fn plugin_domain_mode_has_full_parity_with_vox_speech() {
        for mode in [
            DomainMode::Auto,
            DomainMode::General,
            DomainMode::Code,
            DomainMode::Vox,
            DomainMode::VoxArch,
            DomainMode::Rust,
            DomainMode::TypeScript,
            DomainMode::Python,
            DomainMode::Go,
            DomainMode::Shell,
        ] {
            assert_eq!(DomainMode::from_label(mode.as_str()), Some(mode));
        }
        assert_eq!(DomainMode::from_path("src/main.vox"), Some(DomainMode::Vox));
        assert_eq!(
            DomainMode::from_path("cmd/api/main.go"),
            Some(DomainMode::Go)
        );
        assert_eq!(
            DomainMode::Auto
                .resolve_with_ide_context(Some("src/lib.rs"), Some(DomainMode::VoxArch)),
            DomainMode::VoxArch
        );
        assert_eq!(
            DomainMode::Auto
                .resolve_with_ide_context(Some("app/worker.py"), Some(DomainMode::VoxArch)),
            DomainMode::Python
        );
        assert!(DomainMode::Go.is_code_like());
        assert!(!DomainMode::General.is_code_like());
    }
}
