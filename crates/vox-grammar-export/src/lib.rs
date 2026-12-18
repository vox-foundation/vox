//! Grammar export schema + manifest types (TextMate, tree-sitter, EBNF targets).

use semver::Version;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Supported grammar export formats.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum GrammarFormat {
    /// ISO EBNF (Extended Backus-Naur Form) — authoritative.
    Ebnf,
    /// GBNF for GGML constrained sampling (left-recursion free).
    Gbnf,
    /// JSON Schema draft-2020-12 for VoxAstNode.
    JsonSchema,
    /// Lark grammar for Python-native bridge integrations.
    Lark,
    /// Tree-sitter grammar (reserved for future use).
    TreeSitterGrammar,
    /// Canonical GRAMMAR_SSOT.md markdown.
    SsotMarkdown,
    /// XGrammar-2 for high-integrity constrained inference.
    XGrammar2,
}

impl GrammarFormat {
    /// Human-readable lowercase format name.
    pub fn as_str(&self) -> &'static str {
        match self {
            GrammarFormat::Ebnf => "ebnf",
            GrammarFormat::Gbnf => "gbnf",
            GrammarFormat::JsonSchema => "json-schema",
            GrammarFormat::Lark => "lark",
            GrammarFormat::TreeSitterGrammar => "tree-sitter",
            GrammarFormat::SsotMarkdown => "ssot-markdown",
            GrammarFormat::XGrammar2 => "x-grammar-2",
        }
    }
}

/// Configuration for a grammar export run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrammarExportConfig {
    /// The target format to emit.
    pub format: GrammarFormat,
    /// Semantic version to embed in output.
    pub version: Version,
    /// Include deprecated/legacy constructs in the output.
    pub include_deprecated: bool,
    /// Optional path for MENS training to load grammar from (for gating constrained inference).
    pub grammar_export_path: Option<PathBuf>,
    /// Explicit opt-in to allow GBNF export for CVE-2026-2069-patched llama.cpp / engines.
    #[serde(default)]
    pub allow_patched_gbnf_llama_cpp: bool,
    /// Optional pinned grammar engine version (e.g. `"llama.cpp>55abc39"`, `"vllm>=0.35.0"`).
    #[serde(default)]
    pub engine_version_pin: Option<String>,
}

impl Default for GrammarExportConfig {
    fn default() -> Self {
        Self {
            format: GrammarFormat::Ebnf,
            version: Version::new(0, 4, 0),
            include_deprecated: false,
            grammar_export_path: None,
            allow_patched_gbnf_llama_cpp: false,
            engine_version_pin: None,
        }
    }
}

/// Result of a grammar export operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrammarExportResult {
    /// The emitted grammar text.
    pub grammar_text: String,
    /// Number of top-level named constructs.
    pub construct_count: usize,
    /// Number of grammar rules/productions.
    pub rule_count: usize,
    /// Version string embedded in output.
    pub version: String,
    /// SHA256 hash of the emitted grammar.
    pub grammar_hash: String,
}

pub mod compact_prompt;
pub mod ebnf;
pub mod gbnf;
pub mod grammar_ir;
pub mod json_schema;
pub mod language_surface;
pub mod lark;
pub mod schema_compile;
pub mod ssot_markdown;
pub mod versioning;
pub mod x_grammar_2;

/// Validate that an engine version pin is patched against CVE-2026-2069 (GBNF ReDoS)
/// and safe for constrained grammar execution.
#[must_use]
pub fn validate_cve_safe_grammar_engine(engine_version_pin: Option<&str>) -> bool {
    let Some(raw) = engine_version_pin else {
        return false;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii() && !c.is_ascii_control())
    {
        return false;
    }
    let normalized = trimmed.to_ascii_lowercase();
    if normalized.starts_with("ollama") {
        return false;
    }

    if let Some(rest) = normalized.strip_prefix("llama.cpp") {
        return validate_llama_cpp_pin(rest);
    }

    if let Some(rest) = normalized.strip_prefix("vllm") {
        return check_semver_min(rest, Version::new(0, 35, 0));
    }
    if let Some(rest) = normalized.strip_prefix("sglang") {
        return check_semver_min(rest, Version::new(1, 0, 0));
    }
    if let Some(rest) = normalized.strip_prefix("mlx-lm") {
        return check_semver_min(rest, Version::new(0, 32, 2));
    }
    if let Some(rest) = normalized
        .strip_prefix("llguidance")
        .or_else(|| normalized.strip_prefix("xgrammar2"))
        .or_else(|| normalized.strip_prefix("xgrammar"))
    {
        return check_semver_min(rest, Version::new(0, 1, 0));
    }

    false
}

