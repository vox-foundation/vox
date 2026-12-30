//! Deterministic ground truth resolvers for extracted documentation mentions.

use anyhow::Result;
use regex::Regex;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use walkdir::WalkDir;

use super::llm_verifier::EvidenceSpan;
use super::types::{ExtractedMention, MentionKind, ResolutionStatus, ResolvedMention};

const MAX_EVIDENCE_SPAN_LINES: usize = 80;

const CLAP_TOP_ALIASES: &[(&str, &str)] = &[
    ("fab", "fabrica"),
    ("clavis", "secrets"),
    ("rec", "recensio"),
    ("graphify", "graph"),
    ("search", "graph"),
    ("bapp", "bundle-app"),
    ("ludus", "gamify"),
    ("gsd", "plan"),
    ("axis", "gui"),
    ("orchestrator", "dei"),
    ("oc", "openclaw"),
    ("models", "model"),
    ("oratio", "speech"),
    ("plugin-bundle", "bundle"),
];

#[derive(Debug, Deserialize)]
struct CommandRegistryFile {
    operations: Vec<CommandOperation>,
}

#[derive(Debug, Deserialize)]
struct CommandOperation {
    surface: String,
    path: Vec<String>,
    #[serde(default)]
    status: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RepoCatalogFile {
    #[serde(default)]
    repositories: Vec<RepoCatalogEntry>,
}

#[derive(Debug, Deserialize)]
struct RepoCatalogEntry {
    #[serde(default)]
    repository_id: Option<String>,
    #[serde(default)]
    display_name: Option<String>,
}

/// Retired or renamed workspace crates with their canonical replacements.
const RETIRED_CRATE_REPLACEMENTS: &[(&str, &str, &str)] = &[
    ("vox-arca", "vox-db", "Retired crate; merged into vox-db"),
    ("vox-codex", "vox-db", "Retired crate; merged into vox-db"),
    (
        "vox-codex-api",
        "vox-db",
        "Retired crate; merged into vox-db",
    ),
    ("vox-db-client", "vox-db", "Retired crate alias; use vox-db"),
    (
        "vox-schola",
        "vox-ml-cli",
        "Retired crate; merged into vox-ml-cli",
    ),
    (
        "vox-schola-cuda",
        "vox-ml",
        "Retired bundle/crate alias; use vox-ml",
    ),
    (
        "vox-schola-dev",
        "vox-dev",
        "Retired bundle/crate alias; use vox-dev",
    ),
    (
        "vox-oratio",
        "vox-speech",
        "Retired crate; replaced by vox-speech",
    ),
    (
        "vox-audio-ingress",
        "vox-speech",
        "Retired crate; merged into vox-speech",
    ),
    (
        "vox-ludus",
        "vox-gamify",
        "Retired crate; replaced by vox-gamify",
    ),
    (
        "vox-plugin-gamify",
        "vox-gamify",
        "Retired crate alias; use vox-gamify",
    ),
    (
        "vox-codegen-rust",
        "vox-codegen",
        "Retired crate; unified under vox-codegen",
    ),
    (
        "vox-codegen-html",
        "vox-codegen-ts",
        "Retired crate; replaced by vox-codegen-ts",
    ),
    (
        "vox-ssg",
        "vox-codegen-ts",
        "Retired crate; replaced by vox-codegen-ts",
    ),
    (
        "vox-pm",
        "vox-package",
        "Retired crate; renamed to vox-package",
    ),
    (
        "vox-toestub",
        "vox-code-audit",
        "Retired crate; renamed to vox-code-audit",
    ),
    (
        "vox-ci-guards",
        "vox-cli-ci",
        "Retired crate; consolidated into vox-cli-ci",
    ),
    (
        "vox-py",
        "vox-python-bridge",
        "Retired crate; replaced by vox-python-bridge",
    ),
    (
        "vox-mcp",
        "vox-orchestrator-mcp",
        "Retired crate; moved to vox-orchestrator-mcp",
    ),
    (
        "vox-share",
        "vox-cli-share",
        "Retired crate alias; use vox-cli-share",
    ),
    (
        "vox-install-policy",
        "vox-cli",
        "Retired crate; absorbed into vox-cli",
    ),
    (
        "vox-socrates-policy",
        "vox-eval",
        "Retired crate; moved to vox-eval",
    ),
    (
        "vox-claim-extractor",
        "vox-doc-pipeline",
        "Retired crate; moved to vox-doc-pipeline",
    ),
    (
        "vox-gateway",
        "vox-orchestrator-d",
        "Retired crate; replaced by vox-orchestrator-d",
    ),
    (
        "vox-browser",
        "vox-skills",
        "Retired crate; replaced by vox-skills / browser plugin",
    ),
    (
        "vox-spool",
        "vox-orchestrator-queue",
        "Retired crate; replaced by vox-orchestrator-queue",
    ),
    (
        "vox-webhook",
        "vox-orchestrator-mcp",
        "Retired crate; moved to vox-orchestrator-mcp",
    ),
    (
        "vox-http-envelope",
        "vox-http-client",
        "Retired crate; replaced by vox-http-client",
    ),
    (
        "vox-runtime-v1",
        "vox-runtime",
        "Retired crate alias; use vox-runtime",
    ),
    (
        "vox-clavis",
        "vox-secrets",
        "Retired crate; renamed to vox-secrets",
    ),
    (
        "vox-dashboard",
        "vox-gui",
        "Retired crate; replaced by vox-gui",
    ),
];

/// Cached per-crate module, AST, and re-export symbol index.
#[derive(Debug, Default)]
struct CrateSymbolIndex {
    exact_paths: HashSet<String>,
    type_paths: HashSet<String>,
    external_reexports: HashMap<String, String>,
    glob_prefixes: Vec<String>,
    sub_globs: Vec<(String, String)>,
}

/// Cached multi-line YAML contract entry block.
#[derive(Debug, Clone)]
struct ContractBlockSpan {
    rel_path: String,
    start_line: usize,
    end_line: usize,
    text: String,
}

impl ContractBlockSpan {
    fn to_evidence_span(&self) -> EvidenceSpan {
        EvidenceSpan {
            citation: format!(
                "[{}:L{}-L{}]",
                self.rel_path, self.start_line, self.end_line
            ),
            text: self.text.clone(),
        }
    }
}

/// Indexed AST symbol location inside a workspace crate.
#[derive(Debug, Clone)]
struct IndexedAstSpan {
    rel_path: String,
    start_line: usize,
    end_line: usize,
    kind: String,
}

/// Lazy per-crate AST symbol span and 1-hop reference index.
#[derive(Debug, Default)]
struct CrateAstSpanIndex {
    nodes_by_id: HashMap<String, IndexedAstSpan>,
    nodes_by_tail: HashMap<String, Vec<String>>,
    nodes_by_container_leaf: HashMap<String, Vec<String>>,
    outgoing_edges: HashMap<String, Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct EnvVarsFile {
    variables: Vec<EnvVarEntry>,
}

#[derive(Debug, Deserialize)]
struct EnvVarEntry {
    name: String,
}

#[derive(Debug, Deserialize)]
struct ConfigRegistryFile {
    knobs: Vec<ConfigKnobEntry>,
}

#[derive(Debug, Deserialize)]
struct ConfigKnobEntry {
    name: String,
    #[serde(default)]
    env_var: Option<String>,
}

#[derive(Debug, Deserialize)]
struct McpToolRegistryFile {
    #[serde(default)]
    tools: Vec<McpToolEntry>,
}

#[derive(Debug, Deserialize)]
struct McpToolEntry {
    name: String,
}

#[derive(Debug, Deserialize)]
struct RetiredSymbolsFile {
    symbols: Vec<RetiredSymbolEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RetiredSymbolEntry {
    pub id: String,
    pub pattern: String,
    pub replacement: Option<String>,
    pub rationale: Option<String>,
}

pub struct CompiledRetiredSymbol {
    pub id: String,
    pub regex: Regex,
    pub replacement: Option<String>,
    pub rationale: Option<String>,
}

/// The GroundTruthRegistry loads repository contracts, manifests, and filesystem structures
/// to deterministically resolve mentions.
pub struct GroundTruthRegistry {
    repo_root: PathBuf,
    workspace_crates: HashSet<String>,
    external_dep_crates: HashSet<String>,
    crate_dirs: HashMap<String, PathBuf>,
    known_vox_identifiers: HashSet<String>,
    known_mcp_tools: HashSet<String>,
    retired_crates: HashMap<String, (&'static str, &'static str)>,
    cli_commands: HashSet<String>,
    cli_parent_groups: HashSet<String>,
    retired_cli_commands: HashMap<String, String>,
    cli_command_spans: HashMap<String, ContractBlockSpan>,
    mcp_tool_spans: HashMap<String, ContractBlockSpan>,
    env_var_spans: HashMap<String, ContractBlockSpan>,
    env_vars: HashSet<String>,
    config_keys: HashSet<String>,
    retired_symbols: Vec<CompiledRetiredSymbol>,
    symbol_cache: RwLock<HashMap<String, Arc<CrateSymbolIndex>>>,
    ast_span_cache: RwLock<HashMap<String, Arc<CrateAstSpanIndex>>>,
    source_cache: RwLock<HashMap<String, Arc<Vec<SourceText>>>>,
    code_name_files: OnceLock<HashMap<String, Vec<String>>>,
}

/// One source file's non-test text, with a lowercase copy whose byte offsets match.
pub(crate) struct SourceText {
    pub rel: String,
    pub text: String,
    pub lower: String,
    /// Byte offset of the start of each line.
    pub line_starts: Vec<usize>,
}

/// A name in more files than this says too little about which code a page means.
const MAX_FILES_PER_CODE_NAME: usize = 6;

fn parse_cargo_package_and_bins(cargo_toml: &str) -> (Option<String>, Vec<String>) {
    enum Section {
        None,
        Package,
        Bin,
    }
    let mut section = Section::None;
    let mut pkg_name = None;
    let mut bin_names = Vec::new();
    for raw_line in cargo_toml.lines() {
        let line = raw_line.split('#').next().unwrap_or(raw_line).trim();
        if line.starts_with('[') {
            section = if line == "[package]" {
                Section::Package
            } else if line == "[[bin]]" {
                Section::Bin
            } else {
                Section::None
            };
            continue;
        }
        if let Some(rest) = line.strip_prefix("name") {
            let trimmed = rest.trim_start();
            if let Some(val) = trimmed.strip_prefix('=') {
                let name = val.trim().trim_matches('"').trim_matches('\'');
                if !name.is_empty() {
                    match section {
                        Section::Package if pkg_name.is_none() => {
                            pkg_name = Some(name.to_string());
                        }
                        Section::Bin => {
                            bin_names.push(name.to_string());
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    (pkg_name, bin_names)
}

/// Compiled rules of `dir/.gitignore`, if it exists and parses. Compiling is slow and this runs
/// for every evidence path, so rules are reused for as long as the file's contents are the same.
fn gitignore_rules(dir: &Path) -> Option<Arc<ignore::gitignore::Gitignore>> {
    type Compiled = (Vec<u8>, Option<Arc<ignore::gitignore::Gitignore>>);
    static CACHE: OnceLock<RwLock<HashMap<PathBuf, Compiled>>> = OnceLock::new();
    let file = dir.join(".gitignore");
    if !file.is_file() {
        return None;
    }
    let contents = std::fs::read(&file).ok()?;
    let cache = CACHE.get_or_init(RwLock::default);
    if let Ok(guard) = cache.read()
        && let Some((seen, rules)) = guard.get(dir)
        && *seen == contents
    {
        return rules.clone();
    }
    let mut builder = ignore::gitignore::GitignoreBuilder::new(dir);
    let rules = match builder.add(&file) {
        None => builder.build().ok().map(Arc::new),
        Some(_) => None,
    };
    if let Ok(mut guard) = cache.write() {
        guard.insert(dir.to_path_buf(), (contents, rules.clone()));
    }
    rules
}

/// True when the repo's own `.gitignore` files (root and every ancestor dir of
/// `rel`, each rooted at its own dir) ignore `rel`. In-process via the `ignore`
/// crate already in this crate's deps — no git subprocess, no new edge. The
/// target may not exist, so it is tested as both a file and a directory.
pub(crate) fn is_gitignored(repo_root: &Path, rel: &str) -> bool {
    let rel_path = Path::new(rel);
    let mut dir = repo_root.to_path_buf();
    let mut comps = rel_path.components().peekable();
    loop {
        if let Some(m) = gitignore_rules(&dir) {
            let sub = rel_path
                .strip_prefix(dir.strip_prefix(repo_root).unwrap_or(Path::new("")))
                .unwrap_or(rel_path);
            if [true, false]
                .iter()
                .any(|&d| m.matched_path_or_any_parents(sub, d).is_ignore())
            {
                return true;
            }
        }
        match comps.next() {
            Some(c) if comps.peek().is_some() => dir.push(c),
            _ => return false,
        }
    }
}

/// Security allowlist for repository-relative paths eligible to serve as ground-truth
/// verification evidence (`NLI-01`, `NLI-02`). Rejects traversal, secrets, databases,
/// generated reports, hidden files (except `.github` YAML), symlinks, and circular Markdown prose.
pub(crate) fn is_permitted_evidence_rel_path(repo_root: &Path, rel: &str) -> bool {
    if rel.contains('\0') {
        return false;
    }
    let replaced = rel.trim().replace('\\', "/");
    let replaced_bytes = replaced.as_bytes();
    if replaced.starts_with('/')
        || (replaced_bytes.len() >= 2
            && replaced_bytes[0].is_ascii_alphabetic()
            && replaced_bytes[1] == b':')
    {
        return false;
    }
    let mut norm = replaced.as_str();
    while let Some(stripped) = norm.strip_prefix("./") {
        norm = stripped;
    }
    if norm.is_empty() || norm.starts_with('/') || norm.ends_with('/') {
        return false;
    }
    if Path::new(norm).is_absolute() {
        return false;
    }
    let segments: Vec<&str> = norm.split('/').collect();
    if segments
        .iter()
        .any(|seg| seg.is_empty() || *seg == "." || *seg == "..")
    {
        return false;
    }

    let lower = norm.to_ascii_lowercase();
    let file_name = segments.last().copied().unwrap_or("");
    let lower_name = file_name.to_ascii_lowercase();

    // Reject cross-doc circular prose and planning artifacts.
    if lower_name.ends_with(".md")
        || lower_name.ends_with(".mdx")
        || matches!(
            lower_name.as_str(),
            "readme.md" | "agents.md" | "claude.md" | "gemini.md"
        )
        || lower.starts_with(".planning/")
        || lower == ".planning"
    {
        return false;
    }

    // Reject generated reports under contracts/reports/.
    if lower.starts_with("contracts/reports/") || lower == "contracts/reports" {
        return false;
    }

    // Reject dotfiles/hidden dirs except `.github` (YAML only) and reject `.env*`.
    if lower_name.starts_with(".env") {
        return false;
    }
    for (idx, seg) in segments.iter().enumerate() {
        if seg.starts_with('.') {
            if idx == 0 && *seg == ".github" {
                continue;
            }
            return false;
        }
    }
    if segments[0] == ".github" && !(lower_name.ends_with(".yml") || lower_name.ends_with(".yaml"))
    {
        return false;
    }

    // Reject key material and database files.
    for banned_ext in [
        ".pem", ".key", ".p12", ".pfx", ".db", ".sqlite", ".sqlite3", ".wal", "-wal", "-shm",
    ] {
        if lower_name.ends_with(banned_ext) {
            return false;
        }
    }

    let allowed_prefix = norm.starts_with("crates/")
        || norm.starts_with("contracts/")
        || norm.starts_with("scripts/")
        || norm.starts_with("examples/")
        || norm.starts_with("src/")
        || norm == "docs/src/architecture/layers.toml"
        || norm.starts_with("docs-astro/src/")
        || norm.starts_with("docs-astro/astro.config")
        || norm.starts_with(".github/workflows/")
        || norm.starts_with(".github/actions/")
        || norm == "Cargo.toml"
        || norm == "package.json";
    if !allowed_prefix {
        return false;
    }

    if !repo_root.as_os_str().is_empty() {
        if is_gitignored(repo_root, norm) {
            return false;
        }
        let mut cur = repo_root.to_path_buf();
        let mut all_exist = true;
        for seg in &segments {
            cur.push(seg);
            match std::fs::symlink_metadata(&cur) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        return false;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    all_exist = false;
                    break;
                }
                Err(_) => return false,
            }
        }
        if all_exist {
            let Ok(canon_root) = std::fs::canonicalize(repo_root) else {
                return false;
            };
            let Ok(canon_target) = std::fs::canonicalize(&cur) else {
                return false;
            };
            if !canon_target.starts_with(&canon_root) {
                return false;
            }
        }
    }

    true
}

fn make_capped_block_span(
    rel_path: &str,
    lines: &[&str],
    start_idx: usize,
    end_exclusive: usize,
) -> ContractBlockSpan {
    let mut end = end_exclusive.min(lines.len());
    while end > start_idx + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    let capped_end = end
        .min(start_idx + MAX_EVIDENCE_SPAN_LINES)
        .max(start_idx + 1)
        .min(lines.len());
    ContractBlockSpan {
        rel_path: rel_path.to_string(),
        start_line: start_idx + 1,
        end_line: capped_end,
        text: lines[start_idx..capped_end].join("\n"),
    }
}

fn parse_cli_command_spans(rel_path: &str, content: &str) -> HashMap<String, ContractBlockSpan> {
    let lines: Vec<&str> = content.lines().collect();
    let mut spans = HashMap::new();

    struct PendingOp {
        start_idx: usize,
        surface: String,
        path_segs: Vec<String>,
    }

    let mut in_ops = false;
    let mut item_indent: Option<usize> = None;
    let mut cur: Option<PendingOp> = None;
    let mut in_path = false;

    let flush = |op: PendingOp,
                 end_idx: usize,
                 lines: &[&str],
                 spans: &mut HashMap<String, ContractBlockSpan>| {
        if op.surface == "vox-cli" && !op.path_segs.is_empty() {
            let key = op.path_segs.join(" ");
            spans
                .entry(key)
                .or_insert_with(|| make_capped_block_span(rel_path, lines, op.start_idx, end_idx));
        }
    };

    let apply_kv = |kv: &str, op: &mut PendingOp, in_path: &mut bool| {
        if let Some(rest) = kv.strip_prefix("surface:") {
            op.surface = rest.trim().trim_matches('"').trim_matches('\'').to_string();
            *in_path = false;
        } else if let Some(rest) = kv.strip_prefix("path:") {
            let val = rest.trim();
            if let Some(inner) = val.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                for seg in inner.split(',') {
                    let s = seg.trim().trim_matches('"').trim_matches('\'');
                    if !s.is_empty() {
                        op.path_segs.push(s.to_string());
                    }
                }
                *in_path = false;
            } else {
                *in_path = true;
            }
        } else if !kv.is_empty() && !kv.starts_with('#') {
            *in_path = false;
        }
    };

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let indent = line.len() - line.trim_start_matches(' ').len();
        if !in_ops {
            if indent == 0 && trimmed == "operations:" {
                in_ops = true;
            }
            continue;
        }
        if indent == 0 && !line.starts_with('-') && !trimmed.is_empty() && !trimmed.starts_with('#')
        {
            if let Some(op) = cur.take() {
                flush(op, idx, &lines, &mut spans);
            }
            break;
        }
        if let Some(after_dash) = trimmed.strip_prefix("- ")
            && item_indent.is_none_or(|ii| indent == ii)
        {
            if let Some(op) = cur.take() {
                flush(op, idx, &lines, &mut spans);
            }
            item_indent = Some(indent);
            in_path = false;
            let mut op = PendingOp {
                start_idx: idx,
                surface: String::new(),
                path_segs: Vec::new(),
            };
            apply_kv(after_dash.trim(), &mut op, &mut in_path);
            cur = Some(op);
            continue;
        }
        if let Some(ref mut op) = cur {
            if in_path {
                if let Some(seg) = trimmed.strip_prefix("- ") {
                    let s = seg.trim().trim_matches('"').trim_matches('\'');
                    if !s.is_empty() {
                        op.path_segs.push(s.to_string());
                    }
                    continue;
                } else if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    in_path = false;
                }
            }
            apply_kv(trimmed, op, &mut in_path);
        }
    }
    if let Some(op) = cur {
        flush(op, lines.len(), &lines, &mut spans);
    }

    spans
}

fn parse_named_yaml_entry_spans(
    rel_path: &str,
    content: &str,
    section_key: &str,
) -> HashMap<String, ContractBlockSpan> {
    let lines: Vec<&str> = content.lines().collect();
    let mut spans = HashMap::new();

    let mut in_section = false;
    let mut item_indent: Option<usize> = None;
    let mut cur: Option<(Option<String>, usize)> = None;

    let flush = |entry: (Option<String>, usize),
                 end_idx: usize,
                 lines: &[&str],
                 spans: &mut HashMap<String, ContractBlockSpan>| {
        if let (Some(name), start_idx) = entry
            && !name.is_empty()
        {
            spans
                .entry(name)
                .or_insert_with(|| make_capped_block_span(rel_path, lines, start_idx, end_idx));
        }
    };

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let indent = line.len() - line.trim_start_matches(' ').len();
        if !in_section {
            if indent == 0 && trimmed == section_key {
                in_section = true;
            }
            continue;
        }
        if indent == 0 && !line.starts_with('-') && !trimmed.is_empty() && !trimmed.starts_with('#')
        {
            if let Some(entry) = cur.take() {
                flush(entry, idx, &lines, &mut spans);
            }
            break;
        }
        if let Some(after_dash) = trimmed.strip_prefix("- ")
            && item_indent.is_none_or(|ii| indent == ii)
        {
            if let Some(entry) = cur.take() {
                flush(entry, idx, &lines, &mut spans);
            }
            item_indent = Some(indent);
            let name = after_dash
                .trim()
                .strip_prefix("name:")
                .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string());
            cur = Some((name, idx));
            continue;
        }
        if let Some((ref mut name_opt, _)) = cur
            && name_opt.is_none()
            && let Some(val) = trimmed.strip_prefix("name:")
        {
            let name = val.trim().trim_matches('"').trim_matches('\'').to_string();
            if !name.is_empty() {
                *name_opt = Some(name);
            }
        }
    }
    if let Some(entry) = cur {
        flush(entry, lines.len(), &lines, &mut spans);
    }

