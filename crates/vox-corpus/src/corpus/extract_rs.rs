//! Rust source code corpus extractor for Mens training data.
//!
//! Walks `crates/**/*.rs` and extracts function-level doc comment + signature + body
//! triples as `prompt`/`response` JSONL rows compatible with
//! `vox_tensor::data::TrainingPair`.
//!
//! ## Extraction strategy
//! - **Prompt**: concatenation of `///` doc lines immediately preceding the `pub fn` / `fn`
//!   signature. If no doc is found, a generic imperative template is generated from the
//!   function name and crate category tag.
//! - **Response**: the full function signature + body block (collected by brace-depth tracking).
//! - **Category**: inferred from the file path (`crates/vox-compiler` → `compiler`;
//!   the compiler monolith under `vox-compiler`).
//! - **Minimum body lines**: functions with fewer than `min_body_lines` non-empty body lines
//!   are skipped (avoids training on trivial stubs).
//! - **Test modules**: `#[cfg(test)]` blocks are excluded by default.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde_json::json;

/// Configuration for Rust source extraction.
#[derive(Debug, Clone)]
pub struct ExtractRsConfig {
    /// Root directory to walk (usually the repo root or `crates/`).
    pub root: PathBuf,
    /// Minimum number of non-empty lines inside a function body to include it.
    pub min_body_lines: usize,
    /// When true, skip `#[cfg(test)]` modules and `#[test]` functions.
    pub skip_tests: bool,
    /// Maximum number of pairs to emit (0 = unlimited).
    pub limit: usize,
    /// Minimum quality rating to assign. Rust source pairs always get this value.
    pub default_rating: u8,
}

impl Default for ExtractRsConfig {
    fn default() -> Self {
        Self {
            root: PathBuf::from("crates"),
            min_body_lines: 3,
            skip_tests: true,
            limit: 0,
            default_rating: 4,
        }
    }
}

/// One extracted training pair from Rust source.
#[derive(Debug, Clone)]
pub struct RsTrainingPair {
    /// Source file path (relative to root).
    pub source_path: PathBuf,
    /// Inferred category from crate name.
    pub category: String,
    /// The prompt (doc comment text or generated imperative).
    pub prompt: String,
    /// The full function block (signature + body).
    pub response: String,
    /// Quality rating.
    pub rating: u8,
    /// Estimated difficulty (3-10).
    pub difficulty: u8,
}

impl RsTrainingPair {
    /// Serialize to a JSONL row compatible with `vox_tensor::data::TrainingPair`.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let lane = "rust_context".to_string();
        let task_family = format!("rust_{}", self.category);
        let v = json!({
            "prompt": self.prompt,
            "response": self.response,
            "category": self.category,
            "rating": self.rating,
            "difficulty": self.difficulty,
            "source": self.source_path.display().to_string(),
            "lane": lane,
            "task_family": task_family,
        });
        v.to_string()
    }

    /// Gate this extracted Rust item through [`verify_rust_item_admission`] and convert to
    /// [`crate::training::TrainingRecordV2`] when AST parse and quality checks pass (`CORPUS-03`).
    #[must_use]
    pub fn to_training_record_v2(&self) -> Option<crate::training::TrainingRecordV2> {
        let receipt = verify_rust_item_admission(&self.response);
        if !receipt.passed {
            return None;
        }
        let prov = crate::training::RecordProvenance {
            origin: "repo_rust".to_string(),
            source_id: self.source_path.display().to_string(),
            task_family: self.category.clone(),
            difficulty: self.difficulty,
        };
        Some(crate::training::TrainingRecordV2::new(
            crate::training::SpokeKind::RustWorkspace,
            self.prompt.clone(),
            "You are a Rust systems engineer working in the Vox workspace.",
            self.response.clone(),
            receipt,
            prov,
        ))
    }
}