fn split_constraint(rest: &str) -> Option<(bool, &str)> {
    let rest = rest.trim_start_matches(' ');
    let (strict_gt, ver_raw) = if let Some(v) = rest.strip_prefix(">=") {
        (false, v)
    } else if let Some(v) = rest.strip_prefix('>') {
        (true, v)
    } else {
        return None;
    };
    let ver = ver_raw.trim_start_matches(' ');
    if ver.is_empty() || !ver.chars().all(|c| c.is_ascii_graphic()) {
        return None;
    }
    Some((strict_gt, ver))
}

fn validate_llama_cpp_pin(rest: &str) -> bool {
    let Some((strict_gt, ver)) = split_constraint(rest) else {
        return false;
    };

    // Strict post-commit floor for the canonical unpatched baseline `55abc39`.
    if strict_gt && (ver == "55abc39" || ver.starts_with("55abc39+")) {
        return true;
    }

    // Explicit allowlisted post-PR#18993 commit/tag markers.
    if ver == "post-55abc39"
        || ver.starts_with("post-55abc39+")
        || ver == "pr-18993"
        || ver.starts_with("pr-18993+")
    {
        return true;
    }

    // Explicit build number `b<N>` requiring N >= 4500 (PR #18993 patched build floor).
    if let Some(after_b) = ver.strip_prefix('b') {
        let digits = after_b.split('+').next().unwrap_or("");
        if !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && let Ok(build_num) = digits.parse::<u64>()
        {
            return build_num >= 4500;
        }
    }

    false
}

fn check_semver_min(constraint: &str, min_ver: Version) -> bool {
    let Some((strict_gt, ver_str)) = split_constraint(constraint) else {
        return false;
    };
    let ver_str = ver_str.strip_prefix('v').unwrap_or(ver_str);
    let Ok(parsed) = Version::parse(ver_str) else {
        return false;
    };
    if !parsed.pre.is_empty() {
        return false;
    }
    if strict_gt {
        parsed > min_ver
    } else {
        parsed >= min_ver
    }
}

/// Dispatch grammar export to the appropriate emitter based on `config.format`.
pub fn export(config: &GrammarExportConfig) -> anyhow::Result<GrammarExportResult> {
    let grammar_text = match config.format {
        GrammarFormat::Ebnf => ebnf::emit_ebnf(),
        GrammarFormat::Gbnf => {
            if config.allow_patched_gbnf_llama_cpp
                && validate_cve_safe_grammar_engine(config.engine_version_pin.as_deref())
            {
                gbnf::emit_gbnf()
            } else {
                return Err(anyhow::anyhow!(
                    "GBNF format is DEPRECATED due to CVE-2026-2069 (ReDoS vulnerability in recursive rule expansion). \
                     Please migrate to XGrammar-2 or Lark for constrained sampling."
                ));
            }
        }
        GrammarFormat::JsonSchema => json_schema::emit_json_schema(),
        GrammarFormat::Lark => lark::emit_lark(),
        GrammarFormat::TreeSitterGrammar => {
            return Err(anyhow::anyhow!(
                "Tree-sitter grammar generation is not yet implemented (Wave 3 backlog)."
            ));
        }
        GrammarFormat::SsotMarkdown => ssot_markdown::emit_ssot_markdown(),
        GrammarFormat::XGrammar2 => x_grammar_2::emit_x_grammar_2(),
    };
    let rule_count = grammar_text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('/') && !l.starts_with("(*"))
        .count();
    Ok(GrammarExportResult {
        construct_count: rule_count,
        rule_count,
        version: config.version.to_string(),
        grammar_hash: versioning::compute_ebnf_hash(),
        grammar_text,
    })
}

