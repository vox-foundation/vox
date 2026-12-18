//! VUV v2 / `vuv_v2_heldout` item loading, comment stripping, and requirement/forbidden
//! scoring helpers extracted from `eval_spoke`.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::eval_spoke::{
    build_engine_wrapped_request, extract_generated_text, extract_generic_fenced_code,
};

pub(crate) const VUV_BENCH_ITEMS: &str = "mens/data/vuv_v2_bench/items.v1.jsonl";
pub(crate) const VUV_HELDOUT_ITEMS: &str = "mens/data/vuv_v2_heldout/items.v1.jsonl";
const VUV_BENCH_FORBIDDEN_SIDECAR: &str = "mens/data/vuv_v2_bench/forbidden.v1.json";

/// One `vuv_v2_bench` / `vuv_v2_heldout` item. `forbidden` names the broken construct
/// a repair item asks to remove; it must not survive in the answer.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct VuvBenchItem {
    pub(crate) id: String,
    pub(crate) family: String,
    pub(crate) prompt: String,
    pub(crate) reference: String,
    pub(crate) training_eligible: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) forbidden: Vec<String>,
}

fn workspace_or_manifest_root() -> Option<PathBuf> {
    vox_corpus::training::contract::find_workspace_root().or_else(|| {
        let candidate = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        candidate.join("Cargo.toml").is_file().then_some(candidate)
    })
}

/// Resolve workspace-relative dataset path (workspace root, manifest root, or cwd).
pub(crate) fn resolve_dataset_path(rel: &str) -> Result<PathBuf> {
    if let Some(root) = workspace_or_manifest_root() {
        let p = root.join(rel);
        if p.is_file() {
            return Ok(p);
        }
    }
    let p = PathBuf::from(rel);
    if p.is_file() {
        return Ok(p);
    }
    bail!("required spoke evaluation dataset not found: {rel}");
}

/// The `suite` a VUV items file reports under: `vuv_v2_bench` only for the bench
/// itself, `vuv_v2_heldout` for the held-out generalization set, so a report on
/// another file never claims or overwrites the active suite's id.
pub(crate) fn vuv_suite_id(items_path: &Path, suite_name: &str) -> String {
    if items_path.ends_with(VUV_BENCH_ITEMS) {
        return "vuv_v2_bench".to_string();
    }
    if items_path.ends_with(VUV_HELDOUT_ITEMS) {
        return "vuv_v2_heldout".to_string();
    }
    let part = |p: Option<&std::ffi::OsStr>| {
        p.map_or_else(String::new, |s| s.to_string_lossy().into_owned())
    };
    format!(
        "{suite_name}@{}/{}",
        part(items_path.parent().and_then(Path::file_name)),
        part(items_path.file_stem())
    )
}

/// The `--vuv-items` file, or `None` when omitted or matching `default_rel`, so
/// only a different file changes the run's report path and checkpoint identity.
pub(crate) fn resolve_vuv_items(
    items: Option<&Path>,
    default_rel: &str,
) -> Result<Option<PathBuf>> {
    let Some(items) = items else {
        return Ok(None);
    };
    let path = resolve_dataset_path(&items.to_string_lossy())?;
    let is_default = resolve_dataset_path(default_rel)
        .ok()
        .and_then(|def| Some(def.canonicalize().ok()? == path.canonicalize().ok()?))
        .unwrap_or(false);
    Ok((!is_default).then_some(path))
}