/// Deterministic Rust item admission oracle (`CORPUS-03`):
/// 1. Parses the snippet with `syn::parse_file` to guarantee valid Rust AST syntax.
/// 2. Rejects unfinished stubs (`todo!`, `unimplemented!`) so Mens never trains on placeholder bodies.
#[must_use]
pub fn verify_rust_item_admission(source: &str) -> crate::training::OracleReceipt {
    use crate::training::{OracleReceipt, SpokeKind};

    let trimmed = source.trim();
    if trimmed.is_empty() {
        return OracleReceipt {
            spoke: SpokeKind::RustWorkspace,
            passed: false,
            stage: "empty_check".to_string(),
            diagnostics: vec!["empty Rust snippet".to_string()],
            exit_code: Some(1),
        };
    }

    if trimmed.contains("todo!(") || trimmed.contains("unimplemented!(") {
        return OracleReceipt {
            spoke: SpokeKind::RustWorkspace,
            passed: false,
            stage: "quality_stub_filter".to_string(),
            diagnostics: vec!["Rust snippet contains todo!/unimplemented! stub macro".to_string()],
            exit_code: Some(1),
        };
    }

    match syn::parse_file(trimmed) {
        Ok(ast) if !ast.items.is_empty() => OracleReceipt {
            spoke: SpokeKind::RustWorkspace,
            passed: true,
            stage: "syn_ast+quality".to_string(),
            diagnostics: Vec::new(),
            exit_code: Some(0),
        },
        Ok(_) => OracleReceipt {
            spoke: SpokeKind::RustWorkspace,
            passed: false,
            stage: "syn_ast".to_string(),
            diagnostics: vec!["Rust snippet parsed to 0 top-level items".to_string()],
            exit_code: Some(1),
        },
        Err(err) => OracleReceipt {
            spoke: SpokeKind::RustWorkspace,
            passed: false,
            stage: "syn_ast".to_string(),
            diagnostics: vec![err.to_string()],
            exit_code: Some(1),
        },
    }
}

/// Infer a corpus category tag from a crate path component.
fn infer_category(path: &Path) -> String {
    // Walk path components to find crate name like `vox-compiler`
    for component in path.components() {
        let s = component.as_os_str().to_string_lossy();
        if s.starts_with("vox-") {
            return s.trim_start_matches("vox-").replace('-', "_").to_string();
        }
    }
    "rust_source".to_string()
}

/// Return true if the line (trimmed) marks the beginning of a `#[cfg(...)]` test attribute
/// (e.g. `#[cfg(test)]`, `#[cfg(all(test, ...))]`, `#[cfg(any(test, ...))]`), excluding `not(test)`.
fn cfg_meta_contains_test(meta: &syn::Meta) -> bool {
    match meta {
        syn::Meta::Path(p) => p.is_ident("test"),
        syn::Meta::List(list) => {
            if list.path.is_ident("not") {
                return false;
            }
            if let Ok(items) = list.parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            ) {
                items.iter().any(cfg_meta_contains_test)
            } else {
                false
            }
        }
        syn::Meta::NameValue(_) => false,
    }
}

fn is_cfg_test_attr(line: &str) -> bool {
    use syn::parse::Parser;
    let t = line.trim();
    if !t.starts_with("#[") {
        return false;
    }
    // Extract just the leading `#[...]` attribute in case code follows on the same line
    // (e.g. `#[cfg(test)] use crate::foo;`).
    let mut bracket_depth = 0usize;
    let mut attr_end = None;
    for (idx, ch) in t.char_indices() {
        if ch == '[' {
            bracket_depth += 1;
        } else if ch == ']' {
            bracket_depth = bracket_depth.saturating_sub(1);
            if bracket_depth == 0 {
                attr_end = Some(idx + 1);
                break;
            }
        }
    }
    let attr_slice = attr_end.map_or(t, |end| &t[..end]);
    if let Ok(attrs) = syn::Attribute::parse_outer.parse_str(attr_slice) {
        for attr in attrs {
            if attr.path().is_ident("cfg")
                && let Ok(inner) = attr.parse_args::<syn::Meta>()
                && cfg_meta_contains_test(&inner)
            {
                return true;
            }
        }
        return false;
    }
    t == "#[cfg(test)]"
        || t.starts_with("#[cfg(test,")
        || t.starts_with("#[cfg(any(test")
        || t.starts_with("#[cfg(all(test")
}

/// Generator output (`*.generated.rs`, `archive/`, `patches/`) and held-out/synthetic corpus
/// benchmark modules are not authored production code, so `extract-rs` must never ingest them.
fn is_generated_rs(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        n.ends_with(".generated.rs")
            || matches!(
                n,
                "v11_heldout_suites.rs"
                    | "v118_powered_suites.rs"
                    | "v11_spoke_corpora.rs"
                    | "rust_bench.rs"
            )
    }) || path.components().any(|c| {
        matches!(
            c.as_os_str().to_str(),
            Some("archive" | "patches" | "bank_v113" | "harness_suites")
        )
    })
}