    spans
}

fn load_catalog_bundle_ids(repo_root: &Path, ids: &mut HashSet<String>) {
    let catalog_path = repo_root.join("crates/vox-plugin-catalog/catalog.toml");
    if catalog_path.is_file()
        && let Ok(content) = fs::read_to_string(&catalog_path)
    {
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if let Some(rest) = line.strip_prefix("id") {
                let after = rest.trim_start();
                if let Some(val) = after.strip_prefix('=') {
                    let id = val.trim().trim_matches('"').trim_matches('\'');
                    if !id.is_empty() {
                        ids.insert(id.to_string());
                    }
                }
            }
        }
    }
}

fn load_repository_catalog_ids(repo_root: &Path, ids: &mut HashSet<String>) {
    let repo_yaml = repo_root.join(".vox/repositories.yaml");
    if !repo_yaml.is_file() {
        return;
    }
    let Ok(content) = fs::read_to_string(&repo_yaml) else {
        return;
    };
    if let Ok(parsed) = serde_yaml::from_str::<RepoCatalogFile>(&content) {
        for entry in parsed.repositories {
            if let Some(id) = entry.repository_id
                && !id.is_empty()
            {
                ids.insert(id);
            }
            if let Some(name) = entry.display_name
                && !name.is_empty()
            {
                ids.insert(name);
            }
        }
    } else if let Ok(entries) = serde_yaml::from_str::<Vec<RepoCatalogEntry>>(&content) {
        for entry in entries {
            if let Some(id) = entry.repository_id
                && !id.is_empty()
            {
                ids.insert(id);
            }
            if let Some(name) = entry.display_name
                && !name.is_empty()
            {
                ids.insert(name);
            }
        }
    }
}

fn load_graph_corpora_ids(repo_root: &Path, ids: &mut HashSet<String>) {
    let corpora_yaml = repo_root.join("contracts/retrieval/vox-graph-corpora.v1.yaml");
    if !corpora_yaml.is_file() {
        return;
    }
    let Ok(content) = fs::read_to_string(&corpora_yaml) else {
        return;
    };
    if let Ok(val) = serde_yaml::from_str::<serde_yaml::Value>(&content)
        && let Some(corpora) = val.get("corpora").and_then(|v| v.as_sequence())
    {
        for entry in corpora {
            if let Some(id) = entry.get("id").and_then(|v| v.as_str())
                && !id.is_empty()
            {
                ids.insert(id.to_string());
            }
        }
    }
}

impl GroundTruthRegistry {
    /// Load all ground truth sources from the repository root.
    pub fn load(repo_root: &Path) -> Result<Self> {
        let repo_root = repo_root
            .canonicalize()
            .unwrap_or_else(|_| repo_root.to_path_buf());

        // 1. Workspace Crates (real crates/*/Cargo.toml packages) and [[bin]] targets
        let mut workspace_crates = HashSet::new();
        let mut crate_dirs = HashMap::new();
        let mut known_vox_identifiers = HashSet::new();
        let crates_dir = repo_root.join("crates");
        if crates_dir.is_dir()
            && let Ok(entries) = fs::read_dir(&crates_dir)
        {
            for entry in entries.flatten() {
                let p = entry.path();
                let manifest = p.join("Cargo.toml");
                if p.is_dir()
                    && manifest.is_file()
                    && let Some(dir_name) = p.file_name().and_then(|s| s.to_str())
                {
                    workspace_crates.insert(dir_name.to_string());
                    crate_dirs.insert(dir_name.to_string(), p.clone());
                    if let Ok(toml_text) = fs::read_to_string(&manifest) {
                        let (pkg_opt, bins) = parse_cargo_package_and_bins(&toml_text);
                        if let Some(pkg_name) = pkg_opt {
                            workspace_crates.insert(pkg_name.clone());
                            crate_dirs.insert(pkg_name, p);
                        }
                        for bin_name in bins {
                            known_vox_identifiers.insert(bin_name);
                        }
                    }
                }
            }
        }

        // Known non-crate `vox-*` identifiers (distribution bundles, repo IDs, graph corpora, keyring/HF repo names)
        load_catalog_bundle_ids(&repo_root, &mut known_vox_identifiers);
        load_repository_catalog_ids(&repo_root, &mut known_vox_identifiers);
        load_graph_corpora_ids(&repo_root, &mut known_vox_identifiers);
        for non_crate_id in [
            "vox-mens-index",
            "vox-mens-playground",
            "vox-mens-data-vox-lang",
            "vox-mens-eval-vox-lang-bench",
            "vox-secrets-vault",
            "vox-secrets-env",
            "vox-secrets-local",
            "vox-repository",
            "vox-ops-auth-relay",
            "vox-ops-telemetry-ingest",
            "vox-vscode",
            // CI compile-cache bucket, generated-app binary, web research track
            "vox-sccache",
            "vox-app",
            // Cargo feature of vox-terminal-core and vox-term; sample app under apps/
            "vox-lang",
            "vox-mental-tracker",
            "vox-vuv-hybrid",
            // crates of the private vox-ops repository
            "vox-ops-ludus",
            "vox-plugin-cloud",
        ] {
            known_vox_identifiers.insert(non_crate_id.to_string());
        }

        // Scan workspace root `Cargo.toml` `[workspace.dependencies]` for external crate roots
        let mut external_dep_crates = HashSet::new();
        let root_cargo = repo_root.join("Cargo.toml");
        if root_cargo.is_file()
            && let Ok(toml_text) = fs::read_to_string(&root_cargo)
        {
            external_dep_crates = parse_workspace_dep_crates(&toml_text);
        }

        let mut retired_crates = HashMap::new();
        for &(old_name, replacement, rationale) in RETIRED_CRATE_REPLACEMENTS {
            if !workspace_crates.contains(old_name) && !known_vox_identifiers.contains(old_name) {
                retired_crates.insert(old_name.to_string(), (replacement, rationale));
            }
        }

        // 2. CLI Commands (strictly `vox-cli` surface + live top-level clap aliases)
        let mut cli_commands = HashSet::new();
        let mut cli_parent_groups = HashSet::new();
        let mut retired_cli_commands = HashMap::new();
        for (old_cmd, repl) in [
            ("mens train-uv", "vox mens train --backend qlora"),
            ("schola", "vox mens"),
        ] {
            retired_cli_commands.insert(old_cmd.to_string(), repl.to_string());
        }

        let mut cli_command_spans = HashMap::new();
        let cmd_reg_path = repo_root.join("contracts/cli/command-registry.yaml");
        if cmd_reg_path.is_file()
            && let Ok(content) = fs::read_to_string(&cmd_reg_path)
            && let Ok(parsed) = serde_yaml::from_str::<CommandRegistryFile>(&content)
        {
            cli_command_spans =
                parse_cli_command_spans("contracts/cli/command-registry.yaml", &content);
            for op in parsed.operations {
                if op.surface != "vox-cli" || op.path.is_empty() {
                    continue;
                }
                let full_cmd = op.path.join(" ");
                let status = op.status.as_deref().unwrap_or("active");
                if matches!(status, "retired" | "deprecated") {
                    // The registry records no replacement; an empty string means "retired,
                    // replacement unknown" (explicit entries above keep theirs via `or_default`).
                    retired_cli_commands.entry(full_cmd).or_default();
                    continue;
                }
                cli_commands.insert(full_cmd);
                for k in 1..op.path.len() {
                    cli_parent_groups.insert(op.path[..k].join(" "));
                }
            }
            for builtin in ["help", "version", "exit", "quit", "visus"] {
                cli_commands.insert(builtin.to_string());
            }
            // `vox mens` delegates to `vox-ml-cli`, which owns the `mens hub` and reasoning-eval subcommands.
            for ml_cmd in [
                "mens hub",
                "mens hub sync",
                "mens hub dataset",
                "mens hub download",
                "mens hub publish",
                "mens hub verify",
                "mens eval-reasoning-compare",
                "mens eval-collateral-damage",
                "mens canary",
                "mens canary receipt",
                // Hidden from help and the registry, but run by `vox ci pre-push`.
                "ci dev-loop-guard",
            ] {
                cli_commands.insert(ml_cmd.to_string());
            }
            cli_parent_groups.insert("mens hub".to_string());

            let existing_cmds: Vec<String> = cli_commands.iter().cloned().collect();
            let existing_groups: Vec<String> = cli_parent_groups.iter().cloned().collect();
            for &(alias, canonical) in CLAP_TOP_ALIASES {
                for cmd in &existing_cmds {
                    if cmd == canonical {
                        cli_commands.insert(alias.to_string());
                    } else if let Some(rest) = cmd.strip_prefix(&format!("{canonical} ")) {
                        cli_commands.insert(format!("{alias} {rest}"));
                    }
                }
                for grp in &existing_groups {
                    if grp == canonical {
                        cli_parent_groups.insert(alias.to_string());
                    } else if let Some(rest) = grp.strip_prefix(&format!("{canonical} ")) {
                        cli_parent_groups.insert(format!("{alias} {rest}"));
                    }
                }
            }
        } else {
            for cmd in [
                "check",
                "run",
                "test",
                "build",
                "audit",
                "audit docs",
                "ci",
                "help",
                "version",
            ] {
                cli_commands.insert(cmd.to_string());
            }
            cli_parent_groups.insert("audit".to_string());
            cli_parent_groups.insert("ci".to_string());
        }

        // 3. Environment Variables
        let mut env_vars = HashSet::new();
        let mut env_var_spans = HashMap::new();
        let env_vars_path = repo_root.join("contracts/config/env-vars.v1.yaml");
        if env_vars_path.is_file()
            && let Ok(content) = fs::read_to_string(&env_vars_path)
            && let Ok(parsed) = serde_yaml::from_str::<EnvVarsFile>(&content)
        {
            env_var_spans = parse_named_yaml_entry_spans(
                "contracts/config/env-vars.v1.yaml",
                &content,
                "variables:",
            );
            for v in parsed.variables {
                env_vars.insert(v.name);
            }
        }
        let managed_secrets_path = repo_root.join("contracts/secrets/managed-env-names.v1.json");
        if managed_secrets_path.is_file()
            && let Ok(content) = fs::read_to_string(&managed_secrets_path)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&content)
            && let Some(secrets) = val.get("secrets").and_then(|v| v.as_array())
        {
            for entry in secrets {
                if let Some(canonical) = entry.get("canonical_env").and_then(|v| v.as_str())
                    && !canonical.is_empty()
                {
                    env_vars.insert(canonical.to_string());
                }
                for key in ["aliases", "deprecated_aliases"] {
                    if let Some(arr) = entry.get(key).and_then(|v| v.as_array()) {
                        for alias in arr {
                            if let Some(s) = alias.as_str()
                                && !s.is_empty()
                            {
                                env_vars.insert(s.to_string());
                            }
                        }
                    }
                }
            }
        }
        for v in [
            "RUST_LOG",
            "RUST_BACKTRACE",
            "PATH",
            "HOME",
            "VOX_REPO_ROOT",
            "VOX_WEB_PORT",
            "VOX_PROFILE",
            "VOX_LOG",
            "VOX_HOME",
            "VOX_CACHE_DIR",
            "VOX_CONFIG",
            "VOX_ENV",
            "VOX_FORMAT",
            "VOX_COLOR",
            "VOX_NO_COLOR",
            "VOX_OFFLINE",
            "VOX_TIMEOUT",
            "VOX_SEARCH_WEB_RESEARCH_DISABLED",
            "VOX_RESEARCH_TRIAL_SIGNING_KEY_HEX",
            "VOX_RESEARCH_TRIAL_SIGNER_ALLOWLIST",
            "VOX_RESEARCH_PREFER_FREE_TIER",
            "VOX_MCP_ORCHESTRATOR_RPC_WRITES",
            "VOX_MENS_HF_NAMESPACE",
            "VOX_GUI_PORT",
            "VOX_OPENALEX_API_KEY",
            "VOX_MINICHECK_MODEL",
        ] {
            env_vars.insert(v.to_string());
        }
        // Variables the code reads that still await registration. `vox ci config-registry-parity`
        // and `config-hygiene` keep both lists honest, so a listed variable is real.
        for baseline in [
            "config-registry-baseline.txt",
            "config-hygiene-baseline.txt",
        ] {
            if let Ok(text) = fs::read_to_string(repo_root.join("contracts/config").join(baseline))
            {
                env_vars.extend(
                    text.lines()
                        .filter_map(|l| l.rsplit('|').next())
                        .map(str::trim)
                        .filter(|v| v.starts_with("VOX_"))
                        .map(str::to_string),
                );
            }
        }
        // Variables a service in the repo's compose files is given.
        for entry in fs::read_dir(repo_root.join("docker"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if let Ok(text) = fs::read_to_string(entry.path()) {
                env_vars.extend(
                    text.lines()
                        .filter_map(|l| l.trim().split_once(": ").map(|(k, _)| k))
                        .filter(|k| k.starts_with("VOX_"))
                        .map(str::to_string),
                );
            }
        }
        collect_vox_env_vars_from_source_file(
            &repo_root.join("crates/vox-config/src/config_registry.rs"),
            &mut env_vars,
        );
        let secrets_spec_dir = repo_root.join("crates/vox-secrets/src/spec/registry");
        if secrets_spec_dir.is_dir()
            && let Ok(entries) = fs::read_dir(&secrets_spec_dir)
        {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    collect_vox_env_vars_from_source_file(&p, &mut env_vars);
                }
            }
        }