/// Load a VUV items file. The frozen bench's rows are byte-pinned to their builder
/// (`v11_heldout_suites::build_vuv_v2_bench_items`) and digest, so its forbidden lists
/// live in a `forbidden.v1.json` sidecar next to it (item id -> list); a file without
/// a sidecar (`vuv_v2_heldout`) carries them inline. The bench without its sidecar is
/// an error: it would score repairs with no forbidden check at all.
///
/// When `items_path` is repo-relative and `cwd` differs from the repository root, both
/// the items file and `forbidden.v1.json` fall back to the repository root; explicit
/// non-relative paths (such as isolated test copies) still fail closed if their local
/// sidecar is missing.
pub(crate) fn load_vuv_items(items_path: &Path) -> Result<Vec<VuvBenchItem>> {
    let effective_items_path = if items_path.is_file() {
        items_path.to_path_buf()
    } else if items_path.is_relative() {
        workspace_or_manifest_root()
            .map(|r| r.join(items_path))
            .filter(|p| p.is_file())
            .unwrap_or_else(|| items_path.to_path_buf())
    } else {
        items_path.to_path_buf()
    };

    let raw = vox_bounded_fs::read_utf8_path_capped(&effective_items_path)
        .with_context(|| format!("reading {}", effective_items_path.display()))?;

    let local_sidecar = effective_items_path.with_file_name("forbidden.v1.json");
    let sidecar_path = if local_sidecar.is_file() {
        Some(local_sidecar.clone())
    } else if items_path.is_relative() && effective_items_path.ends_with(VUV_BENCH_ITEMS) {
        workspace_or_manifest_root()
            .map(|r| r.join(VUV_BENCH_FORBIDDEN_SIDECAR))
            .filter(|p| p.is_file())
    } else {
        None
    };

    let mut sidecar: BTreeMap<String, Vec<String>> = if let Some(ref sc_path) = sidecar_path {
        let raw = vox_bounded_fs::read_utf8_path_capped(sc_path)
            .with_context(|| format!("reading {}", sc_path.display()))?;
        serde_json::from_str(&raw).with_context(|| format!("parsing {}", sc_path.display()))?
    } else if effective_items_path.ends_with(VUV_BENCH_ITEMS) {
        bail!(
            "{} is missing; the vuv_v2_bench forbidden lists live there",
            local_sidecar.display()
        );
    } else {
        BTreeMap::new()
    };

    let mut items = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut item: VuvBenchItem = serde_json::from_str(trimmed).with_context(|| {
            format!(
                "parsing vuv_v2_bench line {} in {}",
                idx + 1,
                effective_items_path.display()
            )
        })?;
        if item.training_eligible {
            bail!(
                "held-out vuv_v2_bench item '{}' has training_eligible=true",
                item.id
            );
        }
        if let Some(list) = sidecar.remove(&item.id) {
            item.forbidden.extend(list);
        }
        items.push(item);
    }
    if let Some(id) = sidecar.keys().next() {
        let sc_label = sidecar_path
            .as_deref()
            .unwrap_or(&local_sidecar)
            .display()
            .to_string();
        bail!("{sc_label} names unknown item '{id}'");
    }
    Ok(items)
}

/// Check whether `s` at byte index `i` begins a raw string (`r"..."` or `r#+"..."#+`).
/// Returns `Some(total_byte_len)` if a valid raw string starts at `i`.
fn raw_string_len(s: &str, i: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    if bytes.get(i) != Some(&b'r') {
        return None;
    }
    if i > 0 {
        let prev = s[..i].chars().next_back()?;
        if is_word(prev) {
            return None;
        }
    }
    let mut j = i + 1;
    let mut hashes = 0usize;
    while bytes.get(j) == Some(&b'#') {
        hashes += 1;
        j += 1;
    }
    if bytes.get(j) != Some(&b'"') {
        return None;
    }
    j += 1;
    while j < bytes.len() {
        if bytes[j] == b'"' {
            let mut matched = 0usize;
            while matched < hashes && bytes.get(j + 1 + matched) == Some(&b'#') {
                matched += 1;
            }
            if matched == hashes {
                return Some((j + 1 + hashes) - i);
            }
        }
        j += 1;
    }
    // Unterminated raw string: preserve remainder rather than mis-parsing as comments.
    Some(bytes.len() - i)
}

/// `code` minus line comments, so echoing the question back satisfies nothing: `//` and
/// `#` line comments (the Vox lexer's two comment forms), while preserving `#` inside
/// `"..."` / `'...'` strings, raw strings (`r"..."`, `r#"..."#`), and attribute/directive
/// syntax (`#[...]`, `#![...]`, `#!/...`).
pub(crate) fn without_comments(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let bytes = code.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        // Check raw string literal `r"..."` / `r#"..."#`.
        if let Some(raw_len) = raw_string_len(code, i) {
            out.push_str(&code[i..i + raw_len]);
            i += raw_len;
            continue;
        }
        let ch = code[i..].chars().next().expect("valid UTF-8 char");
        let ch_len = ch.len_utf8();
        if ch == '"' || ch == '\'' {
            let quote = ch;
            out.push(ch);
            i += ch_len;
            let mut escaped = false;
            while i < bytes.len() {
                let sc = code[i..].chars().next().expect("valid UTF-8 char");
                let sc_len = sc.len_utf8();
                out.push(sc);
                i += sc_len;
                if escaped {
                    escaped = false;
                } else if sc == '\\' {
                    escaped = true;
                } else if sc == quote {
                    break;
                }
            }
            continue;
        }
        if code[i..].starts_with("//") {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if ch == '#' {
            let rest = &code[i..];
            // Preserve attributes (`#[...]`, `#![...]`) and shebang directives (`#!/...`).
            if rest.starts_with("#[") || rest.starts_with("#![") || rest.starts_with("#!/") {
                out.push('#');
                i += 1;
                continue;
            }
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        out.push(ch);
        i += ch_len;
    }
    out
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `text` without whitespace, except one space between two word characters, so
/// `radius = "none"` reads `radius="none"` and `fn() { }` reads `fn(){}` while
/// `in tasks {` keeps its word gaps (`in tasks{`).
fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars() {
        if c.is_whitespace() {
            gap = true;
            continue;
        }
        if gap && is_word(c) && out.ends_with(is_word) {
            out.push(' ');
        }
        gap = false;
        out.push(c);
    }
    out
}

/// `term` occurs in `text` with no word character glued to a word-character edge:
/// `row` is not in `arrow`, nor `bg="x"` in `hover_bg="x"`.
fn has_term(text: &str, term: &str) -> bool {
    text.match_indices(term).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + term.len()..].chars().next();
        !(term.starts_with(is_word) && before.is_some_and(is_word))
            && !(term.ends_with(is_word) && after.is_some_and(is_word))
    })
}