/// Return true if the line (trimmed) is a test attribute (`#[test]`, `#[tokio::test]`, `#[should_panic]`, etc.).
fn is_test_attr(line: &str) -> bool {
    use syn::parse::Parser;
    let t = line.trim();
    if !t.starts_with("#[") {
        return false;
    }
    if let Ok(attrs) = syn::Attribute::parse_outer.parse_str(t) {
        return attrs.iter().any(|attr| {
            let last_ident = attr.path().segments.last().map(|s| s.ident.to_string());
            matches!(last_ident.as_deref(), Some("test" | "should_panic"))
        });
    }
    t == "#[test]"
        || t.starts_with("#[test]")
        || t.starts_with("#[tokio::test")
        || t.starts_with("#[should_panic")
}

/// Strip trailing `//` line comment outside double/single quoted string literals.
fn strip_rust_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_double = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if in_double && b == b'\\' {
            escaped = true;
            i += 1;
            continue;
        }
        if b == b'"' {
            in_double = !in_double;
            i += 1;
            continue;
        }
        if !in_double && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn syn_file_has_non_test_items(file: &syn::File) -> bool {
    fn attrs_are_test(attrs: &[syn::Attribute]) -> bool {
        attrs.iter().any(|attr| {
            if attr.path().is_ident("cfg")
                && let Ok(meta) = attr.parse_args::<syn::Meta>()
                && cfg_meta_contains_test(&meta)
            {
                return true;
            }
            attr.path()
                .segments
                .last()
                .is_some_and(|s| s.ident == "test" || s.ident == "should_panic")
        })
    }
    file.items.iter().any(|item| match item {
        syn::Item::Fn(it) => !attrs_are_test(&it.attrs),
        syn::Item::Struct(it) => !attrs_are_test(&it.attrs),
        syn::Item::Enum(it) => !attrs_are_test(&it.attrs),
        syn::Item::Type(it) => !attrs_are_test(&it.attrs),
        syn::Item::Trait(it) => !attrs_are_test(&it.attrs),
        syn::Item::Mod(it) => !attrs_are_test(&it.attrs),
        _ => true,
    })
}

/// Extract function-level pairs from a single Rust source file.
pub fn extract_from_file(
    path: &Path,
    config: &ExtractRsConfig,
    category: &str,
) -> anyhow::Result<Vec<RsTrainingPair>> {
    let source = vox_bounded_fs::read_utf8_path_capped(path)
        .with_context(|| format!("read {}", path.display()))?;
    extract_from_source(&source, path, config, category)
}