        // 4. Config Keys
        let mut config_keys = HashSet::new();
        let cfg_path = repo_root.join("contracts/config/registry.v1.yaml");
        if cfg_path.is_file()
            && let Ok(content) = fs::read_to_string(&cfg_path)
            && let Ok(parsed) = serde_yaml::from_str::<ConfigRegistryFile>(&content)
        {
            for k in parsed.knobs {
                if let Some(ev) = k.env_var {
                    env_vars.insert(ev);
                }
                config_keys.insert(k.name);
            }
        }

        // 5. MCP Tools (`::`-namespaced names like `vox_compiler::ast_inspect`)
        let mut known_mcp_tools = HashSet::new();
        let mut mcp_tool_spans = HashMap::new();
        let mcp_tools_path = repo_root.join("contracts/mcp/tool-registry.canonical.yaml");
        if mcp_tools_path.is_file()
            && let Ok(content) = fs::read_to_string(&mcp_tools_path)
            && let Ok(parsed) = serde_yaml::from_str::<McpToolRegistryFile>(&content)
        {
            mcp_tool_spans = parse_named_yaml_entry_spans(
                "contracts/mcp/tool-registry.canonical.yaml",
                &content,
                "tools:",
            );
            for t in parsed.tools {
                if !t.name.is_empty() {
                    known_mcp_tools.insert(t.name);
                }
            }
        }

        // 6. Retired Symbols
        let mut retired_symbols = Vec::new();
        let retired_path = repo_root.join("contracts/documentation/retired-symbols.v1.yaml");
        if retired_path.is_file()
            && let Ok(content) = fs::read_to_string(&retired_path)
            && let Ok(parsed) = serde_yaml::from_str::<RetiredSymbolsFile>(&content)
        {
            for s in parsed.symbols {
                if let Ok(re) = Regex::new(&s.pattern) {
                    retired_symbols.push(CompiledRetiredSymbol {
                        id: s.id,
                        regex: re,
                        replacement: s.replacement,
                        rationale: s.rationale,
                    });
                }
            }
        }