/// The `forbidden` strings still present in `code` outside comments, compared
/// whitespace-insensitively ([`squeeze`]) and at attribute boundaries ([`has_term`]).
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn vuv_forbidden_present(forbidden: &[String], code: &str) -> Vec<String> {
    let code = squeeze(&without_comments(code));
    forbidden
        .iter()
        .filter(|f| has_term(&code, &squeeze(f)))
        .cloned()
        .collect()
}

/// What a `vuv_v2_bench` question names that `code` lacks. From each backticked span:
/// every identifier followed by `(` and every `name=value` / `name: value` pair
/// (whitespace-insensitive, at an attribute boundary), or the whole span when it has neither;
/// plus single-quoted terms, and `view:` in a component. Only terms the reference itself
/// contains are required, so a name the question asks to remove is never demanded.
// ponytail: text containment, not an AST check; prose-only asks go unchecked.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn vuv_missing_requirements(prompt: &str, reference: &str, code: &str) -> Vec<String> {
    /// The word ending at byte `end` of `s`, if it starts like an identifier.
    fn word_before(s: &str, end: usize) -> Option<&str> {
        let start = s[..end]
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map(|(i, _)| i)?;
        let word = &s[start..end];
        (!word.starts_with(|c: char| c.is_ascii_digit())).then_some(word)
    }
    /// `name=value` / `name:value` pairs of a [`squeeze`]d span; a value is a
    /// quoted string or a run of token characters such as `[list_x]` or `zinc.950`.
    fn attribute_pairs(span: &str) -> Vec<String> {
        let mut pairs = Vec::new();
        for (i, sep) in span.match_indices(['=', ':']) {
            let Some(name) = word_before(span, i) else {
                continue;
            };
            let rest = &span[i + 1..];
            let value = if let Some(body) = rest.strip_prefix('"') {
                body.find('"').map(|j| &rest[..j + 2])
            } else {
                let n = rest
                    .find(|c: char| !(is_word(c) || "[].-#%".contains(c)))
                    .unwrap_or(rest.len());
                (n > 0).then(|| &rest[..n])
            };
            if let Some(value) = value {
                pairs.push(format!("{name}{sep}{value}"));
            }
        }
        pairs
    }
    // Terms and pairs both match [`squeeze`]d text at word boundaries ([`has_term`]).
    let code = squeeze(&without_comments(code));
    let reference = squeeze(reference);
    let (code, reference) = (code.as_str(), reference.as_str());

    let mut terms: Vec<&str> = Vec::new();
    let mut pairs: Vec<String> = Vec::new();
    for span in prompt.split('`').skip(1).step_by(2) {
        let span = span.trim_matches(['<', '>']);
        let calls: Vec<&str> = span
            .match_indices('(')
            .filter_map(|(i, _)| word_before(span, i))
            .collect();
        let span_pairs = attribute_pairs(&squeeze(span));
        if calls.is_empty() && span_pairs.is_empty() {
            terms.push(span);
        }
        terms.extend(calls);
        pairs.extend(span_pairs);
    }
    // An odd piece between single quotes is a quoted value, unless it is prose
    // between two apostrophes, which the reference will not contain.
    terms.extend(prompt.split('\'').skip(1).step_by(2));
    // A component without `view:` compiles but shows nothing.
    terms.extend(has_term(code, "component").then_some("view:"));

    let mut missing: Vec<String> = Vec::new();
    let mut require = |term: &str, wanted: bool| {
        if wanted && !missing.iter().any(|m| m == term) {
            missing.push(term.to_string());
        }
    };
    for term in terms {
        let t = squeeze(term);
        require(
            term,
            !t.is_empty() && has_term(reference, &t) && !has_term(code, &t),
        );
    }
    for pair in &pairs {
        require(pair, has_term(reference, pair) && !has_term(code, pair));
    }
    missing
}