/// Extract function-level pairs from a Rust source string.
pub fn extract_from_source(
    source: &str,
    path: &Path,
    config: &ExtractRsConfig,
    category: &str,
) -> anyhow::Result<Vec<RsTrainingPair>> {
    let parsed_ast = syn::parse_file(source).ok();
    if config.skip_tests
        && let Some(ref file) = parsed_ast
        && !syn_file_has_non_test_items(file)
    {
        return Ok(Vec::new());
    }

    let lines: Vec<&str> = source.lines().collect();
    let mut pairs = Vec::new();
    let mut in_cfg_test = false;
    let mut cfg_test_depth: i32 = 0;
    let mut cfg_test_saw_brace = false;
    let mut pending_doc: Vec<String> = Vec::new();
    let mut pending_attrs: Vec<&str> = Vec::new();
    let mut pending_is_test = false;
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        // Track #[cfg(test)] block or single-line item entry
        if is_cfg_test_attr(trimmed) && config.skip_tests {
            in_cfg_test = true;
            cfg_test_depth = 0;
            cfg_test_saw_brace = false;
        }

        if in_cfg_test {
            let code_part = strip_rust_line_comment(trimmed).trim();
            for c in code_part.chars() {
                if c == '{' {
                    cfg_test_depth += 1;
                    cfg_test_saw_brace = true;
                } else if c == '}' {
                    cfg_test_depth -= 1;
                }
            }
            if (!cfg_test_saw_brace && code_part.ends_with(';'))
                || (cfg_test_saw_brace && cfg_test_depth <= 0 && code_part.contains('}'))
            {
                in_cfg_test = false;
                cfg_test_depth = 0;
                cfg_test_saw_brace = false;
            }
            i += 1;
            pending_doc.clear();
            pending_attrs.clear();
            pending_is_test = false;
            continue;
        }

        // Accumulate doc comments
        if trimmed.starts_with("///") {
            let doc_text = trimmed.trim_start_matches("///").trim().to_string();
            if !doc_text.is_empty() {
                pending_doc.push(doc_text);
            }
            i += 1;
            continue;
        }

        // Track #[test] / #[should_panic] and preserve non-test attributes on items
        if trimmed.starts_with("#[") {
            if is_test_attr(trimmed) && config.skip_tests {
                pending_is_test = true;
            } else {
                pending_attrs.push(line);
            }
            i += 1;
            continue;
        }

        // Detect function signature lines
        let is_fn_line = trimmed.starts_with("pub fn ")
            || trimmed.starts_with("pub(crate) fn ")
            || trimmed.starts_with("fn ")
            || trimmed.starts_with("pub async fn ")
            || trimmed.starts_with("async fn ");

        let is_type_def = trimmed.starts_with("pub struct ")
            || trimmed.starts_with("pub(crate) struct ")
            || trimmed.starts_with("struct ")
            || trimmed.starts_with("pub enum ")
            || trimmed.starts_with("pub(crate) enum ")
            || trimmed.starts_with("enum ")
            || trimmed.starts_with("pub type ")
            || trimmed.starts_with("pub(crate) type ")
            || trimmed.starts_with("type ")
            || trimmed.starts_with("pub trait ")
            || trimmed.starts_with("pub(crate) trait ")
            || trimmed.starts_with("trait ");

        if is_fn_line || is_type_def {
            // Collect the full block by tracking brace depth
            let block_start = i;
            let mut depth: i32 = 0;
            let mut block_lines: Vec<&str> = Vec::new();
            let mut found_open = false;

            while i < lines.len() {
                let fl = lines[i];
                block_lines.push(fl);

                let code_fl = strip_rust_line_comment(fl).trim();
                // Handle type alias or simple struct with semicolon
                if !found_open && code_fl.ends_with(';') {
                    i += 1;
                    break;
                }

                for c in code_fl.chars() {
                    if c == '{' {
                        depth += 1;
                        found_open = true;
                    } else if c == '}' {
                        depth -= 1;
                    }
                }
                i += 1;
                if found_open && depth <= 0 {
                    break;
                }
            }

            if pending_is_test && config.skip_tests {
                pending_doc.clear();
                pending_attrs.clear();
                pending_is_test = false;
                continue;
            }

            // For functions, enforce min_body_lines. For types, take them all.
            let mut eligible = true;
            if is_fn_line {
                let body_lines: Vec<&&str> = block_lines
                    .iter()
                    .skip(1)
                    .filter(|l| !l.trim().is_empty() && l.trim() != "{" && l.trim() != "}")
                    .collect();
                eligible = body_lines.len() >= config.min_body_lines;
            }

            if eligible {
                let mut full_lines: Vec<&str> =
                    Vec::with_capacity(pending_attrs.len() + block_lines.len());
                full_lines.extend(pending_attrs.iter().copied());
                full_lines.extend(block_lines.iter().copied());
                let response = full_lines.join("\n");
                let kind = if is_fn_line {
                    "function"
                } else if trimmed.contains("struct ") {
                    "struct"
                } else if trimmed.contains("enum ") {
                    "enum"
                } else if trimmed.contains("trait ") {
                    "trait"
                } else {
                    "type"
                };

                // Build prompt from doc or generate imperative
                let prompt = if pending_doc.is_empty() {
                    // Extract name for a generic template
                    let name = extract_block_name(lines[block_start], kind);
                    format!(
                        "Implement the `{name}` {kind} in Rust (Vox crate: `{category}`)",
                        name = name,
                        kind = kind,
                        category = category
                    )
                } else {
                    pending_doc.join(" ")
                };

                pairs.push(RsTrainingPair {
                    source_path: path.to_path_buf(),
                    category: format!("rust_{category}_{kind}"),
                    prompt,
                    response,
                    rating: config.default_rating,
                    difficulty: match block_lines.len() {
                        0..=10 => 3,
                        11..=30 => 5,
                        _ => 8,
                    },
                });

                if config.limit > 0 && pairs.len() >= config.limit {
                    return Ok(pairs);
                }
            }

            pending_doc.clear();
            pending_attrs.clear();
            pending_is_test = false;
            continue;
        }

        // Non-doc, non-attr, non-fn line: flush pending accumulators unless whitespace/comment
        if !trimmed.is_empty() && !trimmed.starts_with("//!") && !trimmed.starts_with("//") {
            pending_doc.clear();
            pending_attrs.clear();
            pending_is_test = false;
        }
        i += 1;
    }

    Ok(pairs)
}