        Ok(Self {
            repo_root,
            workspace_crates,
            external_dep_crates,
            crate_dirs,
            known_vox_identifiers,
            known_mcp_tools,
            retired_crates,
            cli_commands,
            cli_parent_groups,
            retired_cli_commands,
            cli_command_spans,
            mcp_tool_spans,
            env_var_spans,
            env_vars,
            config_keys,
            retired_symbols,
            symbol_cache: RwLock::new(HashMap::new()),
            ast_span_cache: RwLock::new(HashMap::new()),
            source_cache: RwLock::new(HashMap::new()),
            code_name_files: OnceLock::new(),
        })
    }

    /// Construct an empty registry for fallback / testing.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            repo_root: std::path::PathBuf::new(),
            workspace_crates: HashSet::new(),
            external_dep_crates: HashSet::new(),
            crate_dirs: HashMap::new(),
            known_vox_identifiers: HashSet::new(),
            known_mcp_tools: HashSet::new(),
            retired_crates: HashMap::new(),
            cli_commands: HashSet::new(),
            cli_parent_groups: HashSet::new(),
            retired_cli_commands: HashMap::new(),
            cli_command_spans: HashMap::new(),
            mcp_tool_spans: HashMap::new(),
            env_var_spans: HashMap::new(),
            env_vars: HashSet::new(),
            config_keys: HashSet::new(),
            retired_symbols: Vec::new(),
            symbol_cache: RwLock::new(HashMap::new()),
            ast_span_cache: RwLock::new(HashMap::new()),
            source_cache: RwLock::new(HashMap::new()),
            code_name_files: OnceLock::new(),
        }
    }

    fn get_or_build_ast_span_index(&self, crate_name: &str) -> Option<Arc<CrateAstSpanIndex>> {
        if let Ok(guard) = self.ast_span_cache.read()
            && let Some(idx) = guard.get(crate_name)
        {
            return Some(Arc::clone(idx));
        }

        let crate_dir = self
            .crate_dirs
            .get(crate_name)
            .cloned()
            .unwrap_or_else(|| self.repo_root.join("crates").join(crate_name));
        let src_dir = crate_dir.join("src");
        if !src_dir.is_dir() {
            return None;
        }

        let built = Arc::new(build_crate_ast_span_index(&self.repo_root, &src_dir));
        if let Ok(mut guard) = self.ast_span_cache.write() {
            let entry = guard
                .entry(crate_name.to_string())
                .or_insert_with(|| Arc::clone(&built));
            return Some(Arc::clone(entry));
        }
        Some(built)
    }

    /// Resolve a CLI command string (e.g. `vox audit docs` or `cargo run -p vox-cli -- ci wiki-sync`)
    /// to its full YAML entry block in `contracts/cli/command-registry.yaml`.
    #[must_use]
    pub fn resolve_cli_command_span(&self, cmd: &str) -> Option<EvidenceSpan> {
        let norm = cmd.trim();
        if let Some(after_cargo) = norm.strip_prefix("cargo run -p ") {
            let pkg = after_cargo.split_whitespace().next().unwrap_or("");
            if pkg != "vox-cli" {
                return None;
            }
        }
        if norm == "vox" {
            return None;
        }
        let cmd_str = norm
            .strip_prefix("cargo run -p vox-cli")
            .or_else(|| norm.strip_prefix("vox "))
            .unwrap_or(norm)
            .trim();

        let mut tokens = cmd_str.split_whitespace().peekable();
        while let Some(&tok) = tokens.peek() {
            if matches!(
                tok,
                "--" | "--json" | "--quiet" | "-q" | "--release" | "--interp"
            ) {
                tokens.next();
            } else if matches!(tok, "--features" | "--mode" | "--caps") {
                tokens.next();
                tokens.next();
            } else {
                break;
            }
        }

        let subcmds: Vec<&str> = tokens.take_while(|w| !w.starts_with('-')).collect();
        if subcmds.is_empty() {
            return None;
        }

        let alias_canonical = CLAP_TOP_ALIASES
            .iter()
            .find(|&&(alias, _)| alias == subcmds[0])
            .map(|&(_, canonical)| canonical);

        for k in (1..=subcmds.len()).rev() {
            let direct = subcmds[..k].join(" ");
            if let Some(span) = self.cli_command_spans.get(&direct)
                && is_permitted_evidence_rel_path(&self.repo_root, &span.rel_path)
            {
                return Some(span.to_evidence_span());
            }
            if let Some(canon) = alias_canonical {
                let mut aliased = Vec::with_capacity(k);
                aliased.push(canon);
                aliased.extend_from_slice(&subcmds[1..k]);
                let key = aliased.join(" ");
                if let Some(span) = self.cli_command_spans.get(&key)
                    && is_permitted_evidence_rel_path(&self.repo_root, &span.rel_path)
                {
                    return Some(span.to_evidence_span());
                }
            }
        }
        None
    }

    /// Resolve an MCP tool name (e.g. `vox_repo_status`) to its full YAML entry block in
    /// `contracts/mcp/tool-registry.canonical.yaml`.
    #[must_use]
    pub fn resolve_mcp_tool_span(&self, tool: &str) -> Option<EvidenceSpan> {
        let span = self.mcp_tool_spans.get(tool.trim())?;
        if !is_permitted_evidence_rel_path(&self.repo_root, &span.rel_path) {
            return None;
        }
        Some(span.to_evidence_span())
    }

    /// Resolve an environment variable name (e.g. `VOX_DB_URL`) to its full YAML entry block in
    /// `contracts/config/env-vars.v1.yaml`.
    #[must_use]
    pub fn resolve_env_var_span(&self, var: &str) -> Option<EvidenceSpan> {
        let span = self.env_var_spans.get(var.trim())?;
        if !is_permitted_evidence_rel_path(&self.repo_root, &span.rel_path) {
            return None;
        }
        Some(span.to_evidence_span())
    }

    /// Resolve overview evidence spans for a workspace crate: its `Cargo.toml` `[package]` block
    /// (up to 25 lines) and, if `src/lib.rs` begins with `//!` module docs, lines `1..=k` (up to 30 lines).
    #[must_use]
    pub fn resolve_crate_overview_spans(&self, crate_name: &str) -> Vec<EvidenceSpan> {
        let mut out = Vec::new();
        let crate_dir = self
            .crate_dirs
            .get(crate_name.trim())
            .cloned()
            .unwrap_or_else(|| self.repo_root.join("crates").join(crate_name.trim()));
        if !crate_dir.is_dir() {
            return out;
        }
        let rel_dir = crate_dir
            .strip_prefix(&self.repo_root)
            .unwrap_or(&crate_dir)
            .to_string_lossy()
            .replace('\\', "/");

        let cargo_rel = format!("{rel_dir}/Cargo.toml");
        if is_permitted_evidence_rel_path(&self.repo_root, &cargo_rel)
            && let Ok(content) =
                vox_bounded_fs::read_utf8_path_capped(&crate_dir.join("Cargo.toml"))
        {
            let lines: Vec<&str> = content.lines().collect();
            if !lines.is_empty() {
                let start_idx = lines
                    .iter()
                    .position(|l| l.trim() == "[package]")
                    .unwrap_or(0);
                let mut end_exclusive = lines.len();
                if lines[start_idx].trim() == "[package]" {
                    for (idx, line) in lines.iter().enumerate().skip(start_idx + 1) {
                        let t = line.trim();
                        if t.starts_with('[') && t.ends_with(']') {
                            end_exclusive = idx;
                            break;
                        }
                    }
                }
                while end_exclusive > start_idx + 1 && lines[end_exclusive - 1].trim().is_empty() {
                    end_exclusive -= 1;
                }
                let capped_end = end_exclusive
                    .min(start_idx + 25)
                    .max(start_idx + 1)
                    .min(lines.len());
                out.push(EvidenceSpan {
                    citation: format!("[{cargo_rel}:L{}-L{capped_end}]", start_idx + 1),
                    text: lines[start_idx..capped_end].join("\n"),
                });
            }
        }

        let lib_rel = format!("{rel_dir}/src/lib.rs");
        if is_permitted_evidence_rel_path(&self.repo_root, &lib_rel)
            && let Ok(content) =
                vox_bounded_fs::read_utf8_path_capped(&crate_dir.join("src/lib.rs"))
        {
            let lines: Vec<&str> = content.lines().collect();
            if lines
                .first()
                .is_some_and(|l| l.trim_start().starts_with("//!"))
            {
                let doc_len = lines
                    .iter()
                    .take(30)
                    .take_while(|l| l.trim_start().starts_with("//!"))
                    .count();
                if doc_len > 0 {
                    out.push(EvidenceSpan {
                        citation: format!("[{lib_rel}:L1-L{doc_len}]"),
                        text: lines[..doc_len].join("\n"),
                    });
                }
            }
        }

        out
    }

    /// Resolve a symbol query (`crate_mod::...::Symbol`, `crate_mod::...::Type::method`, or
    /// `<rel_file>#<Symbol>`) to its primary definition span (capped at 80 lines) plus up to
    /// 2 direct 1-hop referenced struct/const/callee spans in the same crate.
    #[must_use]
    pub fn resolve_symbol_evidence_spans(&self, symbol_query: &str) -> Vec<EvidenceSpan> {
        let query = symbol_query.trim();
        if query.is_empty() {
            return Vec::new();
        }

        let mut file_lines: HashMap<String, Vec<String>> = HashMap::new();
        let read_span = |span: &IndexedAstSpan,
                         file_lines: &mut HashMap<String, Vec<String>>|
         -> Option<EvidenceSpan> {
            if !is_permitted_evidence_rel_path(&self.repo_root, &span.rel_path) {
                return None;
            }
            let lines = match file_lines.entry(span.rel_path.clone()) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let full = self.repo_root.join(&span.rel_path);
                    let content = vox_bounded_fs::read_utf8_path_capped(&full).ok()?;
                    let vec_lines: Vec<String> = content.lines().map(ToString::to_string).collect();
                    e.insert(vec_lines)
                }
            };
            if span.start_line < 1 || span.start_line > lines.len() {
                return None;
            }
            let end = span
                .end_line
                .min(span.start_line.saturating_add(MAX_EVIDENCE_SPAN_LINES - 1))
                .min(lines.len())
                .max(span.start_line);
            Some(EvidenceSpan {
                citation: format!("[{}:L{}-L{}]", span.rel_path, span.start_line, end),
                text: lines[span.start_line - 1..end].join("\n"),
            })
        };

        let collect_with_one_hop = |idx: &CrateAstSpanIndex,
                                    primary_id: &str,
                                    file_lines: &mut HashMap<String, Vec<String>>|
         -> Vec<EvidenceSpan> {
            let mut out = Vec::new();
            let Some(primary_span) = idx.nodes_by_id.get(primary_id) else {
                return out;
            };
            let Some(primary_ev) = read_span(primary_span, file_lines) else {
                return out;
            };
            let mut seen_citations = HashSet::new();
            seen_citations.insert(primary_ev.citation.clone());
            out.push(primary_ev);

            if let Some(targets) = idx.outgoing_edges.get(primary_id) {
                for target_id in targets.iter().take(2) {
                    if let Some(target_span) = idx.nodes_by_id.get(target_id)
                        && let Some(ev) = read_span(target_span, file_lines)
                        && seen_citations.insert(ev.citation.clone())
                    {
                        out.push(ev);
                    }
                }
            }
            out
        };

        // Form 1: `<rel_file>#<Symbol>`
        if let Some((raw_rel, raw_sym)) = query.split_once('#') {
            let mut rel = raw_rel.trim().replace('\\', "/");
            while let Some(stripped) = rel.strip_prefix("./") {
                rel = stripped.to_string();
            }
            let sym = raw_sym.trim();
            if sym.is_empty() || !is_permitted_evidence_rel_path(&self.repo_root, &rel) {
                return Vec::new();
            }

            if let Some(after_crates) = rel.strip_prefix("crates/")
                && rel.ends_with(".rs")
                && let Some(crate_name) = after_crates.split('/').next()
                && let Some(idx) = self.get_or_build_ast_span_index(crate_name)
                && let Some(primary_id) = pick_ast_node_in_file(&idx, &rel, sym)
            {
                return collect_with_one_hop(&idx, &primary_id, &mut file_lines);
            }

            let full = self.repo_root.join(&rel);
            if full.is_file()
                && let Ok(content) = vox_bounded_fs::read_utf8_path_capped(&full)
                && let Some((start, end, _)) =
                    vox_graph_reader::ast::find_symbol_span_in_file(&full, &content, sym)
            {
                let lines: Vec<&str> = content.lines().collect();
                if start >= 1 && start <= lines.len() {
                    let capped_end = end
                        .min(start.saturating_add(MAX_EVIDENCE_SPAN_LINES - 1))
                        .min(lines.len())
                        .max(start);
                    return vec![EvidenceSpan {
                        citation: format!("[{rel}:L{start}-L{capped_end}]"),
                        text: lines[start - 1..capped_end].join("\n"),
                    }];
                }
            }
            return Vec::new();
        }

        // Form 2: `crate_mod::...::Symbol` or `crate_mod::...::Type::method`
        if query.contains("::") {
            let parts: Vec<&str> = query
                .split("::")
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect();
            if parts.len() < 2 {
                return Vec::new();
            }
            let crate_name = parts[0].replace('_', "-");
            let Some(idx) = self.get_or_build_ast_span_index(&crate_name) else {
                return Vec::new();
            };
            if let Some(primary_id) = pick_ast_node_in_crate(&idx, &parts) {
                return collect_with_one_hop(&idx, &primary_id, &mut file_lines);
            }
        }

        Vec::new()
    }

    /// Text of the file at `place`, or of every Rust source and manifest under it when it is a
    /// folder in `crates/`. Read once per registry; test code is left out because it holds sample
    /// values, not the behaviour a page describes.
    pub(crate) fn source_texts(&self, place: &str) -> Arc<Vec<SourceText>> {
        if let Ok(guard) = self.source_cache.read()
            && let Some(found) = guard.get(place)
        {
            return Arc::clone(found);
        }
        let texts = self
            .source_rels(place)
            .into_iter()
            .filter_map(|rel| {
                let text = self.read_non_test_source(&rel)?;
                let lower = text.to_ascii_lowercase();
                let line_starts = std::iter::once(0)
                    .chain(text.match_indices('\n').map(|(i, _)| i + 1))
                    .filter(|start| *start < text.len())
                    .collect();
                Some(SourceText {
                    rel,
                    text,
                    lower,
                    line_starts,
                })
            })
            .collect();
        let built = Arc::new(texts);
        if let Ok(mut guard) = self.source_cache.write() {
            guard.insert(place.to_string(), Arc::clone(&built));
        }
        built
    }

    fn source_rels(&self, place: &str) -> Vec<String> {
        let full = self.repo_root.join(place);
        let mut rels: Vec<String> = Vec::new();
        if full.is_file() {
            rels.push(place.to_string());
        } else if place.starts_with("crates/") && !place.split('/').any(|seg| seg == "..") {
            for entry in walkdir::WalkDir::new(&full)
                .follow_links(false)
                .sort_by_file_name()
                .into_iter()
                .filter_entry(|e| {
                    !matches!(
                        e.file_name().to_str(),
                        Some("tests" | "target" | "node_modules")
                    )
                })
                .flatten()
            {
                let Ok(rel) = entry.path().strip_prefix(&self.repo_root) else {
                    continue;
                };
                let rel = rel.to_string_lossy().replace('\\', "/");
                if (rel.ends_with(".rs") || rel.ends_with("/Cargo.toml"))
                    && !rel.ends_with("/tests.rs")
                {
                    rels.push(rel);
                }
            }
        }
        rels
    }

    fn read_non_test_source(&self, rel: &str) -> Option<String> {
        if !is_permitted_evidence_rel_path(&self.repo_root, rel) {
            return None;
        }
        let raw = vox_bounded_fs::read_utf8_path_capped(&self.repo_root.join(rel)).ok()?;
        static TEST_MOD: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let test_mod = TEST_MOD.get_or_init(|| {
            Regex::new(r"\n#\[cfg\(test\)\]\n(?:#\[[^\n]*\]\n)*(?:pub(?:\([^)]*\))? )?mod ")
                .expect("valid test module regex")
        });
        let text = test_mod.split(&raw).next()?;
        Some(text.to_string())
    }

    /// The few crate source files that use the code name `name` (`snake_case`, `CamelCase`, or a
    /// bare file name like `foo.rs`); empty when it is unknown or used too widely to be specific.
    pub(crate) fn files_using_code_name(&self, name: &str) -> &[String] {
        let index = self.code_name_files.get_or_init(|| {
            let ident = Regex::new(r"[A-Za-z][A-Za-z0-9]*(?:_[A-Za-z0-9]+|[a-z0-9][A-Z])\w*")
                .expect("static regex");
            let mut index: HashMap<String, Vec<String>> = HashMap::new();
            for rel in self.source_rels("crates/") {
                let Some(text) = self.read_non_test_source(&rel) else {
                    continue;
                };
                let base = rel.rsplit('/').next().unwrap_or(&rel);
                let mut names: HashSet<&str> = ident.find_iter(&text).map(|m| m.as_str()).collect();
                names.insert(base);
                for n in names {
                    let files = index.entry(n.to_string()).or_default();
                    if files.len() <= MAX_FILES_PER_CODE_NAME {
                        files.push(rel.clone());
                    }
                }
            }
            index.retain(|_, files| files.len() <= MAX_FILES_PER_CODE_NAME);
            index
        });
        index.get(name).map_or(&[], Vec::as_slice)
    }

    fn get_or_build_crate_index(&self, crate_name: &str) -> Option<Arc<CrateSymbolIndex>> {
        if let Ok(guard) = self.symbol_cache.read()
            && let Some(idx) = guard.get(crate_name)
        {
            return Some(Arc::clone(idx));
        }

        let crate_dir = self
            .crate_dirs
            .get(crate_name)
            .cloned()
            .unwrap_or_else(|| self.repo_root.join("crates").join(crate_name));
        let src_dir = crate_dir.join("src");
        if !src_dir.is_dir() {
            return None;
        }

        let built = Arc::new(build_crate_symbol_index(&src_dir, &self.workspace_crates));
        if let Ok(mut guard) = self.symbol_cache.write() {
            let entry = guard
                .entry(crate_name.to_string())
                .or_insert_with(|| Arc::clone(&built));
            return Some(Arc::clone(entry));
        }
        Some(built)
    }

    fn resolve_crate_symbol(&self, crate_name: &str, subpath: &str, depth: u8) -> bool {
        if depth > 2 {
            return false;
        }
        let Some(idx) = self.get_or_build_crate_index(crate_name) else {
            return false;
        };
        if subpath.is_empty() || idx.exact_paths.contains(subpath) {
            return true;
        }
        if let Some((parent, _)) = subpath.rsplit_once("::")
            && idx.type_paths.contains(parent)
        {
            return true;
        }
        if let Some((first, rest)) = subpath.split_once("::")
            && let Some(ext_crate) = idx.external_reexports.get(first)
            && self.resolve_crate_symbol(ext_crate, rest, depth + 1)
        {
            return true;
        }
        for glob_pref in &idx.glob_prefixes {
            let candidate = format!("{glob_pref}::{subpath}");
            if idx.exact_paths.contains(&candidate) {
                return true;
            }
            if let Some((parent, _)) = candidate.rsplit_once("::")
                && idx.type_paths.contains(parent)
            {
                return true;
            }
            let as_crate = glob_pref.replace('_', "-");
            if self.workspace_crates.contains(&as_crate)
                && self.resolve_crate_symbol(&as_crate, subpath, depth + 1)
            {
                return true;
            }
        }
        // Follow `pub use x::*` through nested modules (`hir::T` -> `hir::nodes::T` ->
        // `hir::nodes::decl::T`), nearest first. The cap stops a module that re-exports itself.
        let mut paths = vec![subpath.to_string()];
        paths.extend(idx.glob_prefixes.iter().map(|g| format!("{g}::{subpath}")));
        let mut next = 0;
        while next < paths.len() && paths.len() < 256 {
            let path = paths[next].clone();
            next += 1;
            for (mod_pref, target_pref) in &idx.sub_globs {
                let Some(after_mod) = path
                    .strip_prefix(mod_pref.as_str())
                    .and_then(|r| r.strip_prefix("::"))
                else {
                    continue;
                };
                let candidate = format!("{target_pref}::{after_mod}");
                if idx.exact_paths.contains(&candidate)
                    || candidate
                        .rsplit_once("::")
                        .is_some_and(|(parent, _)| idx.type_paths.contains(parent))
                {
                    return true;
                }
                if !paths.contains(&candidate) {
                    paths.push(candidate);
                }
            }
        }
        false
    }

    /// The canonical replacement for `crate_name` when it is an *exact* entry of the retired
    /// crate rename table. Unlike the regex-based `retired-symbols.v1.yaml` patterns, this never
    /// matches a longer name (`vox-dei-d`) or a command containing the name, so it is the only
    /// retirement source safe for automatic rewriting.
    #[must_use]
    pub fn exact_retired_crate_replacement(&self, crate_name: &str) -> Option<&'static str> {
        self.retired_crates.get(crate_name).map(|&(r, _)| r)
    }

    /// Resolve an extracted mention against ground truth.
    #[must_use]
    pub fn resolve_mention(&self, mention: &ExtractedMention) -> ResolvedMention {
        // Step A: Check retired symbols contract first
        for retired in &self.retired_symbols {
            if retired.regex.is_match(&mention.raw_text) {
                return ResolvedMention {
                    extracted: mention.clone(),
                    status: ResolutionStatus::Retired,
                    replacement: retired.replacement.clone(),
                    rationale: retired.rationale.clone(),
                };
            }
        }

        // Step B: Resolve by kind
        match mention.kind {
            MentionKind::FilePath => {
                let target = mention
                    .normalized_target
                    .split('#')
                    .next()
                    .unwrap_or(&mention.normalized_target)
                    .split(':')
                    .next()
                    .unwrap_or(&mention.normalized_target)
                    .trim_end_matches('/');
                let direct = self.repo_root.join(target);
                if direct.exists() {
                    return ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    };
                }

                // Relative to source file
                let source_parent = Path::new(&mention.source_file)
                    .parent()
                    .unwrap_or(Path::new(""));
                let rel = self.repo_root.join(source_parent).join(target);
                if rel.exists() {
                    return ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    };
                }

                // Build/cache outputs (`dist`, `target`, ...) exist per-environment,
                // not per-docs; their absence is not a docs deficit.
                if is_gitignored(&self.repo_root, target) {
                    return ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    };
                }

                ResolvedMention {
                    extracted: mention.clone(),
                    status: ResolutionStatus::Missing,
                    replacement: None,
                    rationale: Some(format!("Path {} does not exist in repo", target)),
                }
            }
            MentionKind::CrateName => {
                let target = mention.normalized_target.as_str();
                if let Some(&(replacement, rationale)) = self.retired_crates.get(target) {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Retired,
                        replacement: Some(replacement.to_string()),
                        rationale: Some(rationale.to_string()),
                    }
                } else if self.workspace_crates.contains(target)
                    || self.known_vox_identifiers.contains(target)
                    || target.starts_with("vox-mens-qwen")
                {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    }
                } else if target.starts_with("vox-") {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Missing,
                        replacement: None,
                        rationale: Some(format!(
                            "Crate or bundle '{}' not found in workspace Cargo.toml or catalog.toml",
                            target
                        )),
                    }
                } else {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Ambiguous,
                        replacement: None,
                        rationale: None,
                    }
                }
            }
            MentionKind::CliCommand => {
                let norm = mention.normalized_target.trim();
                if let Some(after_cargo) = norm.strip_prefix("cargo run -p ") {
                    let pkg = after_cargo.split_whitespace().next().unwrap_or("");
                    if pkg != "vox-cli" && self.workspace_crates.contains(pkg) {
                        return ResolvedMention {
                            extracted: mention.clone(),
                            status: ResolutionStatus::Resolved,
                            replacement: None,
                            rationale: None,
                        };
                    }
                }

                let cmd_str = norm
                    .strip_prefix("cargo run -p vox-cli")
                    .or_else(|| norm.strip_prefix("vox "))
                    .unwrap_or(norm)
                    .trim();

                let mut tokens = cmd_str.split_whitespace().peekable();
                while let Some(&tok) = tokens.peek() {
                    if matches!(
                        tok,
                        "--" | "--json" | "--quiet" | "-q" | "--release" | "--interp"
                    ) {
                        tokens.next();
                    } else if matches!(tok, "--features" | "--mode" | "--caps") {
                        tokens.next();
                        tokens.next();
                    } else {
                        break;
                    }
                }

                let subcmds: Vec<&str> = tokens.take_while(|w| !w.starts_with('-')).collect();
                if subcmds.is_empty() {
                    return ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    };
                }

                let full = subcmds.join(" ");
                let retired_repl = self
                    .retired_cli_commands
                    .get(&full)
                    .or_else(|| {
                        if subcmds.len() >= 2 {
                            self.retired_cli_commands.get(&subcmds[..2].join(" "))
                        } else {
                            None
                        }
                    })
                    .or_else(|| self.retired_cli_commands.get(subcmds[0]));
                if let Some(repl) = retired_repl {
                    return ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Retired,
                        replacement: (!repl.is_empty()).then(|| repl.clone()),
                        rationale: Some(format!("CLI command '{}' is retired/deprecated", cmd_str)),
                    };
                }

                let mut matched_len = 0usize;
                for k in (1..=subcmds.len()).rev() {
                    let cand = subcmds[..k].join(" ");
                    if self.cli_commands.contains(&cand) {
                        matched_len = k;
                        break;
                    }
                }

                if matched_len == 0 {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Missing,
                        replacement: None,
                        rationale: Some(format!(
                            "CLI subcommand '{}' not found in command registry",
                            cmd_str
                        )),
                    }
                } else if matched_len < subcmds.len()
                    && self
                        .cli_parent_groups
                        .contains(&subcmds[..matched_len].join(" "))
                {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Missing,
                        replacement: None,
                        rationale: Some(format!(
                            "CLI subcommand '{}' not found under '{}'",
                            subcmds[matched_len],
                            subcmds[..matched_len].join(" ")
                        )),
                    }
                } else {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    }
                }
            }
            MentionKind::EnvVar => {
                if self.env_vars.contains(&mention.normalized_target) {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    }
                } else if mention.normalized_target.starts_with("VOX_") {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Missing,
                        replacement: None,
                        rationale: Some(format!(
                            "Env var {} not found in env-vars contract",
                            mention.normalized_target
                        )),
                    }
                } else {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Ambiguous,
                        replacement: None,
                        rationale: None,
                    }
                }
            }
            MentionKind::ConfigKey => {
                if self.config_keys.contains(&mention.normalized_target) {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    }
                } else {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Ambiguous,
                        replacement: None,
                        rationale: None,
                    }
                }
            }
            MentionKind::RustSymbol => {
                if self.known_mcp_tools.contains(&mention.normalized_target) {
                    return ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    };
                }
                let mut parts = mention.normalized_target.split("::");
                let root_mod = parts.next().unwrap_or("");
                let subpath = parts.collect::<Vec<_>>().join("::");
                let mod_as_crate = root_mod.replace('_', "-");

                if let Some(&(replacement, rationale)) = self.retired_crates.get(&mod_as_crate) {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Retired,
                        // Keep the symbol path: `vox_mcp::a::B` -> `vox_orchestrator_mcp::a::B`.
                        replacement: Some(if subpath.is_empty() {
                            replacement.replace('-', "_")
                        } else {
                            format!("{}::{subpath}", replacement.replace('-', "_"))
                        }),
                        rationale: Some(rationale.to_string()),
                    }
                } else if is_std_or_lint_root(root_mod)
                    || (!self.workspace_crates.contains(&mod_as_crate)
                        && self
                            .external_dep_crates
                            .contains(&root_mod.replace('-', "_")))
                {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Resolved,
                        replacement: None,
                        rationale: None,
                    }
                } else if self.workspace_crates.contains(&mod_as_crate) {
                    if self.resolve_crate_symbol(&mod_as_crate, &subpath, 0) {
                        ResolvedMention {
                            extracted: mention.clone(),
                            status: ResolutionStatus::Resolved,
                            replacement: None,
                            rationale: None,
                        }
                    } else {
                        ResolvedMention {
                            extracted: mention.clone(),
                            status: ResolutionStatus::Missing,
                            replacement: None,
                            rationale: Some(format!(
                                "Symbol '{}' not found in crate '{}'",
                                mention.normalized_target, mod_as_crate
                            )),
                        }
                    }
                } else {
                    ResolvedMention {
                        extracted: mention.clone(),
                        status: ResolutionStatus::Ambiguous,
                        replacement: None,
                        rationale: Some(format!(
                            "Symbol prefix '{}' could not be resolved to a known crate",
                            root_mod
                        )),
                    }
                }
            }
        }
    }
}