/// Evaluate `vuv_v2_bench` (or `vuv_v2_heldout`): the answer must pass `verify_vox_admission`
/// and contain what its question names without retaining forbidden constructs.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub fn run_vuv_v2_bench_with_infer(
    items_path: &Path,
    subject: &str,
    max_tokens: usize,
    seed: u64,
    no_prefix_cache: bool,
    limit: Option<usize>,
    infer: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<vox_eval::suite_report::SuiteReport> {
    run_vuv_v2_suite_with_infer(
        "vuv_v2_bench",
        items_path,
        subject,
        max_tokens,
        seed,
        no_prefix_cache,
        limit,
        infer,
    )
}

/// Evaluate a VUV suite (`suite_name`, e.g. `"vuv_v2_bench"` or `"vuv_v2_heldout"`):
/// the answer must pass `verify_vox_admission` and contain what its question names without
/// retaining forbidden constructs.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn run_vuv_v2_suite_with_infer(
    suite_name: &str,
    items_path: &Path,
    subject: &str,
    max_tokens: usize,
    seed: u64,
    no_prefix_cache: bool,
    limit: Option<usize>,
    infer: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<vox_eval::suite_report::SuiteReport> {
    let mut bench_items = load_vuv_items(items_path)?;
    let has_forbidden = bench_items.iter().any(|i| !i.forbidden.is_empty());
    if let Some(n) = limit {
        bench_items.truncate(n);
    }

    // The bare question plus the training system prompt: the engine adds the same chat
    // wrapping training used for the loaded model.
    let system = vox_corpus::training::generate_training_system_prompt();
    let mut suite_items = Vec::with_capacity(bench_items.len());
    for item in &bench_items {
        let req = build_engine_wrapped_request(
            item.prompt.trim(),
            &system,
            max_tokens,
            seed,
            no_prefix_cache,
        );
        let resp = infer(&req)?;
        let code = extract_generic_fenced_code(&extract_generated_text(&resp));
        let receipt = vox_corpus::corpus::corpus_readiness::verify_vox_admission(&code);
        let missing = vuv_missing_requirements(&item.prompt, &item.reference, &code);
        let present = vuv_forbidden_present(&item.forbidden, &code);
        let reason = if !receipt.passed {
            format!("{}: {}", receipt.stage, receipt.diagnostics.join("; "))
        } else if !missing.is_empty() {
            format!("missing: {}", missing.join(", "))
        } else if !present.is_empty() {
            format!("forbidden: {}", present.join(", "))
        } else {
            String::new()
        };
        suite_items.push(vox_eval::suite_report::SuiteItem {
            id: item.id.clone(),
            group: item.family.clone(),
            passed: reason.is_empty(),
            reason,
        });
    }

    let mut inputs = BTreeMap::new();
    inputs.insert("items".to_string(), items_path.display().to_string());
    // Earlier reports (compile-only, compile+named-terms, forbidden-v2's raw substring
    // matching and over-broad lists) are not comparable. A file with no forbidden
    // lists at all was not checked for them, so its label does not claim it.
    let scorer = if has_forbidden {
        "compile+named-terms+forbidden-v3"
    } else {
        "compile+named-terms-v3"
    };
    inputs.insert("scorer".to_string(), scorer.to_string());
    inputs.insert("prompt".to_string(), "training-chatml".to_string());
    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        vuv_suite_id(items_path, suite_name),
        subject,
        suite_items,
        json!({
            "max_tokens": max_tokens,
            "temperature": 0.0,
            "seed": seed,
            "prefix_cache": !no_prefix_cache,
        }),
        inputs,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn read_vuv_items(rel: &str) -> Vec<VuvBenchItem> {
        load_vuv_items(&repo_root().join(rel)).unwrap()
    }

    #[test]
    fn vuv_bench_leaves_chat_wrapping_to_the_engine() {
        let path = repo_root().join(VUV_BENCH_ITEMS);
        let mut seen = Vec::new();
        run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, Some(1), &mut |req| {
            seen.push(serde_json::from_str::<Value>(req)?);
            Ok(String::new())
        })
        .unwrap();
        let prompt = seen[0]["prompt"].as_str().unwrap();
        assert!(prompt.starts_with("Author a"), "{prompt}");
        assert_eq!(
            seen[0]["system"],
            vox_corpus::training::generate_training_system_prompt()
        );
    }

    #[test]
    fn hash_comments_are_comments_outside_strings() {
        let forbidden = ["radius=\"none\"".to_string()];
        assert!(vuv_forbidden_present(&forbidden, "# was radius=\"none\"\nbutton()").is_empty());
        assert!(vuv_forbidden_present(&forbidden, "button() # radius=\"none\"").is_empty());
        // A `#` inside a string (a hex colour) does not start a comment.
        assert_eq!(
            vuv_forbidden_present(&forbidden, "panel(bg=\"#fff\", radius=\"none\")"),
            ["radius=\"none\""]
        );
        assert_eq!(
            vuv_forbidden_present(&forbidden, "panel(bg='#fff', radius=\"none\")"),
            ["radius=\"none\""]
        );
        // Echoing a required name in a `#` comment does not satisfy it.
        assert_eq!(
            vuv_missing_requirements("Add a `combobox`.", "combobox()", "# combobox\nfn f() {}"),
            ["combobox"]
        );
    }

    #[test]
    fn without_comments_preserves_attributes_directives_and_raw_strings() {
        let src = "# header comment\n#[derive(Debug)]\n#![allow(dead_code)]\nlet pat = r#\"a # b // c\"#\nbutton() # trailing\n";
        let stripped = without_comments(src);
        assert!(!stripped.contains("header comment"), "{stripped}");
        assert!(!stripped.contains("trailing"), "{stripped}");
        assert!(stripped.contains("#[derive(Debug)]"), "{stripped}");
        assert!(stripped.contains("#![allow(dead_code)]"), "{stripped}");
        assert!(stripped.contains("r#\"a # b // c\"#"), "{stripped}");
        assert!(stripped.contains("button()"), "{stripped}");
    }

    #[test]
    fn load_vuv_items_falls_back_to_repo_root_for_relative_bench_path() {
        // Regardless of cwd, relative VUV_BENCH_ITEMS resolves both items and forbidden.v1.json.
        let items = load_vuv_items(Path::new(VUV_BENCH_ITEMS)).unwrap();
        assert_eq!(items.len(), 64);
        assert!(
            items
                .iter()
                .filter(|i| i.family.starts_with("vuv_repair_"))
                .all(|i| !i.forbidden.is_empty())
        );
    }

    #[test]
    fn vuv_bench_without_its_sidecar_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let bench = dir.path().join(VUV_BENCH_ITEMS);
        std::fs::create_dir_all(bench.parent().unwrap()).unwrap();
        std::fs::copy(repo_root().join(VUV_BENCH_ITEMS), &bench).unwrap();
        let err = load_vuv_items(&bench).unwrap_err();
        assert!(format!("{err:#}").contains("forbidden.v1.json"), "{err:#}");
        std::fs::copy(
            repo_root().join(VUV_BENCH_FORBIDDEN_SIDECAR),
            bench.with_file_name("forbidden.v1.json"),
        )
        .unwrap();
        assert!(load_vuv_items(&bench).is_ok());
    }

    #[test]
    fn vuv_items_without_forbidden_lists_do_not_claim_the_forbidden_scorer() {
        let item = read_vuv_items(VUV_BENCH_ITEMS)
            .into_iter()
            .find(|i| i.id == "vuv_fix_style_52")
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("custom").join("items.v1.jsonl");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let bare = VuvBenchItem {
            forbidden: Vec::new(),
            ..item.clone()
        };
        let run = |row: &VuvBenchItem| {
            std::fs::write(&path, serde_json::to_string(row).unwrap()).unwrap();
            run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, None, &mut |_| {
                Ok(json!({ "generated_text": "" }).to_string())
            })
            .unwrap()
        };
        let report = run(&bare);
        assert_eq!(report.inputs["scorer"], "compile+named-terms-v3");
        // Not the bench, so not its suite id either.
        assert_eq!(report.suite, "vuv_v2_bench@custom/items.v1");
        assert_eq!(
            run(&item).inputs["scorer"],
            "compile+named-terms+forbidden-v3"
        );
    }

    #[test]
    fn vuv_suite_id_names_the_items_file() {
        let root = repo_root();
        assert_eq!(
            vuv_suite_id(&root.join(VUV_BENCH_ITEMS), "vuv_v2_bench"),
            "vuv_v2_bench"
        );
        assert_eq!(
            vuv_suite_id(&root.join(VUV_BENCH_ITEMS), "vuv_v2_heldout"),
            "vuv_v2_bench"
        );
        assert_eq!(
            vuv_suite_id(&root.join(VUV_HELDOUT_ITEMS), "vuv_v2_bench"),
            "vuv_v2_heldout"
        );
        assert_eq!(
            vuv_suite_id(&root.join(VUV_HELDOUT_ITEMS), "vuv_v2_heldout"),
            "vuv_v2_heldout"
        );
        assert_eq!(
            vuv_suite_id(Path::new("/tmp/x/my_items.v1.jsonl"), "vuv_v2_bench"),
            "vuv_v2_bench@x/my_items.v1"
        );
        assert_eq!(
            vuv_suite_id(Path::new("custom/x/my_items.v1.jsonl"), "vuv_v2_heldout"),
            "vuv_v2_heldout@x/my_items.v1"
        );
        let report = run_vuv_v2_suite_with_infer(
            "vuv_v2_heldout",
            &root.join(VUV_HELDOUT_ITEMS),
            "x",
            8,
            42,
            false,
            Some(1),
            &mut |_| Ok(String::new()),
        )
        .unwrap();
        assert_eq!(report.suite, "vuv_v2_heldout");

        let dir = tempfile::tempdir().unwrap();
        let custom = dir.path().join("slice").join("items.v1.jsonl");
        std::fs::create_dir_all(custom.parent().unwrap()).unwrap();
        std::fs::copy(root.join(VUV_HELDOUT_ITEMS), &custom).unwrap();
        let custom_report = run_vuv_v2_suite_with_infer(
            "vuv_v2_heldout",
            &custom,
            "x",
            8,
            42,
            false,
            Some(1),
            &mut |_| Ok(String::new()),
        )
        .unwrap();
        assert_eq!(custom_report.suite, "vuv_v2_heldout@slice/items.v1");
    }

    #[test]
    fn vuv_requirements_reject_answers_that_skip_what_was_asked() {
        let prompt = "Author a `BillingDockView` component using `dock_shell` on surface \
                      `slate` with heading `Invoice Ledger` and button 'Sync Invoices'.";
        let reference = "component BillingDockView() {\n    view: dock_shell(surface=\"slate\") \
                         {\n        heading() { \"Invoice Ledger\" }\n        \
                         button() { \"Sync Invoices\" }\n    }\n}";
        assert!(vuv_missing_requirements(prompt, reference, reference).is_empty());
        // Compiles, but is not what was asked (seen passing the compile-only scorer).
        let bare = "component BillingDockView() {\n    button() { \"Sync Invoices\" }\n}";
        assert_eq!(
            vuv_missing_requirements(prompt, reference, bare),
            ["dock_shell", "slate", "Invoice Ledger", "view:"]
        );
        // A question that asks only for a query needs no view.
        assert!(
            vuv_missing_requirements(
                "Author a query.",
                "query q() {}\ncomponent C() { view: row() }",
                "query q() {}"
            )
            .is_empty()
        );
        // Neither does one that is only echoed in a comment.
        assert_eq!(
            vuv_missing_requirements(
                "Add a `combobox`.",
                "combobox()",
                "// use a combobox\nfn f() {} // combobox"
            ),
            ["combobox"]
        );
        // A name inside a longer word does not count.
        assert_eq!(
            vuv_missing_requirements("Use a `row`.", "row()", "arrow()"),
            ["row"]
        );
        // Every call and every attribute pair in a span counts, not just its head.
        let reference = "view: row(scroll=\"horizontal\", gap=\"2\") {}";
        assert_eq!(
            vuv_missing_requirements(
                "Use `row(scroll=\"horizontal\", gap = \"2\")`.",
                reference,
                "view: row(gap=\"2\") {}"
            ),
            ["scroll=\"horizontal\""]
        );
        assert_eq!(
            vuv_missing_requirements(
                "Add `mutation(invalidates: [list_parcels]) mark_delivered(id: str)`.",
                "mutation(invalidates: [list_parcels]) mark_delivered(id: str) to Result[str] {}",
                "mutation set_done(id: str) to Result[str] {}"
            ),
            ["mark_delivered", "invalidates:[list_parcels]"]
        );
    }

    #[test]
    fn vuv_forbidden_terms_ignore_comments() {
        let forbidden = ["radius=\"none\"".to_string()];
        assert_eq!(
            vuv_forbidden_present(&forbidden, "button(radius=\"none\")"),
            ["radius=\"none\""]
        );
        assert!(vuv_forbidden_present(&forbidden, "// was radius=\"none\"\nbutton()").is_empty());
    }

    #[test]
    fn vuv_matching_ignores_whitespace_and_respects_attribute_boundaries() {
        let f = |list: &[&str], code: &str| {
            let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            vuv_forbidden_present(&list, code)
        };
        // Spacing does not hide a forbidden construct.
        assert_eq!(
            f(&["radius=\"none\""], "button(radius = \"none\")"),
            ["radius=\"none\""]
        );
        assert_eq!(f(&["fn() {}"], "on_click={fn(){}}"), ["fn() {}"]);
        assert_eq!(f(&["fn() {}"], "on_click={fn() {\n }}"), ["fn() {}"]);
        assert_eq!(f(&["in tasks {"], "for task in tasks{"), ["in tasks {"]);
        assert!(f(&["in tasks {"], "for task in tasks key=task {").is_empty());
        // ...but word gaps still count, and a name inside a longer name does not match.
        assert!(f(&["in tasks {"], "for t in my_tasks {").is_empty());
        assert!(
            f(
                &["bg=\"white\""],
                "panel(hover_bg=\"white\", bg=\"zinc.950\")"
            )
            .is_empty()
        );
        assert!(f(&["select("], "multi_select(x)").is_empty());
        assert!(f(&["\"9px\""], "text(size=\"19px\")").is_empty());
        assert_eq!(f(&["\"9px\""], "text(size=\"9px\")"), ["\"9px\""]);
        // An escaped quote does not end the string, so `//` inside it is not a comment.
        assert_eq!(
            f(
                &["radius=\"none\""],
                "text() { \"a \\\"//\" } button(radius=\"none\")"
            ),
            ["radius=\"none\""]
        );
        // Required pairs: whitespace-insensitive, and only at an attribute boundary.
        let prompt = "Set `bg=\"zinc.950\"` on the panel.";
        let reference = "panel(bg=\"zinc.950\")";
        assert!(vuv_missing_requirements(prompt, reference, "panel(bg = \"zinc.950\")").is_empty());
        assert_eq!(
            vuv_missing_requirements(prompt, reference, "panel(hover_bg=\"zinc.950\")"),
            ["bg=\"zinc.950\""]
        );
        // A quoted value keeps its inner spaces.
        let prompt = "Name it `aria_label=\"Delete cache\"`.";
        let reference = "button(aria_label=\"Delete cache\")";
        assert!(vuv_missing_requirements(prompt, reference, reference).is_empty());
    }

    #[test]
    fn vuv_bench_forbidden_sidecar_covers_exactly_the_repair_items() {
        let sidecar: BTreeMap<String, Vec<String>> = serde_json::from_str(
            &std::fs::read_to_string(repo_root().join(VUV_BENCH_FORBIDDEN_SIDECAR)).unwrap(),
        )
        .unwrap();
        let repair: Vec<String> = read_vuv_items(VUV_BENCH_ITEMS)
            .into_iter()
            .filter(|i| i.family.starts_with("vuv_repair_"))
            .map(|i| i.id)
            .collect();
        assert_eq!(sidecar.keys().cloned().collect::<Vec<_>>(), repair);
        // Lists too broad to name one defect: they fail unrelated correct answers.
        for (id, list) in &sidecar {
            for f in list {
                assert!(
                    ![
                        "9px",
                        "\"#",
                        "value=\"",
                        "TODO",
                        "px\"",
                        "width=\"",
                        "height=\"",
                        "sky."
                    ]
                    .contains(&f.as_str()),
                    "{id}: overly broad `{f}`"
                );
            }
        }
        // A correct fix may size or colour things another way than the defect did.
        let ok = |id: &str, code: &str| {
            let list = &sidecar[id];
            assert!(vuv_forbidden_present(list, code).is_empty(), "{id}: {code}");
        };
        ok("vuv_fix_style_49", "text(color=\"sky.300\")");
        ok(
            "vuv_fix_style_56",
            "area_chart(fill_parent=true, width=\"100%\", height=\"auto\")",
        );
        ok("vuv_fix_style_53", "text(size=\"19px\")");
        assert_eq!(
            vuv_forbidden_present(&sidecar["vuv_fix_style_56"], "sparkline(w=\"320px\")"),
            ["w=\"320px\""]
        );
    }

    #[test]
    fn vuv_bench_references_satisfy_their_own_requirements() {
        for rel in [VUV_BENCH_ITEMS, VUV_HELDOUT_ITEMS] {
            for item in read_vuv_items(rel) {
                let missing =
                    vuv_missing_requirements(&item.prompt, &item.reference, &item.reference);
                assert!(missing.is_empty(), "{}: {missing:?}", item.id);
                let present = vuv_forbidden_present(&item.forbidden, &item.reference);
                assert!(present.is_empty(), "{}: {present:?}", item.id);
                if item.family.starts_with("vuv_repair_") {
                    assert!(
                        !item.forbidden.is_empty(),
                        "{} has no forbidden list",
                        item.id
                    );
                }
                // `bind=` writes `e.target.value`, which a switch (a `<button>`) lacks, so
                // a bound switch that also toggles on click is broken at runtime.
                for line in item.reference.lines().filter(|l| l.contains("switch(")) {
                    assert!(!line.contains("bind="), "{}: bound switch: {line}", item.id);
                }
            }
        }
    }

    #[test]
    fn vuv_fix_style_50_still_passes_the_memorized_dpo_answer_known_limit() {
        let item = read_vuv_items(VUV_BENCH_ITEMS)
            .into_iter()
            .find(|i| i.id == "vuv_fix_style_50")
            .unwrap();
        assert!(!item.forbidden.is_empty(), "sidecar list not loaded");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("items.v1.jsonl");
        std::fs::write(&path, serde_json::to_string(&item).unwrap()).unwrap();
        // Assistant text of training row `v11_dpo_tokens_low_contrast_pair.vox`
        // (mens/data/mix_sources/v11_vox_lang_vuv2.jsonl), which answers this item word for word.
        let memorized = "component ContrastCheckedTokenPanel() {\n    state active: bool = true\n    view: card(surface=\"slate\", pad=\"4\") {\n        text() { \"Token contrast meets WCAG threshold\" }\n        button(radius=\"md\", on_click={fn() { active = not active }}) { \"Verify\" }\n    }\n}";
        let report = run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, None, &mut |_| {
            Ok(json!({ "generated_text": format!("```vox\n{memorized}\n```") }).to_string())
        })
        .unwrap();
        assert!(report.items[0].passed, "{}", report.items[0].reason);
        // A cream-on-white answer is still rejected.
        let white = memorized.replace("pad=\"4\"", "bg = \"white\", pad=\"4\"");
        let report = run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, None, &mut |_| {
            Ok(json!({ "generated_text": format!("```vox\n{white}\n```") }).to_string())
        })
        .unwrap();
        assert!(!report.items[0].passed, "white background passed");
        assert!(
            report.items[0].reason.starts_with("forbidden"),
            "{}",
            report.items[0].reason
        );
        assert_eq!(report.inputs["scorer"], "compile+named-terms+forbidden-v3");
        let oracle = run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, None, &mut |_| {
            Ok(json!({ "generated_text": format!("```vox\n{}\n```", item.reference) }).to_string())
        })
        .unwrap();
        assert!(oracle.items[0].passed, "{}", oracle.items[0].reason);
    }

    #[test]
    fn vuv_heldout_items_cover_every_family_and_reuse_no_bench_prompt() {
        let read = |rel: &str| -> Vec<vox_corpus::corpus::v11_heldout_suites::VuvV2BenchItem> {
            let raw = std::fs::read_to_string(repo_root().join(rel)).unwrap();
            raw.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str(l).unwrap())
                .collect()
        };
        let bench = read(VUV_BENCH_ITEMS);
        let heldout = read(VUV_HELDOUT_ITEMS);
        assert_eq!(heldout.len(), 24);
        for family in bench.iter().map(|b| &b.family) {
            assert_eq!(
                heldout.iter().filter(|h| &h.family == family).count(),
                3,
                "{family}"
            );
        }
        for family in bench.iter().map(|b| &b.family) {
            let first = bench.iter().find(|b| &b.family == family).unwrap();
            let short = first
                .id
                .trim_start_matches("vuv_")
                .rsplit_once('_')
                .unwrap()
                .0;
            let mut ids: Vec<&str> = heldout
                .iter()
                .filter(|h| &h.family == family)
                .map(|h| h.id.as_str())
                .collect();
            ids.sort_unstable();
            let want: Vec<String> = (1..=3)
                .map(|n| format!("vuv_heldout_{short}_0{n}"))
                .collect();
            assert_eq!(ids, want, "{family}");
        }
        for item in read_vuv_items(VUV_HELDOUT_ITEMS) {
            let repair = item.family.starts_with("vuv_repair_");
            assert_eq!(repair, !item.forbidden.is_empty(), "{}", item.id);
            let present = vuv_forbidden_present(&item.forbidden, &item.reference);
            assert!(present.is_empty(), "{}: {present:?}", item.id);
        }
        let graded = |p: &str, r: &str| vuv_missing_requirements(p, r, "").len() as f64;
        let mut off = Vec::new();
        let mut families: Vec<&String> = bench.iter().map(|b| &b.family).collect();
        families.dedup();
        for family in families {
            let fam: Vec<_> = bench.iter().filter(|b| &b.family == family).collect();
            let n = fam.len() as f64;
            let mean_len = fam.iter().map(|b| b.prompt.len() as f64).sum::<f64>() / n;
            let mean_terms = fam
                .iter()
                .map(|b| graded(&b.prompt, &b.reference))
                .sum::<f64>()
                / n;
            for item in heldout.iter().filter(|h| &h.family == family) {
                let len = item.prompt.len() as f64;
                if (len - mean_len).abs() > 0.15 * mean_len {
                    off.push(format!("{}: length {len} vs mean {mean_len:.0}", item.id));
                }
                let terms = graded(&item.prompt, &item.reference);
                if (terms - mean_terms).abs() > 1.0 {
                    off.push(format!(
                        "{}: {terms} terms vs mean {mean_terms:.1}",
                        item.id
                    ));
                }
            }
        }
        assert!(
            off.is_empty(),
            "prompt size off the bench family:\n{}",
            off.join("\n")
        );
        for item in &heldout {
            assert!(
                item.id.starts_with("vuv_heldout_") && !item.training_eligible,
                "{}",
                item.id
            );
            assert!(bench.iter().all(|b| b.prompt != item.prompt), "{}", item.id);
            let missing = vuv_missing_requirements(&item.prompt, &item.reference, &item.reference);
            assert!(missing.is_empty(), "{}: {missing:?}", item.id);
            let receipt =
                vox_corpus::corpus::corpus_readiness::verify_vox_admission(&item.reference);
            assert!(receipt.passed, "{}: {:?}", item.id, receipt.diagnostics);
        }
    }
}