/// Extract the bare identifier name from a definition line using whitespace-tokenized lookup.
fn extract_block_name<'a>(line: &'a str, kind: &'a str) -> &'a str {
    let kw = match kind {
        "function" => "fn",
        "struct" => "struct",
        "enum" => "enum",
        "trait" => "trait",
        "type" => "type",
        _ => "fn",
    };

    let mut iter = line.split_whitespace();
    while let Some(tok) = iter.next() {
        if tok == kw {
            if let Some(next_tok) = iter.next() {
                let end = next_tok
                    .find(|c: char| !c.is_alphanumeric() && c != '_')
                    .unwrap_or(next_tok.len());
                if end > 0 {
                    return &next_tok[..end];
                }
            }
            break;
        }
    }
    kind
}

/// Walk `config.root` recursively and extract pairs from all `.rs` files.
pub fn walk_and_extract(config: &ExtractRsConfig) -> anyhow::Result<Vec<RsTrainingPair>> {
    let mut all = Vec::new();
    walk_dir_rs(&config.root, config, &mut all)?;
    Ok(all)
}

fn walk_dir_rs(
    dir: &Path,
    config: &ExtractRsConfig,
    out: &mut Vec<RsTrainingPair>,
) -> anyhow::Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            // Skip target/, .git/, and similar noise. `_corpus_verify_tmp` is the
            // throwaway crate the rust-authoring verifier spawns; a stale copy
            // (from a killed verify run) must never be ingested as training data.
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(
                name,
                "target" | ".git" | "node_modules" | ".vox" | "_corpus_verify_tmp"
            ) {
                continue;
            }
            walk_dir_rs(&path, config, out)?;
        } else if path.extension().is_some_and(|e| e == "rs") && !is_generated_rs(&path) {
            let category = infer_category(&path);
            match extract_from_file(&path, config, &category) {
                Ok(mut pairs) => {
                    if config.limit > 0 {
                        let remaining = config.limit.saturating_sub(out.len());
                        pairs.truncate(remaining);
                    }
                    out.extend(pairs);
                    if config.limit > 0 && out.len() >= config.limit {
                        return Ok(());
                    }
                }
                Err(e) => {
                    tracing::debug!(path = %path.display(), error = %e, "rs extract skip");
                }
            }
        }
    }
    Ok(())
}