/// Parse `[workspace.dependencies]` crate identifiers (normalized `-` -> `_`) from root Cargo.toml.
fn parse_workspace_dep_crates(cargo_toml: &str) -> HashSet<String> {
    let mut deps = HashSet::new();
    let mut in_ws_deps = false;
    for raw_line in cargo_toml.lines() {
        let line = raw_line.split('#').next().unwrap_or(raw_line).trim();
        if line.starts_with('[') {
            in_ws_deps = line == "[workspace.dependencies]";
            continue;
        }
        if !in_ws_deps || line.is_empty() {
            continue;
        }
        if let Some((lhs, _)) = line.split_once('=') {
            let key = lhs.trim().trim_matches('"');
            let root = key.split('.').next().unwrap_or("").trim();
            if !root.is_empty() {
                deps.insert(root.replace('-', "_"));
            }
        }
    }
    deps
}

/// Extract quoted `"VOX_..."` constants from config/secrets Rust registries, stopping at `#[cfg(test)]`.
fn collect_vox_env_vars_from_source_file(path: &Path, out: &mut HashSet<String>) {
    let Ok(content) = fs::read_to_string(path) else {
        return;
    };
    let active = content.split("#[cfg(test)]").next().unwrap_or(&content);
    let mut rest = active;
    while let Some(pos) = rest.find("\"VOX_") {
        let after_quote = &rest[pos + 1..];
        if let Some(end) = after_quote.find('"') {
            let cand = &after_quote[..end];
            if !cand.is_empty()
                && cand
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            {
                out.insert(cand.to_string());
            }
            rest = &after_quote[end + 1..];
        } else {
            break;
        }
    }
}

