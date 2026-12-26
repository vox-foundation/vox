//! LLM prompt generation for Oratio's correction pipeline.

use super::DomainMode;

/// Build the user prompt requesting JSON output for ASR refinement (defaults to Rust/CLI style
/// for backwards compatibility; prefer [`build_llm_correction_prompt_for_domain`]).
#[must_use]
pub fn build_llm_correction_prompt(raw: &str, refined: &str, confidence: f32) -> String {
    build_llm_correction_prompt_for_domain(raw, refined, confidence, DomainMode::Rust)
}

/// Build the user prompt requesting JSON output for ASR refinement tailored to `domain` (`ORATIO-02`).
#[must_use]
pub fn build_llm_correction_prompt_for_domain(
    raw: &str,
    refined: &str,
    confidence: f32,
    domain: DomainMode,
) -> String {
    let framing = match domain {
        DomainMode::Vox => {
            "Normalize this speech-to-text line for a Vox (`.vox`) programming language editor. Preserve file paths, `@` decorators, `Option[T]` / `Result[T]` types, and snake_case identifiers."
        }
        DomainMode::VoxArch => {
            "Normalize this speech-to-text line for the Vox Rust monorepo architecture. Preserve crate paths (`crates/vox-*`), `--flags`, `::` paths, and Rust identifiers."
        }
        DomainMode::Rust | DomainMode::Code => {
            "Normalize this speech-to-text line for a Rust codebase and CLI. Preserve file paths, `--flags`, `::` tokens, and Rust identifiers."
        }
        DomainMode::TypeScript => {
            "Normalize this speech-to-text line for a TypeScript/JavaScript codebase. Preserve file paths, camelCase/PascalCase identifiers, JSX/Svelte tags, and CLI `--flags`."
        }
        DomainMode::Python => {
            "Normalize this speech-to-text line for a Python codebase. Preserve file paths, snake_case identifiers, decorator `@` syntax, and CLI `--flags`."
        }
        DomainMode::Go => {
            "Normalize this speech-to-text line for a Go codebase. Preserve package paths, Go identifiers, `err != nil` idioms, and CLI `--flags`."
        }
        DomainMode::Shell => {
            "Normalize this speech-to-text line for a shell/terminal session. Preserve file paths, `--flags`, environment variables, and command arguments."
        }
        DomainMode::General | DomainMode::Auto => {
            "Normalize this speech-to-text line cleanly for technical writing or general engineering chat. Preserve file paths, identifiers, and CLI `--flags`."
        }
    };
    format!(
        "{framing}\n\n\
Original text:\n{refined}\n\n\
Raw ASR:\n{raw}\n\n\
Deterministic confidence: {confidence}\n\n\
Reply with ONLY compact JSON (no markdown) matching this shape:\n\
{{\"corrected_text\":string,\"confidence\":number between 0 and 1,\"changes\":[{{\"before\":string,\"after\":string}}],\"keep_original\":boolean}}\n"
    )
}

/// The system prompt defining the LLM persona for ASR correction.
#[must_use]
pub fn llm_system_prompt() -> &'static str {
    "You correct ASR transcripts. Output JSON only; booleans lowercase; confidence between 0 and 1 inclusive."
}

/// Check if the LLM output is drastically longer than the raw input.
#[must_use]
pub fn hallucination_guard(llm_out: &str, raw_len: usize) -> Option<String> {
    if llm_out.len() > raw_len * 3 + 20 {
        None
    } else {
        Some(llm_out.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn llm_correction_prompt_varies_honestly_by_domain() {
        let py =
            build_llm_correction_prompt_for_domain("def foo", "def foo", 0.7, DomainMode::Python);
        assert!(py.contains("Python"));
        assert!(!py.contains("Rust CLI"));

        let ts = build_llm_correction_prompt_for_domain(
            "async function bar",
            "async function bar",
            0.7,
            DomainMode::TypeScript,
        );
        assert!(ts.contains("TypeScript"));
        assert!(!ts.contains("Rust CLI"));

        let vox = build_llm_correction_prompt_for_domain(
            "actor worker",
            "actor worker",
            0.7,
            DomainMode::Vox,
        );
        assert!(vox.contains(".vox"));

        let general_prompt = build_llm_correction_prompt_for_domain(
            "hello world",
            "hello world",
            0.7,
            DomainMode::General,
        );
        assert!(!general_prompt.contains("Rust CLI"));
    }
}