/// Write extracted pairs to a JSONL file (overwriting existing file).
pub fn write_to_jsonl(pairs: &[RsTrainingPair], output: &Path) -> anyhow::Result<usize> {
    use std::io::Write;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(output)
        .with_context(|| format!("open output {}", output.display()))?;
    for pair in pairs {
        writeln!(f, "{}", pair.to_jsonl())?;
    }
    Ok(pairs.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RS: &str = r#"
/// Compute the sum of two integers.
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

/// A no-doc function with multiple body lines.
fn complex(x: u32) -> u32 {
    let y = x * 2;
    let z = y + 1;
    z
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        assert_eq!(2 + 2, 4);
    }
}
"#;

    #[test]
    fn extracts_doc_functions() {
        let cfg = ExtractRsConfig {
            min_body_lines: 1,
            skip_tests: true,
            ..ExtractRsConfig::default()
        };
        let pairs = extract_from_source(SAMPLE_RS, Path::new("vox-test/src/lib.rs"), &cfg, "test")
            .expect("extract");
        assert!(!pairs.is_empty(), "should extract at least one pair");
        let add_pair = pairs.iter().find(|p| p.response.contains("fn add"));
        assert!(add_pair.is_some(), "should have extracted add function");
        assert!(
            add_pair.unwrap().prompt.contains("sum"),
            "prompt should come from doc: {}",
            add_pair.unwrap().prompt
        );
    }

    #[test]
    fn skips_test_module() {
        let cfg = ExtractRsConfig {
            min_body_lines: 1,
            skip_tests: true,
            ..ExtractRsConfig::default()
        };
        let pairs =
            extract_from_source(SAMPLE_RS, Path::new("lib.rs"), &cfg, "test").expect("extract");
        for p in &pairs {
            assert!(
                !p.response.contains("it_works"),
                "should not include test function"
            );
        }
    }

    #[test]
    fn respects_min_body_lines() {
        let cfg = ExtractRsConfig {
            min_body_lines: 4,
            skip_tests: false,
            ..ExtractRsConfig::default()
        };
        let pairs =
            extract_from_source(SAMPLE_RS, Path::new("lib.rs"), &cfg, "test").expect("extract");
        // add() has 1 body line, complex() has 3 — neither meets 4
        assert!(
            pairs.is_empty(),
            "should skip all with min_body_lines=4, got {} pairs",
            pairs.len()
        );
    }

    #[test]
    fn generated_and_vendored_rust_is_excluded() {
        assert!(is_generated_rs(Path::new(
            "crates/vox-research-events/src/schema_types.generated.rs"
        )));
        assert!(is_generated_rs(Path::new(
            "patches/qlora-rs-1.0.5/src/training.rs"
        )));
        assert!(is_generated_rs(Path::new("archive/old/src/lib.rs")));
        assert!(!is_generated_rs(Path::new(
            "crates/vox-publisher/src/archive_run.rs"
        )));
    }

    #[test]
    fn infers_category_from_crate_path() {
        let p = Path::new("crates/vox-compiler/src/parser/grammar.rs");
        assert_eq!(infer_category(p), "compiler");

        let p2 = Path::new("crates/vox-actor-runtime/src/lib.rs");
        assert_eq!(infer_category(p2), "actor_runtime");
    }

    #[test]
    fn generic_prompt_for_no_doc_fn() {
        let src =
            "fn my_helper(x: u32) -> u32 {\n    let a = x + 1;\n    let b = a * 2;\n    b\n}\n";
        let cfg = ExtractRsConfig {
            min_body_lines: 2,
            skip_tests: false,
            ..ExtractRsConfig::default()
        };
        let pairs = extract_from_source(src, Path::new("lib.rs"), &cfg, "core").expect("extract");
        assert!(!pairs.is_empty());
        assert!(
            pairs[0].prompt.contains("my_helper"),
            "generic prompt should contain fn name: {}",
            pairs[0].prompt
        );
        let rec = pairs[0]
            .to_training_record_v2()
            .expect("valid Rust fn should convert to TrainingRecordV2");
        assert!(rec.verify_integrity());
        assert_eq!(rec.spoke, crate::training::SpokeKind::RustWorkspace);
    }

    #[test]
    fn rust_admission_rejects_todo_stubs_and_syntax_errors() {
        let stub = "pub fn incomplete(x: i32) -> i32 {\n    todo!(\"finish later\")\n}";
        assert!(!verify_rust_item_admission(stub).passed);

        let broken = "pub fn broken( -> i32 { 1 }";
        assert!(!verify_rust_item_admission(broken).passed);
    }

    #[test]
    fn handles_cfg_all_test_single_line_use_should_panic_and_whitespace_names() {
        let src = r#"
#[cfg(test)] use std::collections::HashMap;

#[cfg(all(feature = "foo", test))]
mod extra_tests {
    fn helper_inside_cfg() {
        let _ = 1;
        let _ = 2;
        let _ = 3;
    }
}

#[test]
#[should_panic]
fn panicking_test_must_be_skipped() {
    let a = 1;
    let b = 2;
    assert_eq!(a, b);
}

#[must_use]
pub fn   kept_after_cfg_use(x: i32) -> i32 {
    let a = x + 1;
    let b = a * 2;
    b
}
"#;
        let cfg = ExtractRsConfig {
            min_body_lines: 2,
            skip_tests: true,
            ..ExtractRsConfig::default()
        };
        let pairs = extract_from_source(src, Path::new("crates/vox-test/src/lib.rs"), &cfg, "test")
            .expect("extract");
        assert_eq!(
            pairs.len(),
            1,
            "expected only kept_after_cfg_use: {:?}",
            pairs
        );
        assert!(pairs[0].prompt.contains("kept_after_cfg_use"));
        assert!(pairs[0].response.contains("#[must_use]"));
        assert!(!pairs[0].response.contains("panicking_test_must_be_skipped"));
        assert!(!pairs[0].response.contains("helper_inside_cfg"));
    }
}