fn is_std_or_lint_root(root_mod: &str) -> bool {
    matches!(
        root_mod,
        "std"
            | "core"
            | "alloc"
            | "crate"
            | "Self"
            | "super"
            | "clippy"
            | "rust"
            | "rustc"
            | "rustdoc"
            | "Option"
            | "Result"
            | "Vec"
            | "String"
            | "Box"
            | "Arc"
            | "Rc"
            | "Path"
            | "PathBuf"
            | "HashMap"
            | "HashSet"
            | "BTreeMap"
            | "BTreeSet"
            | "Mutex"
            | "RwLock"
            | "Duration"
            | "Instant"
            | "Cow"
            | "Pin"
            | "Future"
            | "Iterator"
            | "From"
            | "Into"
            | "TryFrom"
            | "Default"
            | "Clone"
            | "Copy"
            | "Debug"
            | "Display"
            | "Error"
            | "Ordering"
            | "PhantomData"
            | "Hash"
            | "Eq"
            | "PartialEq"
            | "Ord"
            | "PartialOrd"
            | "Send"
            | "Sync"
    )
}

fn qualify_path(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}::{name}")
    }
}

fn module_segments_for_rs_path(src_dir: &Path, path: &Path) -> Vec<String> {
    let Ok(rel) = path.strip_prefix(src_dir) else {
        return Vec::new();
    };
    let mut segs: Vec<String> = rel
        .iter()
        .filter_map(|s| s.to_str())
        .map(ToString::to_string)
        .collect();
    if let Some(last) = segs.pop() {
        let stem = last.strip_suffix(".rs").unwrap_or(&last);
        if stem != "lib" && stem != "main" && stem != "mod" {
            segs.push(stem.to_string());
        }
    }
    segs
}

fn insert_reexport_symbol(mod_prefix: &str, name: &str, idx: &mut CrateSymbolIndex) {
    let q = qualify_path(mod_prefix, name);
    if name.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
        idx.type_paths.insert(q.clone());
    }
    idx.exact_paths.insert(q);
}

fn record_pub_use_tree(
    use_expr: &str,
    mod_prefix: &str,
    workspace_crates: &HashSet<String>,
    idx: &mut CrateSymbolIndex,
) {
    let body = use_expr.trim().trim_end_matches(';').trim();
    if let Some(prefix) = body.strip_suffix("::*") {
        let cleaned = prefix
            .trim()
            .trim_start_matches("crate::")
            .trim_start_matches("self::");
        if mod_prefix.is_empty() && !cleaned.is_empty() {
            idx.glob_prefixes.push(cleaned.to_string());
        } else if !mod_prefix.is_empty() && !cleaned.is_empty() {
            let target_pref = if prefix.trim().starts_with("crate::") {
                cleaned.to_string()
            } else {
                qualify_path(mod_prefix, cleaned)
            };
            idx.sub_globs.push((mod_prefix.to_string(), target_pref));
        }
        return;
    }

    if let Some((before_brace, inside_brace)) = body.split_once('{') {
        let base = before_brace.trim().trim_end_matches("::");
        let inside = inside_brace
            .rsplit_once('}')
            .map(|(inner, _)| inner)
            .unwrap_or(inside_brace);
        for item in inside.split(',') {
            let entry = item.trim();
            if entry.is_empty() {
                continue;
            }
            if let Some((orig, alias)) = entry.split_once(" as ") {
                let name = alias.trim();
                let orig_path = if base.is_empty() {
                    orig.trim().to_string()
                } else {
                    format!("{base}::{}", orig.trim())
                };
                if !name.is_empty() && name != "_" {
                    insert_reexport_symbol(mod_prefix, name, idx);
                    let as_crate = orig_path.replace('_', "-");
                    if mod_prefix.is_empty() && workspace_crates.contains(&as_crate) {
                        idx.external_reexports.insert(name.to_string(), as_crate);
                    }
                }
            } else {
                let leaf = entry.split("::").last().unwrap_or(entry).trim();
                if !leaf.is_empty() && leaf != "self" && leaf != "*" {
                    insert_reexport_symbol(mod_prefix, leaf, idx);
                }
            }
        }
        return;
    }

    if let Some((orig, alias)) = body.split_once(" as ") {
        let name = alias.trim();
        let orig_trimmed = orig.trim();
        if !name.is_empty() && name != "_" {
            insert_reexport_symbol(mod_prefix, name, idx);
            let as_crate = orig_trimmed.replace('_', "-");
            if mod_prefix.is_empty() && workspace_crates.contains(&as_crate) {
                idx.external_reexports.insert(name.to_string(), as_crate);
            }
        }
        return;
    }

    if let Some(leaf) = body.split("::").last() {
        let leaf = leaf.trim();
        if !leaf.is_empty() && leaf != "self" {
            insert_reexport_symbol(mod_prefix, leaf, idx);
        }
    }
}

fn build_crate_symbol_index(
    src_dir: &Path,
    workspace_crates: &HashSet<String>,
) -> CrateSymbolIndex {
    let mut idx = CrateSymbolIndex::default();

    for entry in WalkDir::new(src_dir)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        let path = entry.path();
        if !entry.file_type().is_file() || path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let Ok(content) = vox_bounded_fs::read_utf8_path_capped(path) else {
            continue;
        };

        let segs = module_segments_for_rs_path(src_dir, path);
        for k in 1..=segs.len() {
            idx.exact_paths.insert(segs[..k].join("::"));
        }
        let mod_prefix = segs.join("::");

        let graph = vox_graph_reader::ast::extract_ast_in_module(path, &content, &mod_prefix);
        for node in graph.nodes {
            let clean_id = node.id.split('#').next().unwrap_or(&node.id).to_string();
            if !clean_id.is_empty() {
                if matches!(node.kind.as_str(), "struct" | "enum" | "trait") {
                    idx.type_paths.insert(clean_id.clone());
                }
                idx.exact_paths.insert(clean_id);
            }
        }

        let mut collecting_use: Option<String> = None;
        let mut active_inline_mod: Option<(String, i32)> = None;
        let mut pending_cfg_test = false;
        for raw_line in content.lines() {
            let trimmed = raw_line.trim();
            if trimmed.contains("#[cfg(test)]") {
                pending_cfg_test = true;
                continue;
            }
            let effective_prefix = match active_inline_mod {
                Some((ref sub, _)) => qualify_path(&mod_prefix, sub),
                None => mod_prefix.clone(),
            };
            if let Some(mut buf) = collecting_use.take() {
                buf.push(' ');
                buf.push_str(trimmed);
                if trimmed.contains(';') {
                    record_pub_use_tree(&buf, &effective_prefix, workspace_crates, &mut idx);
                } else {
                    collecting_use = Some(buf);
                }
                continue;
            }

            if let Some(after_mod) = trimmed
                .strip_prefix("pub mod ")
                .or_else(|| trimmed.strip_prefix("pub(crate) mod "))
                .or_else(|| trimmed.strip_prefix("mod "))
            {
                let is_test = pending_cfg_test;
                pending_cfg_test = false;
                let ident = after_mod
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .next()
                    .unwrap_or("");
                if !is_test && !ident.is_empty() {
                    idx.exact_paths.insert(qualify_path(&mod_prefix, ident));
                    if active_inline_mod.is_none()
                        && trimmed.ends_with('{')
                        && !trimmed.contains(';')
                    {
                        let open = trimmed.matches('{').count() as i32;
                        let close = trimmed.matches('}').count() as i32;
                        if open > close {
                            active_inline_mod = Some((ident.to_string(), open - close));
                        }
                    }
                }
            } else if let Some(after_use) = trimmed
                .strip_prefix("pub use ")
                .or_else(|| trimmed.strip_prefix("pub(crate) use "))
            {
                pending_cfg_test = false;
                if after_use.contains(';') {
                    record_pub_use_tree(after_use, &effective_prefix, workspace_crates, &mut idx);
                } else {
                    collecting_use = Some(after_use.to_string());
                }
            } else if let Some(after_type) = trimmed
                .strip_prefix("pub type ")
                .or_else(|| trimmed.strip_prefix("pub(crate) type "))
            {
                pending_cfg_test = false;
                let ident = after_type
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .next()
                    .unwrap_or("");
                if !ident.is_empty() {
                    let q = qualify_path(&effective_prefix, ident);
                    idx.type_paths.insert(q.clone());
                    idx.exact_paths.insert(q);
                }
            } else if let Some(after_item) = trimmed
                .strip_prefix("pub const ")
                .or_else(|| trimmed.strip_prefix("pub static "))
                .or_else(|| trimmed.strip_prefix("macro_rules! "))
            {
                pending_cfg_test = false;
                let ident = after_item
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .next()
                    .unwrap_or("");
                if !ident.is_empty() {
                    idx.exact_paths
                        .insert(qualify_path(&effective_prefix, ident));
                }
            } else {
                if !trimmed.is_empty() && !trimmed.starts_with("#[") && !trimmed.starts_with("//") {
                    pending_cfg_test = false;
                }
                if let Some((_, ref mut depth)) = active_inline_mod {
                    let open = trimmed.matches('{').count() as i32;
                    let close = trimmed.matches('}').count() as i32;
                    *depth += open - close;
                    if *depth <= 0 {
                        active_inline_mod = None;
                    }
                }
            }
        }
    }

    idx
}