/// Check that the grammar crate version matches the compiler crate version.
pub fn grammar_version_matches_compiler(version: &Version) -> bool {
    if let Ok(compiler_version) = Version::parse(env!("CARGO_PKG_VERSION")) {
        version == &compiler_version
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_str_names_every_format() {
        let cases = [
            (GrammarFormat::Ebnf, "ebnf"),
            (GrammarFormat::Gbnf, "gbnf"),
            (GrammarFormat::JsonSchema, "json-schema"),
            (GrammarFormat::Lark, "lark"),
            (GrammarFormat::TreeSitterGrammar, "tree-sitter"),
            (GrammarFormat::SsotMarkdown, "ssot-markdown"),
            (GrammarFormat::XGrammar2, "x-grammar-2"),
        ];
        for (format, name) in cases {
            assert_eq!(format.as_str(), name);
        }
    }

    #[test]
    fn export_ebnf_returns_non_empty_grammar() {
        let result = export(&GrammarExportConfig::default()).expect("ebnf export");
        assert!(!result.grammar_text.trim().is_empty());
        assert!(result.rule_count > 0);
        assert_eq!(result.version, "0.4.0");
    }

    #[test]
    fn grammar_version_matches_own_crate_version_only() {
        let own = Version::parse(env!("CARGO_PKG_VERSION")).expect("crate version");
        assert!(grammar_version_matches_compiler(&own));
        let other = Version::new(own.major + 1, 0, 0);
        assert!(!grammar_version_matches_compiler(&other));
    }

    #[test]
    fn cve_safe_engine_pin_validation() {
        assert!(validate_cve_safe_grammar_engine(Some("llama.cpp>55abc39")));
        assert!(validate_cve_safe_grammar_engine(Some("llama.cpp>=b4500")));
        assert!(validate_cve_safe_grammar_engine(Some("llama.cpp>b4500")));
        assert!(validate_cve_safe_grammar_engine(Some(
            "llama.cpp>=post-55abc39"
        )));
        assert!(validate_cve_safe_grammar_engine(Some(
            "llama.cpp>=pr-18993+fix1"
        )));
        assert!(validate_cve_safe_grammar_engine(Some("vllm>=0.35.0")));
        assert!(validate_cve_safe_grammar_engine(Some("vllm >= 0.35.0")));
        assert!(validate_cve_safe_grammar_engine(Some("sglang>=1.0.0")));
        assert!(validate_cve_safe_grammar_engine(Some("mlx-lm>=0.32.2")));

        assert!(!validate_cve_safe_grammar_engine(None));
        assert!(!validate_cve_safe_grammar_engine(Some(
            "llama.cpp<=55abc39"
        )));
        assert!(!validate_cve_safe_grammar_engine(Some(
            "llama.cpp>=55abc39"
        )));
        assert!(!validate_cve_safe_grammar_engine(Some(
            "llama.cpp>=55abc38"
        )));
        assert!(!validate_cve_safe_grammar_engine(Some("llama.cpp>0")));
        assert!(!validate_cve_safe_grammar_engine(Some("llama.cpp>=b1000")));
        assert!(!validate_cve_safe_grammar_engine(Some(
            "llama.cpp>55abc39\u{200b}"
        )));
        assert!(!validate_cve_safe_grammar_engine(Some(
            "llama.cpp>=pr-18993-evil"
        )));
        assert!(!validate_cve_safe_grammar_engine(Some("vllm<0.35.0")));
        assert!(!validate_cve_safe_grammar_engine(Some("vllm>=0.35.0-rc1")));
        assert!(!validate_cve_safe_grammar_engine(Some("vllm>=0.35.1-rc1")));
        assert!(!validate_cve_safe_grammar_engine(Some("vllm>=0.3 5.0")));
        assert!(!validate_cve_safe_grammar_engine(Some("sglang<1.0.0")));
        assert!(!validate_cve_safe_grammar_engine(Some(
            "sglang>=1.0.0-alpha"
        )));
        assert!(!validate_cve_safe_grammar_engine(Some("mlx-lm>=0.31.0")));
        assert!(!validate_cve_safe_grammar_engine(Some("mlx-lm==0.31.0")));
        assert!(!validate_cve_safe_grammar_engine(Some(
            "mlx-lm>=0.32.2-rc1"
        )));
        assert!(!validate_cve_safe_grammar_engine(Some("ollama_dgpu")));
    }

    #[test]
    fn gbnf_export_gated_by_cve_policy_and_opt_in() {
        let default_gbnf = GrammarExportConfig {
            format: GrammarFormat::Gbnf,
            ..Default::default()
        };
        assert!(export(&default_gbnf).is_err());

        let unpinned_gbnf = GrammarExportConfig {
            format: GrammarFormat::Gbnf,
            allow_patched_gbnf_llama_cpp: true,
            engine_version_pin: Some("llama.cpp<=55abc39".into()),
            ..Default::default()
        };
        assert!(export(&unpinned_gbnf).is_err());

        let patched_gbnf = GrammarExportConfig {
            format: GrammarFormat::Gbnf,
            allow_patched_gbnf_llama_cpp: true,
            engine_version_pin: Some("llama.cpp>55abc39".into()),
            ..Default::default()
        };
        let ok = export(&patched_gbnf).expect("patched GBNF opt-in should succeed");
        assert!(ok.grammar_text.contains("root ::= module"));
    }
}
