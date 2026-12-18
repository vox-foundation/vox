//! `vox grammar export` — emit the Vox language grammar in multiple formats.

use clap::Parser;
use std::path::PathBuf;
use vox_grammar_export::{GrammarExportConfig, GrammarFormat};

/// Export the Vox language grammar for MENS training or constrained inference.
#[derive(Parser, Debug)]
pub struct GrammarParams {
    /// Format to export: ebnf | gbnf | lark | json-schema.
    #[arg(short, long, default_value = "ebnf")]
    format: String,
    /// Optional path to write the grammar output (defaults to stdout).
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Pin the grammar engine version (e.g. `llama.cpp>55abc39`, `vllm>=0.35.0`).
    #[arg(long)]
    engine_version_pin: Option<String>,
    /// Opt in to GBNF export for CVE-2026-2069-patched llama.cpp / engines.
    #[arg(long)]
    allow_patched_gbnf: bool,
}

fn build_config(params: &GrammarParams, format: GrammarFormat) -> GrammarExportConfig {
    GrammarExportConfig {
        format,
        engine_version_pin: params.engine_version_pin.clone(),
        allow_patched_gbnf_llama_cpp: params.allow_patched_gbnf,
        ..GrammarExportConfig::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_feed_export_config() {
        let p = GrammarParams::parse_from([
            "grammar",
            "--engine-version-pin",
            "vllm>=0.35.0",
            "--allow-patched-gbnf",
        ]);
        let c = build_config(&p, GrammarFormat::Gbnf);
        assert_eq!(c.engine_version_pin.as_deref(), Some("vllm>=0.35.0"));
        assert!(c.allow_patched_gbnf_llama_cpp);
    }
}

pub fn handle(params: GrammarParams) {
    let format = match params.format.to_lowercase().as_str() {
        "ebnf" => GrammarFormat::Ebnf,
        "gbnf" => GrammarFormat::Gbnf,
        "lark" => GrammarFormat::Lark,
        "json-schema" | "json_schema" | "jsonschema" => GrammarFormat::JsonSchema,
        "ssot-markdown" | "ssot" => GrammarFormat::SsotMarkdown,
        other => {
            eprintln!(
                "Unknown grammar format: '{other}'. Valid formats: ebnf, gbnf, lark, json-schema, ssot-markdown."
            );
            std::process::exit(1);
        }
    };

    let config = build_config(&params, format);

    let result = match vox_grammar_export::export(&config) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("Error exporting grammar: {e}");
            std::process::exit(1);
        }
    };

    match params.output {
        None => println!("{}", result.grammar_text),
        Some(path) => {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)
                        .unwrap_or_else(|e| eprintln!("Warning: could not create dirs: {e}"));
                }
            }
            std::fs::write(&path, result.grammar_text.as_bytes()).unwrap_or_else(|e| {
                eprintln!("Failed to write grammar to {}: {e}", path.display());
                std::process::exit(1);
            });
            eprintln!(
                "Exported {} grammar ({} rules) to {}",
                config.format.as_str(),
                result.rule_count,
                path.display()
            );
        }
    }
}