fn is_upper_container_segment(seg: &str) -> bool {
    seg.starts_with('<') || seg.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

fn extract_const_or_static_ident(trimmed: &str) -> Option<&str> {
    let rest = trimmed
        .strip_prefix("pub(crate) ")
        .or_else(|| trimmed.strip_prefix("pub(super) "))
        .or_else(|| trimmed.strip_prefix("pub "))
        .unwrap_or(trimmed);
    let after_kw = rest
        .strip_prefix("const ")
        .or_else(|| rest.strip_prefix("static "))?;
    if after_kw.starts_with("fn ") || after_kw.starts_with("unsafe ") {
        return None;
    }
    let ident = after_kw
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()
        .unwrap_or("");
    if ident.is_empty() {
        return None;
    }
    let after_ident = after_kw[ident.len()..].trim_start();
    if after_ident.starts_with(':') {
        Some(ident)
    } else {
        None
    }
}

fn build_crate_ast_span_index(repo_root: &Path, src_dir: &Path) -> CrateAstSpanIndex {
    let mut idx = CrateAstSpanIndex::default();
    let mut rs_paths: Vec<PathBuf> = WalkDir::new(src_dir)
        .follow_links(false)
        .into_iter()
        .flatten()
        .filter(|e| {
            e.file_type().is_file()
                && e.path().extension().and_then(|ext| ext.to_str()) == Some("rs")
        })
        .map(|e| e.into_path())
        .collect();
    rs_paths.sort();

    struct FileRecord {
        rel_path: String,
        lines: Vec<String>,
        edges: Vec<vox_graph_reader::ast::ExtractedEdge>,
        node_ids: Vec<String>,
    }

    let mut files: Vec<FileRecord> = Vec::with_capacity(rs_paths.len());

    for path in rs_paths {
        let Ok(content) = vox_bounded_fs::read_utf8_path_capped(&path) else {
            continue;
        };
        let rel_path = path
            .strip_prefix(repo_root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let lines: Vec<String> = content.lines().map(ToString::to_string).collect();
        let graph = vox_graph_reader::ast::extract_ast_in_module(&path, &content, &rel_path);
        let mut node_ids = Vec::new();

        for node in graph.nodes {
            let (Some(start_line), Some(end_line)) = (node.start_line, node.end_line) else {
                continue;
            };
            let span = IndexedAstSpan {
                rel_path: rel_path.clone(),
                start_line,
                end_line: end_line.max(start_line),
                kind: node.kind,
            };
            let base_id = node.id.split('#').next().unwrap_or(&node.id);
            let parts: Vec<&str> = base_id.split("::").collect();
            let leaf = parts.last().copied().unwrap_or(&node.label);

            idx.nodes_by_id.insert(node.id.clone(), span);
            idx.nodes_by_tail
                .entry(leaf.to_string())
                .or_default()
                .push(node.id.clone());
            if parts.len() >= 3 {
                let container = parts[parts.len() - 2];
                idx.nodes_by_container_leaf
                    .entry(format!("{container}::{leaf}"))
                    .or_default()
                    .push(node.id.clone());
                if let Some(after_lt) = container.strip_prefix('<')
                    && let Some((self_ty, _)) = after_lt.split_once(" as ")
                {
                    let self_ty = self_ty.trim();
                    if !self_ty.is_empty() {
                        idx.nodes_by_container_leaf
                            .entry(format!("{self_ty}::{leaf}"))
                            .or_default()
                            .push(node.id.clone());
                    }
                }
            }
            node_ids.push(node.id);
        }

        // Also index `const` and `static` declarations so 1-hop references to constants resolve.
        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if let Some(ident) = extract_const_or_static_ident(trimmed) {
                let node_id = format!("{rel_path}::{ident}");
                if let std::collections::hash_map::Entry::Vacant(entry) =
                    idx.nodes_by_id.entry(node_id.clone())
                {
                    let mut end_idx = i;
                    for (j, l) in lines.iter().enumerate().skip(i).take(20) {
                        end_idx = j;
                        if l.contains(';') {
                            break;
                        }
                    }
                    entry.insert(IndexedAstSpan {
                        rel_path: rel_path.clone(),
                        start_line: i + 1,
                        end_line: end_idx + 1,
                        kind: "const".to_string(),
                    });
                    idx.nodes_by_tail
                        .entry(ident.to_string())
                        .or_default()
                        .push(node_id.clone());
                    node_ids.push(node_id);
                }
            }
        }

        files.push(FileRecord {
            rel_path,
            lines,
            edges: graph.edges,
            node_ids,
        });
    }

    let pick_same_crate = |cands: &[String],
                           source_id: &str,
                           source_rel: &str,
                           nodes_by_id: &HashMap<String, IndexedAstSpan>|
     -> Option<String> {
        let mut fallback: Option<&String> = None;
        for cand in cands {
            if cand == source_id {
                continue;
            }
            if let Some(span) = nodes_by_id.get(cand)
                && span.rel_path == source_rel
            {
                return Some(cand.clone());
            }
            if fallback.is_none() {
                fallback = Some(cand);
            }
        }
        fallback.cloned()
    };

    // Pass 2a: direct call edges from AST extraction (up to 2 targets per node).
    for file in &files {
        for edge in &file.edges {
            if !idx.nodes_by_id.contains_key(&edge.source) {
                continue;
            }
            let targets = idx.outgoing_edges.entry(edge.source.clone()).or_default();
            if targets.len() >= 2 {
                continue;
            }
            let resolved =
                if idx.nodes_by_id.contains_key(&edge.target) && edge.target != edge.source {
                    Some(edge.target.clone())
                } else if edge.target.contains("::") {
                    idx.nodes_by_container_leaf
                        .get(&edge.target)
                        .and_then(|cands| {
                            pick_same_crate(cands, &edge.source, &file.rel_path, &idx.nodes_by_id)
                        })
                } else {
                    idx.nodes_by_tail.get(&edge.target).and_then(|cands| {
                        pick_same_crate(cands, &edge.source, &file.rel_path, &idx.nodes_by_id)
                    })
                };
            if let Some(target_id) = resolved
                && !targets.contains(&target_id)
            {
                targets.push(target_id);
            }
        }
    }

    // Pass 2b: fill remaining 1-hop slots (< 2) with referenced same-crate structs/enums/traits/types/consts.
    for file in &files {
        for node_id in &file.node_ids {
            let existing_len = idx.outgoing_edges.get(node_id).map_or(0, Vec::len);
            if existing_len >= 2 {
                continue;
            }
            let Some(span) = idx.nodes_by_id.get(node_id).cloned() else {
                continue;
            };
            if span.start_line < 1 || span.start_line > file.lines.len() {
                continue;
            }
            let end = span
                .end_line
                .min(span.start_line.saturating_add(MAX_EVIDENCE_SPAN_LINES - 1))
                .min(file.lines.len())
                .max(span.start_line);
            let self_leaf = node_id
                .split('#')
                .next()
                .unwrap_or(node_id)
                .rsplit("::")
                .next()
                .unwrap_or("");
            let targets = idx.outgoing_edges.entry(node_id.clone()).or_default();
            'lines_loop: for line in &file.lines[span.start_line - 1..end] {
                for tok in line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                    if tok.len() < 3 || tok == self_leaf {
                        continue;
                    }
                    let Some(cands) = idx.nodes_by_tail.get(tok) else {
                        continue;
                    };
                    let mut best: Option<&String> = None;
                    for cand in cands {
                        if cand == node_id {
                            continue;
                        }
                        let Some(cspan) = idx.nodes_by_id.get(cand) else {
                            continue;
                        };
                        if !matches!(
                            cspan.kind.as_str(),
                            "struct" | "enum" | "trait" | "type" | "const"
                        ) {
                            continue;
                        }
                        if cspan.rel_path == file.rel_path {
                            best = Some(cand);
                            break;
                        }
                        if best.is_none() {
                            best = Some(cand);
                        }
                    }
                    if let Some(target_id) = best
                        && !targets.contains(target_id)
                    {
                        targets.push(target_id.clone());
                        if targets.len() >= 2 {
                            break 'lines_loop;
                        }
                    }
                }
            }
        }
    }

    idx
}

fn pick_ast_node_in_file(idx: &CrateAstSpanIndex, rel: &str, sym: &str) -> Option<String> {
    let parts: Vec<&str> = sym
        .split("::")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let leaf = parts.last().copied()?;
    let container = (parts.len() >= 2).then(|| parts[parts.len() - 2]);
    let has_upper_container = container.is_some_and(is_upper_container_segment);

    if let Some(c) = container {
        let key = format!("{c}::{leaf}");
        if let Some(cands) = idx.nodes_by_container_leaf.get(&key)
            && let Some(found) = cands
                .iter()
                .find(|id| idx.nodes_by_id.get(*id).is_some_and(|s| s.rel_path == rel))
        {
            return Some(found.clone());
        }
    }

    if has_upper_container {
        return None;
    }

    let cands = idx.nodes_by_tail.get(leaf)?;
    let in_file: Vec<&String> = cands
        .iter()
        .filter(|id| idx.nodes_by_id.get(*id).is_some_and(|s| s.rel_path == rel))
        .collect();
    in_file.first().map(|id| (*id).clone())
}

fn pick_best_candidate_by_module_hint(
    idx: &CrateAstSpanIndex,
    cands: &[String],
    module_hint: &[&str],
) -> Option<String> {
    let hint_path = module_hint.join("/");
    let exact_rs = (!hint_path.is_empty()).then(|| format!("/{hint_path}.rs"));
    let exact_mod = (!hint_path.is_empty()).then(|| format!("/{hint_path}/mod.rs"));

    cands
        .iter()
        .filter_map(|id| {
            let span = idx.nodes_by_id.get(id)?;
            let mut score = 0i32;
            if let (Some(rs), Some(m)) = (&exact_rs, &exact_mod)
                && (span.rel_path.ends_with(rs) || span.rel_path.ends_with(m))
            {
                score += 10;
            } else if !module_hint.is_empty()
                && module_hint.iter().all(|seg| span.rel_path.contains(seg))
            {
                score += 5;
            } else if module_hint.is_empty() && span.rel_path.ends_with("/src/lib.rs") {
                score += 2;
            }
            Some((score, &span.rel_path, span.start_line, id))
        })
        .max_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| b.1.cmp(a.1))
                .then_with(|| b.2.cmp(&a.2))
        })
        .map(|(_, _, _, id)| id.clone())
}

fn pick_ast_node_in_crate(idx: &CrateAstSpanIndex, parts: &[&str]) -> Option<String> {
    if parts.len() < 2 {
        return None;
    }
    let leaf = parts[parts.len() - 1];
    let container = (parts.len() >= 3).then(|| parts[parts.len() - 2]);
    let has_upper_container = container.is_some_and(is_upper_container_segment);

    if let Some(c) = container {
        let key = format!("{c}::{leaf}");
        let mod_hint = if parts.len() >= 3 {
            &parts[1..parts.len() - 2]
        } else {
            &[]
        };
        if let Some(cands) = idx.nodes_by_container_leaf.get(&key)
            && let Some(best) = pick_best_candidate_by_module_hint(idx, cands, mod_hint)
        {
            return Some(best);
        }
    }

    if has_upper_container {
        return None;
    }

    let cands = idx.nodes_by_tail.get(leaf)?;
    let mod_hint = if parts.len() >= 3 {
        &parts[1..parts.len() - 1]
    } else {
        &[]
    };
    pick_best_candidate_by_module_hint(idx, cands, mod_hint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claims::types::{MentionKind, MentionRole};

    #[test]
    fn test_resolves_known_and_missing_targets() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();

        let registry = GroundTruthRegistry::load(repo_root).expect("load ground truth");

        // 1. Known file path
        let file_mention = ExtractedMention {
            kind: MentionKind::FilePath,
            role: MentionRole::Prescribes,
            raw_text: "Cargo.toml".to_string(),
            normalized_target: "Cargo.toml".to_string(),
            source_file: "docs/src/test.md".to_string(),
            line_number: 1,
            byte_offset: 0,
            fence_info: None,
        };
        let res = registry.resolve_mention(&file_mention);
        assert_eq!(res.status, ResolutionStatus::Resolved);

        // 2. Missing file path
        let dead_file_mention = ExtractedMention {
            kind: MentionKind::FilePath,
            role: MentionRole::Prescribes,
            raw_text: "crates/vox-nonexistent-path-12345/foo.rs".to_string(),
            normalized_target: "crates/vox-nonexistent-path-12345/foo.rs".to_string(),
            source_file: "docs/src/test.md".to_string(),
            line_number: 2,
            byte_offset: 10,
            fence_info: None,
        };
        let res_dead = registry.resolve_mention(&dead_file_mention);
        assert_eq!(res_dead.status, ResolutionStatus::Missing);

        // 3. Retired symbol
        let retired_mention = ExtractedMention {
            kind: MentionKind::EnvVar,
            role: MentionRole::Mentions,
            raw_text: "TURSO_URL".to_string(),
            normalized_target: "TURSO_URL".to_string(),
            source_file: "docs/src/test.md".to_string(),
            line_number: 3,
            byte_offset: 20,
            fence_info: None,
        };
        let res_ret = registry.resolve_mention(&retired_mention);
        assert_eq!(res_ret.status, ResolutionStatus::Retired);
        assert_eq!(res_ret.replacement.as_deref(), Some("VOX_DB_URL"));
    }

    fn mk_prescribes_mention(kind: MentionKind, target: &str) -> ExtractedMention {
        ExtractedMention {
            kind,
            role: MentionRole::Prescribes,
            raw_text: target.to_string(),
            normalized_target: target.to_string(),
            source_file: "docs/src/test.md".to_string(),
            line_number: 1,
            byte_offset: 0,
            fence_info: None,
        }
    }

    #[test]
    fn honest_crate_bundle_and_retired_resolution() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let registry = GroundTruthRegistry::load(repo_root).expect("load ground truth");

        for retired_crate in [
            "vox-arca",
            "vox-codex",
            "vox-schola",
            "vox-oratio",
            "vox-ludus",
            "vox-codegen-rust",
            "vox-pm",
        ] {
            let res = registry.resolve_mention(&mk_prescribes_mention(
                MentionKind::CrateName,
                retired_crate,
            ));
            assert_eq!(
                res.status,
                ResolutionStatus::Retired,
                "expected {retired_crate} to be Retired"
            );
            assert!(
                res.replacement.is_some(),
                "expected canonical replacement for {retired_crate}"
            );
        }

        for real_or_bundle in [
            "vox-db",
            "vox-codegen",
            "vox-package",
            "vox-speech",
            "vox-gamify",
            "vox-ml",
            "vox-dev",
            "vox-fullstack",
        ] {
            let res = registry.resolve_mention(&mk_prescribes_mention(
                MentionKind::CrateName,
                real_or_bundle,
            ));
            assert_eq!(
                res.status,
                ResolutionStatus::Resolved,
                "expected {real_or_bundle} to be Resolved"
            );
        }

        let unknown = registry.resolve_mention(&mk_prescribes_mention(
            MentionKind::CrateName,
            "vox-totally-unknown-crate",
        ));
        assert_eq!(unknown.status, ResolutionStatus::Missing);
    }

    /// A registry-derived retired command has no known replacement: it must not borrow the
    /// `mens train-uv` one. (The 3 retired ops today are all training commands, so the
    /// hardcoded text happened to fit; the next retired non-training command would not.)
    #[test]
    fn registry_retired_cli_command_has_no_invented_replacement() {
        let root = std::env::temp_dir().join(format!(
            "vox-resolver-retired-cli-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(root.join("contracts/cli")).unwrap();
        fs::write(
            root.join("contracts/cli/command-registry.yaml"),
            "operations:\n- surface: vox-cli\n  path: [oldthing, run]\n  status: deprecated\n- surface: vox-cli\n  path: [newthing]\n  status: active\n",
        )
        .unwrap();
        let registry = GroundTruthRegistry::load(&root).expect("load");
        let res = registry.resolve_mention(&mk_prescribes_mention(
            MentionKind::CliCommand,
            "vox oldthing run",
        ));
        fs::remove_dir_all(&root).ok();
        assert_eq!(res.status, ResolutionStatus::Retired);
        assert_eq!(
            res.replacement, None,
            "no replacement is known for oldthing"
        );
    }

    #[test]
    fn retired_crate_symbol_replacement_keeps_the_symbol_path() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let registry = GroundTruthRegistry::load(repo_root).expect("load ground truth");
        let res = registry.resolve_mention(&mk_prescribes_mention(
            MentionKind::RustSymbol,
            "vox_arca::store::Foo",
        ));
        assert_eq!(res.status, ResolutionStatus::Retired);
        assert_eq!(res.replacement.as_deref(), Some("vox_db::store::Foo"));
    }

    #[test]
    fn honest_filepath_cli_and_rust_symbol_resolution() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let registry = GroundTruthRegistry::load(repo_root).expect("load ground truth");

        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::FilePath,
                    "crates/vox-cli/src/missing_module_xyz.rs",
                ))
                .status,
            ResolutionStatus::Missing
        );
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::FilePath,
                    "docs/src/missing_page_xyz.md",
                ))
                .status,
            ResolutionStatus::Missing
        );
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::FilePath,
                    "crates/vox-cli/src/main.rs",
                ))
                .status,
            ResolutionStatus::Resolved
        );

        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::CliCommand,
                    "vox audit docs-reality",
                ))
                .status,
            ResolutionStatus::Missing
        );
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::CliCommand,
                    "vox mens imaginary-subcmd",
                ))
                .status,
            ResolutionStatus::Missing
        );
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::CrateName,
                    "vox-compilerd",
                ))
                .status,
            ResolutionStatus::Resolved
        );
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(MentionKind::CrateName, "vox-mcp",))
                .status,
            ResolutionStatus::Retired
        );
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::CliCommand,
                    "vox mens watch",
                ))
                .status,
            ResolutionStatus::Missing
        );
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::CliCommand,
                    "vox mens train-uv",
                ))
                .status,
            ResolutionStatus::Retired
        );
        for valid_cmd in [
            "vox audit docs",
            "vox ci ssot-drift",
            "vox check examples/hello.vox",
            "vox run scripts/setup.vox",
            "vox fab bundle",
            "vox orchestrator",
        ] {
            assert_eq!(
                registry
                    .resolve_mention(&mk_prescribes_mention(MentionKind::CliCommand, valid_cmd))
                    .status,
                ResolutionStatus::Resolved,
                "expected CLI command `{valid_cmd}` to resolve"
            );
        }

        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::RustSymbol,
                    "vox_compiler::codegen_rust",
                ))
                .status,
            ResolutionStatus::Missing
        );
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::RustSymbol,
                    "vox_actor_runtime::missing_mod_xyz",
                ))
                .status,
            ResolutionStatus::Missing
        );
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::RustSymbol,
                    "vox_codex::Store",
                ))
                .status,
            ResolutionStatus::Retired
        );
        for valid_sym in [
            "vox_actor_runtime::llm",
            "vox_compiler::ast",
            "vox_compiler::ast_inspect",
        ] {
            assert_eq!(
                registry
                    .resolve_mention(&mk_prescribes_mention(MentionKind::RustSymbol, valid_sym))
                    .status,
                ResolutionStatus::Resolved,
                "expected Rust symbol `{valid_sym}` to resolve"
            );
        }
    }

    /// Scratch repo with a `.gitignore` of `dist/`; `with_dist` also creates the dir.
    fn ignore_repo(tag: &str, with_dist: bool) -> (PathBuf, GroundTruthRegistry) {
        let root = std::env::temp_dir().join(format!(
            "vox-doc-pipeline-ignore-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("crates/x/ui")).unwrap();
        fs::write(root.join(".gitignore"), "dist/\n").unwrap();
        if with_dist {
            fs::create_dir_all(root.join("crates/x/ui/dist")).unwrap();
        }
        let reg = GroundTruthRegistry::load(&root).expect("load ground truth");
        (root, reg)
    }

    #[test]
    fn gitignored_missing_path_is_not_a_missing_deficit() {
        let (root, reg) = ignore_repo("missing", false);
        let r = reg.resolve_mention(&mk_prescribes_mention(
            MentionKind::FilePath,
            "crates/x/ui/dist",
        ));
        assert_ne!(
            r.status,
            ResolutionStatus::Missing,
            "build output is environment-dependent"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn edited_gitignore_takes_effect_at_once() {
        let root = std::env::temp_dir().join(format!("vox-gi-edit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(".gitignore"), "aaa\n").unwrap();
        assert!(is_gitignored(&root, "aaa") && !is_gitignored(&root, "bbb"));
        fs::write(root.join(".gitignore"), "bbb\n").unwrap();
        assert!(!is_gitignored(&root, "aaa") && is_gitignored(&root, "bbb"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn gitignored_existing_path_is_not_missing() {
        let (root, reg) = ignore_repo("existing", true);
        let r = reg.resolve_mention(&mk_prescribes_mention(
            MentionKind::FilePath,
            "crates/x/ui/dist",
        ));
        assert_eq!(r.status, ResolutionStatus::Resolved);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn non_ignored_missing_path_is_still_missing() {
        let (root, reg) = ignore_repo("control", false);
        let r = reg.resolve_mention(&mk_prescribes_mention(
            MentionKind::FilePath,
            "crates/x/ui/src/gone.rs",
        ));
        assert_eq!(r.status, ResolutionStatus::Missing);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn env_vars_given_to_a_compose_service_resolve() {
        let (root, _) = ignore_repo("compose-env", false);
        fs::create_dir_all(root.join("docker")).unwrap();
        fs::write(
            root.join("docker/app.compose.yml"),
            "services:\n  app:\n    environment:\n      VOX_COMPOSE_ONLY_TOKEN: ${VOX_COMPOSE_ONLY_TOKEN}\n",
        )
        .unwrap();
        let reg = GroundTruthRegistry::load(&root).expect("load ground truth");
        let status = |ev: &str| {
            reg.resolve_mention(&mk_prescribes_mention(MentionKind::EnvVar, ev))
                .status
        };
        assert_eq!(status("VOX_COMPOSE_ONLY_TOKEN"), ResolutionStatus::Resolved);
        assert_eq!(status("VOX_NOT_IN_COMPOSE"), ResolutionStatus::Missing);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn external_deps_prelude_reexports_and_live_env_vars_resolve() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let registry = GroundTruthRegistry::load(repo_root).expect("load ground truth");

        for sym in [
            "tokio::sync::broadcast",
            "serde::Serialize",
            "Option::Some",
            "Arc::new",
            "clippy::collapsible_if",
            "vox_secrets::SecretId::OpenRouterApiKey",
            "vox_db::DbConfig::resolve_standalone",
            // Two nested `pub use x::*` hops.
            "vox_compiler::hir::HirModule",
            "vox_db_types::SaveSnippetParams",
        ] {
            let r = registry.resolve_mention(&mk_prescribes_mention(MentionKind::RustSymbol, sym));
            assert_eq!(
                r.status,
                ResolutionStatus::Resolved,
                "expected `{sym}` to resolve cleanly"
            );
        }

        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::RustSymbol,
                    "vox_compiler::hir::HirNoSuchThing"
                ))
                .status,
            ResolutionStatus::Missing
        );

        for ev in ["VOX_INFERENCE_PRIVACY", "VOX_BROKER_RESERVED_SLOTS"] {
            let r = registry.resolve_mention(&mk_prescribes_mention(MentionKind::EnvVar, ev));
            assert_eq!(
                r.status,
                ResolutionStatus::Resolved,
                "expected env var `{ev}` to resolve"
            );
        }
        assert_eq!(
            registry
                .resolve_mention(&mk_prescribes_mention(
                    MentionKind::EnvVar,
                    "VOX_NONEXISTENT_FAKE_ENV_VAR"
                ))
                .status,
            ResolutionStatus::Missing
        );

        let clavis =
            registry.resolve_mention(&mk_prescribes_mention(MentionKind::CrateName, "vox-clavis"));
        assert_eq!(clavis.status, ResolutionStatus::Retired);
        assert_eq!(clavis.replacement.as_deref(), Some("vox-secrets"));

        let dash = registry.resolve_mention(&mk_prescribes_mention(
            MentionKind::CrateName,
            "vox-dashboard",
        ));
        assert_eq!(dash.status, ResolutionStatus::Retired);
        assert_eq!(dash.replacement.as_deref(), Some("vox-gui"));
    }

    #[test]
    fn resolve_symbol_evidence_spans_returns_primary_and_one_hop_callee_span() {
        let root =
            std::env::temp_dir().join(format!("vox-resolver-ast-one-hop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("crates/vox-sample/src")).unwrap();
        fs::write(
            root.join("crates/vox-sample/Cargo.toml"),
            "[package]\nname = \"vox-sample\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(
            root.join("crates/vox-sample/src/lib.rs"),
            r#"//! Sample crate overview docs.
//! Second line of module documentation.

pub struct SampleConfig {
    pub retries: u32,
}

pub fn compute_backoff(retries: u32) -> u32 {
    retries * 10
}

pub fn execute_job(cfg: &SampleConfig) -> u32 {
    compute_backoff(cfg.retries)
}
"#,
        )
        .unwrap();

        let registry = GroundTruthRegistry::load(&root).expect("load temp registry");
        let spans = registry.resolve_symbol_evidence_spans("vox_sample::execute_job");
        assert!(
            spans.len() >= 2,
            "expected primary span plus at least one 1-hop callee/type span, got {spans:?}"
        );
        assert!(
            spans[0].text.contains("pub fn execute_job"),
            "first span must be primary definition, got {:?}",
            spans[0]
        );
        assert!(
            spans
                .iter()
                .skip(1)
                .any(|s| s.text.contains("pub fn compute_backoff")),
            "expected 1-hop callee compute_backoff span, got {spans:?}"
        );

        let overview = registry.resolve_crate_overview_spans("vox-sample");
        assert_eq!(
            overview.len(),
            2,
            "expected Cargo.toml [package] + src/lib.rs //! header spans, got {overview:?}"
        );
        assert!(
            overview[0]
                .citation
                .starts_with("[crates/vox-sample/Cargo.toml:L")
        );
        assert!(
            overview[1]
                .citation
                .starts_with("[crates/vox-sample/src/lib.rs:L1-L2]")
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolve_cli_mcp_and_env_var_spans_return_multiline_yaml_blocks() {
        let root = std::env::temp_dir().join(format!(
            "vox-resolver-contract-spans-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("contracts/cli")).unwrap();
        fs::create_dir_all(root.join("contracts/mcp")).unwrap();
        fs::create_dir_all(root.join("contracts/config")).unwrap();

        fs::write(
            root.join("contracts/cli/command-registry.yaml"),
            concat!(
                "schema_version: 1\n",
                "operations:\n",
                "- surface: vox-cli\n",
                "  path:\n",
                "  - ci\n",
                "  - wiki-sync\n",
                "  status: active\n",
                "  handler_rust: commands::ci::wiki_sync\n",
                "- surface: vox-cli\n",
                "  path:\n",
                "  - audit\n",
                "  status: active\n",
            ),
        )
        .unwrap();
        fs::write(
            root.join("contracts/mcp/tool-registry.canonical.yaml"),
            concat!(
                "version: 1\n",
                "tools:\n",
                "- name: vox_repo_status\n",
                "  description: Inspect current workspace repository state.\n",
                "  product_lane: platform\n",
                "  exposure: public\n",
            ),
        )
        .unwrap();
        fs::write(
            root.join("contracts/config/env-vars.v1.yaml"),
            concat!(
                "version: 1\n",
                "variables:\n",
                "  - name: \"VOX_DB_URL\"\n",
                "    owner_crate: \"vox-db\"\n",
                "    kind: \"string\"\n",
                "    description: \"Primary database connection URL.\"\n",
            ),
        )
        .unwrap();

        let registry = GroundTruthRegistry::load(&root).expect("load contract spans");

        let cli_span = registry
            .resolve_cli_command_span("vox --json ci wiki-sync --dry-run")
            .expect("cli span");
        assert!(
            cli_span
                .citation
                .contains("contracts/cli/command-registry.yaml:L")
        );
        assert!(
            cli_span.text.lines().count() > 1,
            "expected multi-line CLI block"
        );
        assert!(cli_span.text.contains("wiki-sync"));

        let mcp_span = registry
            .resolve_mcp_tool_span("vox_repo_status")
            .expect("mcp span");
        assert!(
            mcp_span
                .citation
                .contains("contracts/mcp/tool-registry.canonical.yaml:L")
        );
        assert!(
            mcp_span.text.lines().count() > 1,
            "expected multi-line MCP block"
        );
        assert!(
            mcp_span
                .text
                .contains("Inspect current workspace repository state.")
        );

        let env_span = registry
            .resolve_env_var_span("VOX_DB_URL")
            .expect("env var span");
        assert!(
            env_span
                .citation
                .contains("contracts/config/env-vars.v1.yaml:L")
        );
        assert!(
            env_span.text.lines().count() > 1,
            "expected multi-line env var block"
        );
        assert!(env_span.text.contains("Primary database connection URL."));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolve_symbol_evidence_spans_does_not_fall_back_for_missing_uppercase_container() {
        let root = std::env::temp_dir().join(format!(
            "vox-resolver-upper-container-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("crates/vox-container/src")).unwrap();
        fs::write(
            root.join("crates/vox-container/Cargo.toml"),
            "[package]\nname = \"vox-container\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(
            root.join("crates/vox-container/src/lib.rs"),
            "pub fn validate() -> u32 {\n    42\n}\n",
        )
        .unwrap();

        let registry = GroundTruthRegistry::load(&root).expect("load temp registry");
        assert!(
            registry
                .resolve_symbol_evidence_spans("vox_container::Missing::validate")
                .is_empty(),
            "crate-level lookup for Missing::validate must not fall back to free pub fn validate()"
        );
        assert!(
            registry
                .resolve_symbol_evidence_spans("crates/vox-container/src/lib.rs#Missing::validate")
                .is_empty(),
            "file-level lookup for Missing::validate must not fall back to free pub fn validate()"
        );
        assert!(
            !registry
                .resolve_symbol_evidence_spans("vox_container::validate")
                .is_empty(),
            "free pub fn validate() must still resolve when queried directly"
        );

        let _ = fs::remove_dir_all(&root);
    }
}
