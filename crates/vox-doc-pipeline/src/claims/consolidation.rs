//! Phase 34 (`DEBT-01..03`) & Phase 720 (`ORG-01`): Docs Corpus Duplicate Cluster Consolidation,
//! High-Precision Duplicate Discovery, Starlight 301 Redirect Synthesis with Loop Guards,
//! Idempotent `_redirects` Management, and Shrink-Only KB Facet Backlog Ratchet.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use walkdir::WalkDir;

pub const MANAGED_REDIRECTS_START: &str = "# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS";
pub const MANAGED_REDIRECTS_END: &str = "# END OPENWIKI-CONSOLIDATED-REDIRECTS";
/// Maximum total redirect rules permitted in Cloudflare Pages `_redirects`
/// (leaves 500-rule safety headroom below Cloudflare Pages' 2,000 static redirect cap).
pub const MAX_CLOUDFLARE_REDIRECT_RULES: usize = 1_500;

static RE_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-z0-9]+").unwrap());
static RE_ISO_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b20\d{2}-\d{2}-\d{2}\b").unwrap());
static RE_SEQ_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(phase|sp|lesson|part|step|wave|tier|sprint|adr|rfc|chapter|week|stage|milestone)[-_\s]?(\d+)\b")
        .unwrap()
});
static RE_LEADING_NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)[-_]").unwrap());
static RE_MD_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[[^\]]*\]\(([^)]+)\)").unwrap());
static RE_DOCS_SRC_PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"docs/src/[A-Za-z0-9_./-]+\.mdx?").unwrap());

const BOILERPLATE_TOKENS: &[&str] = &[
    "a",
    "an",
    "the",
    "in",
    "on",
    "and",
    "or",
    "for",
    "with",
    "to",
    "of",
    "by",
    "from",
    "at",
    "as",
    "is",
    "are",
    "be",
    "do",
    "go",
    "if",
    "it",
    "no",
    "so",
    "up",
    "us",
    "we",
    "md",
    "mdx",
    "src",
    "docs",
    "vox",
    "expl",
    "explanation",
    "tut",
    "tutorial",
    "how",
    "ref",
    "reference",
    "architecture",
    "research",
    "2024",
    "2025",
    "2026",
    "2027",
    "plan",
    "audit",
    "findings",
    "implementation",
    "design",
    "spec",
    "ssot",
    "guide",
    "overview",
];

const ARTIFACT_ROLES: &[&str] = &[
    "plan",
    "design",
    "spec",
    "audit",
    "outcome",
    "findings",
    "spike",
    "handoff",
    "backlog",
    "research",
    "roadmap",
    "report",
    "checklist",
    "matrix",
    "summary",
    "index",
];

/// A duplicate documentation cluster from `prune-report.v1.json` or live discovery (`DEBT-01`, `ORG-01`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DuplicateCluster {
    pub cluster_id: String,
    pub paths: Vec<String>,
}

/// Consolidation action for a duplicate cluster (`DEBT-01`, `ORG-01`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClusterConsolidationPlan {
    pub cluster_id: String,
    pub canonical_path: String,
    pub retired_paths: Vec<String>,
    pub redirects: Vec<(String, String, u16)>,
}

#[derive(Debug, Deserialize)]
struct CanonicalMapFile {
    #[serde(default)]
    domains: Vec<CanonicalMapDomain>,
}

#[derive(Debug, Deserialize)]
struct CanonicalMapDomain {
    id: String,
    #[serde(default)]
    canon_doc: Option<String>,
    #[serde(default)]
    aliases: Vec<String>,
}

struct CanonicalMapIndex {
    domains: Vec<CanonicalMapDomain>,
    multi_domain_hubs: HashSet<String>,
    canon_docs: HashSet<String>,
}

struct DocMeta<'a> {
    title: String,
    description: String,
    line_count: usize,
    is_redirect_stub: bool,
    is_current_non_redirect: bool,
    body: &'a str,
}

fn norm_rel_path(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_string()
}

fn is_archive_path(rel_path: &str) -> bool {
    let norm = norm_rel_path(rel_path);
    norm.contains("/archive/") || norm.starts_with("archive/")
}

fn is_excluded_doc_path(rel_path: &str) -> bool {
    let norm = norm_rel_path(rel_path);
    is_archive_path(&norm)
        || norm.contains("/.well-known/")
        || norm.starts_with(".well-known/")
        || norm.ends_with("/SUMMARY.md")
        || norm == "SUMMARY.md"
}

fn touches_archive_or_retired(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower == "/archive"
        || lower.starts_with("/archive/")
        || lower == "/retired"
        || lower.starts_with("/retired/")
}

fn normalize_path_components(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            _ => out.push(comp),
        }
    }
    out
}

/// Starlight / `github-slugger`-compatible document slug shared between consolidation and lifecycle.
pub(crate) fn starlight_doc_slug(rel_from_docs_src: &str) -> String {
    let rel = rel_from_docs_src.replace('\\', "/");
    let lower = rel.to_lowercase();
    let no_ext = ["mdx", "md"]
        .iter()
        .find_map(|e| lower.strip_suffix(&format!(".{e}")))
        .unwrap_or(&lower);
    let mut seen: HashMap<String, u32> = HashMap::new();
    let segs: Vec<String> = no_ext
        .split('/')
        .filter(|seg| !seg.is_empty())
        .map(|seg| {
            let base: String = seg
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
                .collect::<String>()
                .replace(' ', "-");
            let mut slug = base.clone();
            while seen.contains_key(&slug) {
                let n = seen.get_mut(&base).map(|n| {
                    *n += 1;
                    *n
                });
                slug = format!("{base}-{}", n.unwrap_or(1));
            }
            seen.insert(slug.clone(), 0);
            slug
        })
        .collect();
    let slug = segs.join("/");
    if slug == "index" {
        String::new()
    } else {
        slug.strip_suffix("/index")
            .map(str::to_string)
            .unwrap_or(slug)
    }
}

/// Map a `docs/src/...` document path to its lowercased Starlight public URL path.
pub fn doc_path_to_public_url(doc_path: &str) -> String {
    let norm = norm_rel_path(doc_path);
    let rel = norm.strip_prefix("docs/src/").unwrap_or(&norm);
    let slug = starlight_doc_slug(rel);
    if slug.is_empty() {
        "/".to_string()
    } else {
        format!("/{slug}/")
    }
}

fn canonical_rank(path: &str) -> (u8, usize) {
    // Lower tuple wins: prefer `.generated.md`, then `*-ssot*.md`, then shorter path.
    let tier = if path.ends_with(".generated.md") {
        0
    } else if path.contains("-ssot") || path.contains("_ssot") {
        1
    } else if path.starts_with("docs/src/reference/") || path.starts_with("docs/src/architecture/")
    {
        2
    } else {
        3
    };
    (tier, path.len())
}

/// Status-aware canonical ranking: lower tuple wins.
/// Tier 0: `.generated.md`
/// Tier 1: active `*-ssot*.md` / `*_ssot*.md` or directory `index.md`/`index.mdx`
/// Tier 2: active `status: current`/`approved` non-redirect pages
/// Tier 3: non-current pages or `(redirect)` stubs
/// Tie-breaker: shorter path length (caller breaks remaining ties lexicographically).
pub fn canonical_rank_with_meta(path: &str, is_current_non_redirect: bool) -> (u8, usize) {
    let (tier, _, len) = canonical_rank_detailed(path, false, is_current_non_redirect, false);
    (tier, len)
}

/// Full canonical ranking separating explicit `canon_doc`, `.generated.md`, SSOT/index,
/// active current docs, non-current real docs, and redirect stubs:
/// - Tier 0 (sub 0): explicit `canon_doc` from `canonical-map.v1.yaml`
/// - Tier 0 (sub 1): `.generated.md`
/// - Tier 1: active `*-ssot*` / `*_ssot*` / `index.md` / `index.mdx`
/// - Tier 2: active `status: current`/`approved` non-redirect docs
/// - Tier 3: non-current real docs (`research`/`legacy`/`deprecated`/`roadmap`)
/// - Tier 4: redirect stubs (never tying with real docs on `path.len()`)
#[must_use]
pub fn canonical_rank_detailed(
    path: &str,
    is_canon_doc: bool,
    is_current_non_redirect: bool,
    is_redirect_stub: bool,
) -> (u8, u8, usize) {
    let lower = path.to_ascii_lowercase();
    if is_redirect_stub {
        return (4, 0, path.len());
    }
    if is_canon_doc {
        return (0, 0, path.len());
    }
    if lower.ends_with(".generated.md") {
        return (0, 1, path.len());
    }
    if !is_current_non_redirect {
        return (3, 0, path.len());
    }
    if lower.contains("-ssot")
        || lower.contains("_ssot")
        || lower.ends_with("/index.md")
        || lower.ends_with("/index.mdx")
        || lower == "index.md"
        || lower == "index.mdx"
    {
        return (1, 0, path.len());
    }
    (2, 0, path.len())
}

fn parse_doc_meta(content: &str) -> DocMeta<'_> {
    let trimmed = content.trim_start_matches('\u{feff}');
    let line_count = trimmed.lines().count();
    let mut title = String::new();
    let mut description = String::new();
    let mut status = "current".to_string();
    let mut body = trimmed;

    let open_len = if trimmed.starts_with("---\r\n") {
        5
    } else if trimmed.starts_with("---\n") {
        4
    } else {
        0
    };

    if open_len > 0 {
        let after_open = &trimmed[open_len..];
        let mut offset = 0usize;
        let mut fm_end = None;
        let mut body_start = None;
        for line in after_open.split_inclusive('\n') {
            let clean = line.trim_end_matches(&['\r', '\n'][..]).trim();
            if clean == "---" || clean == "..." {
                fm_end = Some(offset);
                body_start = Some(offset + line.len());
                break;
            }
            offset += line.len();
        }
        if let (Some(end), Some(b_start)) = (fm_end, body_start) {
            let fm_slice = &after_open[..end];
            body = &after_open[b_start..];
            if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(fm_slice)
                && let Some(map) = yaml.as_mapping()
            {
                if let Some(t) = map
                    .get(serde_yaml::Value::String("title".to_string()))
                    .and_then(|v| v.as_str())
                {
                    title = t.trim().to_string();
                }
                if let Some(d) = map
                    .get(serde_yaml::Value::String("description".to_string()))
                    .and_then(|v| v.as_str())
                {
                    description = d.trim().to_string();
                }
                if let Some(s) = map
                    .get(serde_yaml::Value::String("status".to_string()))
                    .and_then(|v| v.as_str())
                    && !s.trim().is_empty()
                {
                    status = s.trim().to_ascii_lowercase();
                }
            } else {
                for line in fm_slice.lines() {
                    let t = line.trim();
                    if let Some(v) = t.strip_prefix("title:") {
                        title = v.trim().trim_matches('"').trim_matches('\'').to_string();
                    } else if let Some(v) = t.strip_prefix("description:") {
                        description = v.trim().trim_matches('"').trim_matches('\'').to_string();
                    } else if let Some(v) = t.strip_prefix("status:") {
                        let s = v
                            .trim()
                            .trim_matches('"')
                            .trim_matches('\'')
                            .to_ascii_lowercase();
                        if !s.is_empty() {
                            status = s;
                        }
                    }
                }
            }
        }
    }

    let title_lower = title.to_ascii_lowercase();
    let desc_lower = description.to_ascii_lowercase();
    let is_redirect_stub = title_lower.contains("(redirect)")
        || (line_count <= 30
            && (desc_lower.contains("legacy filename")
                || desc_lower.contains("entrypoint mirror")
                || desc_lower.contains("(redirect)")
                || title_lower.contains("redirect")));
    let is_current_status = status.is_empty() || status == "current" || status == "approved";
    let is_current_non_redirect = is_current_status && !is_redirect_stub;

    DocMeta {
        title,
        description,
        line_count,
        is_redirect_stub,
        is_current_non_redirect,
        body,
    }
}

fn load_canonical_map(repo_root: &Path) -> CanonicalMapIndex {
    let map_path = repo_root.join("contracts/documentation/canonical-map.v1.yaml");
    let Ok(text) = fs::read_to_string(&map_path) else {
        return CanonicalMapIndex {
            domains: Vec::new(),
            multi_domain_hubs: HashSet::new(),
            canon_docs: HashSet::new(),
        };
    };
    let Ok(parsed) = serde_yaml::from_str::<CanonicalMapFile>(&text) else {
        return CanonicalMapIndex {
            domains: Vec::new(),
            multi_domain_hubs: HashSet::new(),
            canon_docs: HashSet::new(),
        };
    };

    let mut alias_domains: HashMap<String, HashSet<String>> = HashMap::new();
    let mut canon_docs = HashSet::new();
    for d in &parsed.domains {
        if let Some(ref c) = d.canon_doc {
            canon_docs.insert(norm_rel_path(c));
        }
        for a in &d.aliases {
            alias_domains
                .entry(norm_rel_path(a))
                .or_default()
                .insert(d.id.clone());
        }
    }
    let multi_domain_hubs = alias_domains
        .into_iter()
        .filter_map(|(alias, doms)| if doms.len() > 1 { Some(alias) } else { None })
        .collect();

    CanonicalMapIndex {
        domains: parsed.domains,
        multi_domain_hubs,
        canon_docs,
    }
}

fn resolve_markdown_link_target(
    repo_root: &Path,
    docs_dir: &Path,
    source_path: &Path,
    raw_target: &str,
) -> Option<String> {
    let trimmed = raw_target.trim();
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with('#')
        || trimmed.starts_with("mailto:")
        || trimmed.starts_with("file:")
        || trimmed.starts_with("javascript:")
    {
        return None;
    }
    let clean = trimmed
        .split('#')
        .next()
        .unwrap_or(trimmed)
        .split('?')
        .next()
        .unwrap_or(trimmed)
        .trim();
    if clean.is_empty() {
        return None;
    }

    let parent_dir = source_path.parent().unwrap_or(docs_dir);
    let candidate = if clean.starts_with('/') {
        docs_dir.join(clean.trim_start_matches('/').trim_end_matches('/'))
    } else if clean.starts_with("docs/src/") {
        repo_root.join(clean)
    } else {
        parent_dir.join(clean.trim_end_matches('/'))
    };

    let resolved = if candidate.is_file() {
        Some(candidate)
    } else if candidate.with_extension("md").is_file() {
        Some(candidate.with_extension("md"))
    } else if candidate.with_extension("mdx").is_file() {
        Some(candidate.with_extension("mdx"))
    } else if candidate.join("index.md").is_file() {
        Some(candidate.join("index.md"))
    } else if candidate.join("index.mdx").is_file() {
        Some(candidate.join("index.mdx"))
    } else {
        None
    }?;

    let repo_norm = normalize_path_components(repo_root);
    let res_norm = normalize_path_components(&resolved);
    let rel = res_norm
        .strip_prefix(&repo_norm)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    if rel.starts_with("docs/src/") && (rel.ends_with(".md") || rel.ends_with(".mdx")) {
        Some(rel)
    } else {
        None
    }
}

fn resolve_stub_primary_target(
    repo_root: &Path,
    docs_dir: &Path,
    source_rel: &str,
    meta: &DocMeta<'_>,
    multi_domain_hubs: &HashSet<String>,
) -> Option<String> {
    let source_url = doc_path_to_public_url(source_rel);

    // 1. Explicit `docs/src/...md(x)` target mentioned in description
    for mat in RE_DOCS_SRC_PATH.find_iter(&meta.description) {
        let cand = norm_rel_path(mat.as_str());
        if cand != source_rel
            && !is_excluded_doc_path(&cand)
            && !multi_domain_hubs.contains(&cand)
            && repo_root.join(&cand).is_file()
            && doc_path_to_public_url(&cand) != source_url
        {
            return Some(cand);
        }
    }

    // 2. First valid markdown link in body outside code fences
    let source_full = repo_root.join(source_rel);
    let mut in_fence = false;
    for line in meta.body.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        for cap in RE_MD_LINK.captures_iter(line) {
            if let Some(target_rel) =
                resolve_markdown_link_target(repo_root, docs_dir, &source_full, &cap[1])
                && target_rel != source_rel
                && !is_excluded_doc_path(&target_rel)
                && !multi_domain_hubs.contains(&target_rel)
                && doc_path_to_public_url(&target_rel) != source_url
            {
                return Some(target_rel);
            }
        }
    }
    None
}

fn informative_tokens(title: &str, stem: &str) -> HashSet<String> {
    let stop: HashSet<&str> = BOILERPLATE_TOKENS.iter().copied().collect();
    let mut out = HashSet::new();
    for text in [title, stem] {
        for mat in RE_WORD.find_iter(&text.to_ascii_lowercase()) {
            let w = mat.as_str();
            if w.len() >= 2 && !stop.contains(w) && !w.chars().all(|c| c.is_ascii_digit()) {
                out.insert(w.to_string());
            }
        }
    }
    out
}

fn extract_sequence_tags(title: &str, stem: &str) -> BTreeSet<String> {
    let mut tags = BTreeSet::new();
    for text in [title, stem] {
        for cap in RE_SEQ_TAG.captures_iter(text) {
            let kind = cap[1].to_ascii_lowercase();
            let num: u64 = cap[2].parse().unwrap_or(0);
            tags.insert(format!("{kind}:{num}"));
        }
    }
    if let Some(cap) = RE_LEADING_NUM.captures(stem) {
        let num_str = &cap[1];
        // Ignore 4-digit years like `2026-...`; keep numbered sequences like `001-`, `014-`
        if num_str.len() <= 3 {
            let num: u64 = num_str.parse().unwrap_or(0);
            tags.insert(format!("leading:{num}"));
        }
    }
    tags
}

fn extract_iso_dates(title: &str, stem: &str) -> BTreeSet<String> {
    let mut dates = BTreeSet::new();
    for text in [title, stem] {
        for mat in RE_ISO_DATE.find_iter(text) {
            dates.insert(mat.as_str().to_string());
        }
    }
    dates
}

fn extract_artifact_role(stem: &str) -> Option<&'static str> {
    let lower = stem.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split(['-', '_']).collect();
    // Check from the right (excluding trailing years like `2026`) so `foo-design-2026` -> `design`
    for part in parts.iter().rev() {
        if part.len() == 4 && part.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if let Some(&role) = ARTIFACT_ROLES.iter().find(|&&r| r == *part) {
            return Some(role);
        }
    }
    None
}

fn compute_three_word_shingles(body: &str) -> HashSet<u64> {
    let words: Vec<String> = RE_WORD
        .find_iter(&body.to_ascii_lowercase())
        .map(|m| m.as_str().to_string())
        .collect();
    if words.len() < 3 {
        return HashSet::new();
    }
    let mut shingles = HashSet::with_capacity(words.len() - 2);
    for win in words.windows(3) {
        let mut h = DefaultHasher::new();
        win[0].hash(&mut h);
        0xffu8.hash(&mut h);
        win[1].hash(&mut h);
        0xffu8.hash(&mut h);
        win[2].hash(&mut h);
        shingles.insert(h.finish());
    }
    shingles
}

fn jaccard_set<T: Eq + Hash>(a: &HashSet<T>, b: &HashSet<T>) -> (usize, f64) {
    if a.is_empty() || b.is_empty() {
        return (0, 0.0);
    }
    let (small, big) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let inter = small.iter().filter(|x| big.contains(*x)).count();
    let union = a.len() + b.len() - inter;
    if union == 0 {
        (0, 0.0)
    } else {
        (inter, inter as f64 / union as f64)
    }
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            if ra < rb {
                self.parent[rb] = ra;
            } else {
                self.parent[ra] = rb;
            }
        }
    }
}

/// Dynamically discover high-precision duplicate documentation clusters across `docs/src/` (`ORG-01`).
///
/// Excludes `/archive/`, `.well-known/`, `SUMMARY.md`, multi-domain hubs, sibling phases/dates/roles,
/// and boilerplate token-overlap noise. Detects:
/// 1. Explicit 1:1 `contracts/documentation/canonical-map.v1.yaml` aliases.
/// 2. Short (`<= 30` lines) explicit redirect / entrypoint mirror stubs.
/// 3. Genuine content duplicates (`title+slug` Jaccard `>= 0.75` with `>= 2` shared informative tokens
///    AND 3-word body shingle Jaccard `>= 0.72`).
pub fn discover_duplicate_clusters(repo_root: &Path) -> Result<Vec<DuplicateCluster>, String> {
    let docs_dir = repo_root.join("docs/src");
    if !docs_dir.is_dir() {
        return Ok(Vec::new());
    }

    let cmap = load_canonical_map(repo_root);
    let mut edges: Vec<(String, String, Option<String>)> = Vec::new();
    let mut assigned_stubs: HashSet<String> = HashSet::new();

    // 1. Explicit 1:1 canonical-map.v1.yaml aliases
    for domain in &cmap.domains {
        let Some(ref raw_canon) = domain.canon_doc else {
            continue;
        };
        let canon = norm_rel_path(raw_canon);
        if !canon.starts_with("docs/src/")
            || is_excluded_doc_path(&canon)
            || !repo_root.join(&canon).is_file()
        {
            continue;
        }
        let canon_url = doc_path_to_public_url(&canon);
        for raw_alias in &domain.aliases {
            let alias = norm_rel_path(raw_alias);
            if alias == canon
                || !alias.starts_with("docs/src/")
                || is_excluded_doc_path(&alias)
                || cmap.multi_domain_hubs.contains(&alias)
                || !repo_root.join(&alias).is_file()
                || doc_path_to_public_url(&alias) == canon_url
            {
                continue;
            }
            assigned_stubs.insert(alias.clone());
            edges.push((
                canon.clone(),
                alias,
                Some(format!("canonical-map:{}", domain.id)),
            ));
        }
    }

    // Collect all eligible docs/src/*.md(x) files deterministically
    let mut rel_paths = Vec::new();
    for entry in WalkDir::new(&docs_dir)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        if ext != "md" && ext != "mdx" {
            continue;
        }
        let Ok(rel) = path.strip_prefix(repo_root) else {
            continue;
        };
        let rel_str = norm_rel_path(&rel.to_string_lossy());
        if is_excluded_doc_path(&rel_str) || cmap.multi_domain_hubs.contains(&rel_str) {
            continue;
        }
        rel_paths.push(rel_str);
    }
    rel_paths.sort();

    struct IndexedDoc {
        rel_path: String,
        public_url: String,
        tokens: HashSet<String>,
        seq_tags: BTreeSet<String>,
        iso_dates: BTreeSet<String>,
        role: Option<&'static str>,
        body: String,
    }

    let mut prose_docs: Vec<IndexedDoc> = Vec::new();

    // 2. Short explicit redirect / mirror stubs + index remaining docs for content similarity
    for rel_str in &rel_paths {
        let Ok(content) = fs::read_to_string(repo_root.join(rel_str)) else {
            continue;
        };
        let meta = parse_doc_meta(&content);
        if assigned_stubs.contains(rel_str) {
            continue;
        }
        if meta.line_count <= 30 && meta.is_redirect_stub {
            if let Some(target_rel) = resolve_stub_primary_target(
                repo_root,
                &docs_dir,
                rel_str,
                &meta,
                &cmap.multi_domain_hubs,
            ) {
                assigned_stubs.insert(rel_str.clone());
                let slug = doc_path_to_public_url(&target_rel)
                    .trim_matches('/')
                    .replace('/', "-");
                let cid = if slug.is_empty() {
                    "redirect-stub:root".to_string()
                } else {
                    format!("redirect-stub:{slug}")
                };
                edges.push((target_rel, rel_str.clone(), Some(cid)));
            }
            continue;
        }

        let stem = Path::new(rel_str)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .trim_end_matches(".generated");
        let tokens = informative_tokens(&meta.title, stem);
        if tokens.len() < 2 {
            continue;
        }
        prose_docs.push(IndexedDoc {
            rel_path: rel_str.clone(),
            public_url: doc_path_to_public_url(rel_str),
            tokens,
            seq_tags: extract_sequence_tags(&meta.title, stem),
            iso_dates: extract_iso_dates(&meta.title, stem),
            role: extract_artifact_role(stem),
            body: meta.body.to_string(),
        });
    }

    // 3. Genuine content duplicate pairs (token inverted index -> exact Jaccard -> body 3-shingle Jaccard)
    let mut token_to_docs: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, doc) in prose_docs.iter().enumerate() {
        for tok in &doc.tokens {
            token_to_docs.entry(tok.as_str()).or_default().push(idx);
        }
    }

    let mut candidate_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
    for indices in token_to_docs.values() {
        if indices.len() < 2 || indices.len() > 128 {
            continue;
        }
        for i in 0..indices.len() {
            for j in (i + 1)..indices.len() {
                let a = indices[i].min(indices[j]);
                let b = indices[i].max(indices[j]);
                candidate_pairs.insert((a, b));
            }
        }
    }

    let mut shingle_cache: HashMap<usize, HashSet<u64>> = HashMap::new();
    for (i, j) in candidate_pairs {
        let doc_a = &prose_docs[i];
        let doc_b = &prose_docs[j];

        if doc_a.public_url == doc_b.public_url {
            continue;
        }
        if doc_a.seq_tags != doc_b.seq_tags
            && (!doc_a.seq_tags.is_empty() || !doc_b.seq_tags.is_empty())
        {
            continue;
        }
        if !doc_a.iso_dates.is_empty()
            && !doc_b.iso_dates.is_empty()
            && doc_a.iso_dates != doc_b.iso_dates
        {
            continue;
        }
        if doc_a.role.is_some() && doc_b.role.is_some() && doc_a.role != doc_b.role {
            continue;
        }

        let (shared_tokens, title_jaccard) = jaccard_set(&doc_a.tokens, &doc_b.tokens);
        if shared_tokens < 2 || title_jaccard < 0.75 {
            continue;
        }

        let shingles_a = shingle_cache
            .entry(i)
            .or_insert_with(|| compute_three_word_shingles(&doc_a.body))
            .clone();
        let shingles_b = shingle_cache
            .entry(j)
            .or_insert_with(|| compute_three_word_shingles(&doc_b.body));
        let (_shared_shingles, body_jaccard) = jaccard_set(&shingles_a, shingles_b);
        if body_jaccard < 0.72 {
            continue;
        }

        edges.push((doc_a.rel_path.clone(), doc_b.rel_path.clone(), None));
    }

    if edges.is_empty() {
        return Ok(Vec::new());
    }

    // Group connected components deterministically via Union-Find
    let mut path_to_id: BTreeMap<String, usize> = BTreeMap::new();
    let mut id_to_path: Vec<String> = Vec::new();
    for (a, b, _) in &edges {
        for p in [a, b] {
            if !path_to_id.contains_key(p) {
                let id = id_to_path.len();
                path_to_id.insert(p.clone(), id);
                id_to_path.push(p.clone());
            }
        }
    }

    let mut uf = UnionFind::new(id_to_path.len());
    for (a, b, _) in &edges {
        uf.union(path_to_id[a], path_to_id[b]);
    }

    let mut comp_paths: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    let mut comp_labels: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    for (idx, p) in id_to_path.iter().enumerate() {
        let root = uf.find(idx);
        comp_paths.entry(root).or_default().insert(p.clone());
    }
    for (a, _, label) in &edges {
        if let Some(lbl) = label {
            let root = uf.find(path_to_id[a]);
            comp_labels.entry(root).or_default().insert(lbl.clone());
        }
    }

    let mut clusters = Vec::new();
    for (root, path_set) in comp_paths {
        if path_set.len() < 2 {
            continue;
        }
        let paths: Vec<String> = path_set.into_iter().collect();
        let cluster_id = comp_labels
            .get(&root)
            .and_then(|s| s.iter().next().cloned())
            .unwrap_or_else(|| {
                let slug = Path::new(&paths[0])
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("cluster")
                    .to_ascii_lowercase();
                format!("content-duplicate:{slug}")
            });
        clusters.push(DuplicateCluster { cluster_id, paths });
    }
    clusters.sort_by(|a, b| {
        a.cluster_id
            .cmp(&b.cluster_id)
            .then_with(|| a.paths.cmp(&b.paths))
    });
    Ok(clusters)
}

fn normalize_redirect_url_for_graph(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return trimmed;
    }
    if trimmed.ends_with('*') || trimmed.ends_with(".html") || trimmed.ends_with(".txt") {
        trimmed
    } else if trimmed == "/" {
        "/".to_string()
    } else {
        format!("/{}/", trimmed.trim_matches('/'))
    }
}

/// Validate that `# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS` and `# END OPENWIKI-CONSOLIDATED-REDIRECTS`
/// markers in `_redirects` are properly paired (fail-closed on unclosed, stray, or duplicate markers).
pub fn validate_managed_redirects_markers(existing_redirects_text: &str) -> Result<(), String> {
    let mut in_managed = false;
    let mut block_count = 0usize;
    for (idx, line) in existing_redirects_text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed == MANAGED_REDIRECTS_START {
            if in_managed {
                return Err(format!(
                    "malformed _redirects at line {}: nested `{MANAGED_REDIRECTS_START}` before `{MANAGED_REDIRECTS_END}`",
                    idx + 1
                ));
            }
            block_count += 1;
            if block_count > 1 {
                return Err(format!(
                    "malformed _redirects at line {}: duplicate `{MANAGED_REDIRECTS_START}` block",
                    idx + 1
                ));
            }
            in_managed = true;
        } else if trimmed == MANAGED_REDIRECTS_END {
            if !in_managed {
                return Err(format!(
                    "malformed _redirects at line {}: stray `{MANAGED_REDIRECTS_END}` without matching `{MANAGED_REDIRECTS_START}`",
                    idx + 1
                ));
            }
            in_managed = false;
        }
    }
    if in_managed {
        return Err(format!(
            "malformed _redirects: unclosed `{MANAGED_REDIRECTS_START}` without matching `{MANAGED_REDIRECTS_END}`"
        ));
    }
    Ok(())
}

fn wildcard_prefix_matches(pattern: &str, url: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        url.starts_with(prefix) || (prefix.ends_with('/') && url == prefix.trim_end_matches('/'))
    } else {
        pattern == url
    }
}

fn expand_wildcard_target(pattern: &str, url: &str, target: &str) -> String {
    if let Some(prefix) = pattern.strip_suffix('*')
        && target.contains(":splat")
        && let Some(splat) = url.strip_prefix(prefix)
    {
        return normalize_redirect_url_for_graph(&target.replace(":splat", splat));
    }
    target.to_string()
}

fn matches_existing_from_or_wildcard(existing_froms: &HashSet<String>, url: &str) -> bool {
    if existing_froms.contains(url) {
        return true;
    }
    existing_froms
        .iter()
        .any(|pat| pat.ends_with('*') && wildcard_prefix_matches(pat, url))
}

fn parse_existing_unmanaged_redirects(
    existing_redirects_text: &str,
) -> (
    HashSet<String>,
    HashSet<String>,
    HashMap<String, Vec<String>>,
) {
    let mut existing_froms = HashSet::new();
    let mut existing_tos = HashSet::new();
    let mut graph: HashMap<String, Vec<String>> = HashMap::new();
    let mut in_managed = false;

    for line in existing_redirects_text.lines() {
        let trimmed = line.trim();
        if trimmed == MANAGED_REDIRECTS_START {
            in_managed = true;
            continue;
        }
        if trimmed == MANAGED_REDIRECTS_END {
            in_managed = false;
            continue;
        }
        if in_managed || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        if let (Some(from), Some(to)) = (parts.next(), parts.next()) {
            let from_norm = normalize_redirect_url_for_graph(from);
            let to_norm = normalize_redirect_url_for_graph(to);
            existing_froms.insert(from_norm.clone());
            existing_tos.insert(to_norm.clone());
            graph.entry(from_norm).or_default().push(to_norm);
        }
    }

    (existing_froms, existing_tos, graph)
}

fn creates_redirect_cycle(graph: &HashMap<String, Vec<String>>, from: &str, to: &str) -> bool {
    if from == to || (from.ends_with('*') && wildcard_prefix_matches(from, to)) {
        return true;
    }
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(to.to_string());
    visited.insert(to.to_string());

    while let Some(cur) = queue.pop_front() {
        if cur == from || (from.ends_with('*') && wildcard_prefix_matches(from, &cur)) {
            return true;
        }
        if let Some(neighbors) = graph.get(&cur) {
            for next in neighbors {
                if next == from || (from.ends_with('*') && wildcard_prefix_matches(from, next)) {
                    return true;
                }
                if visited.insert(next.clone()) {
                    queue.push_back(next.clone());
                }
            }
        }
        for (pat, neighbors) in graph {
            if pat.ends_with('*') && wildcard_prefix_matches(pat, &cur) {
                for target in neighbors {
                    let expanded = expand_wildcard_target(pat, &cur, target);
                    if expanded == from
                        || (from.ends_with('*') && wildcard_prefix_matches(from, &expanded))
                    {
                        return true;
                    }
                    if visited.insert(expanded.clone()) {
                        queue.push_back(expanded);
                    }
                }
            }
        }
    }
    false
}

/// Disk-verified, status-aware, archive-safe, and cycle-guarded duplicate consolidation planner (`ORG-01`).
pub fn plan_verified_duplicate_consolidation(
    repo_root: &Path,
    clusters: &[DuplicateCluster],
    existing_redirects_text: &str,
) -> Result<Vec<ClusterConsolidationPlan>, String> {
    validate_managed_redirects_markers(existing_redirects_text)?;
    let cmap = load_canonical_map(repo_root);
    let (mut existing_froms, mut existing_tos, mut graph) =
        parse_existing_unmanaged_redirects(existing_redirects_text);

    let mut plans = Vec::new();
    for cluster in clusters {
        let mut valid_paths: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        for raw_p in &cluster.paths {
            let p = norm_rel_path(raw_p);
            if !seen.insert(p.clone()) {
                continue;
            }
            if is_archive_path(&p) || touches_archive_or_retired(&doc_path_to_public_url(&p)) {
                continue;
            }
            if repo_root.join(&p).is_file() {
                valid_paths.push(p);
            }
        }
        if valid_paths.len() < 2 {
            continue;
        }

        let mut ranked: Vec<(String, (u8, u8, usize))> = valid_paths
            .into_iter()
            .map(|p| {
                let (is_current_non_redirect, is_redirect_stub) =
                    fs::read_to_string(repo_root.join(&p))
                        .map(|text| {
                            let meta = parse_doc_meta(&text);
                            (meta.is_current_non_redirect, meta.is_redirect_stub)
                        })
                        .unwrap_or((false, false));
                let is_canon_doc = cmap.canon_docs.contains(&p);
                let rank = canonical_rank_detailed(
                    &p,
                    is_canon_doc,
                    is_current_non_redirect,
                    is_redirect_stub,
                );
                (p, rank)
            })
            .collect();

        ranked.sort_by(|(pa, ra), (pb, rb)| ra.cmp(rb).then_with(|| pa.cmp(pb)));

        let canonical = ranked[0].0.clone();
        let canonical_url = doc_path_to_public_url(&canonical);
        if touches_archive_or_retired(&canonical_url) {
            continue;
        }
        let canonical_norm = normalize_redirect_url_for_graph(&canonical_url);
        if matches_existing_from_or_wildcard(&existing_froms, &canonical_norm) {
            continue;
        }

        let mut accepted_retired = Vec::new();
        let mut accepted_redirects = Vec::new();
        for (ret, _) in ranked.into_iter().skip(1) {
            let from_url = doc_path_to_public_url(&ret);
            if from_url == canonical_url || touches_archive_or_retired(&from_url) {
                continue;
            }
            let from_norm = normalize_redirect_url_for_graph(&from_url);
            if matches_existing_from_or_wildcard(&existing_froms, &from_norm)
                || existing_tos.contains(&from_norm)
            {
                continue;
            }
            if creates_redirect_cycle(&graph, &from_norm, &canonical_norm) {
                continue;
            }
            existing_froms.insert(from_norm.clone());
            existing_tos.insert(canonical_norm.clone());
            graph
                .entry(from_norm)
                .or_default()
                .push(canonical_norm.clone());
            accepted_retired.push(ret);
            accepted_redirects.push((from_url, canonical_url.clone(), 301u16));
        }

        if !accepted_redirects.is_empty() {
            plans.push(ClusterConsolidationPlan {
                cluster_id: cluster.cluster_id.clone(),
                canonical_path: canonical,
                retired_paths: accepted_retired,
                redirects: accepted_redirects,
            });
        }
    }

    Ok(plans)
}

/// Select the canonical SSOT page for each duplicate cluster and synthesize 301 redirects (`DEBT-01`).
pub fn plan_duplicate_cluster_consolidation(
    clusters: &[DuplicateCluster],
) -> Vec<ClusterConsolidationPlan> {
    let mut plans = Vec::with_capacity(clusters.len());
    for cluster in clusters {
        if cluster.paths.len() < 2 {
            continue;
        }
        let mut sorted = cluster.paths.clone();
        sorted.sort_by(|a, b| {
            canonical_rank(a)
                .cmp(&canonical_rank(b))
                .then_with(|| a.cmp(b))
        });
        let canonical = sorted[0].clone();
        let canonical_url = doc_path_to_public_url(&canonical);
        let retired: Vec<String> = sorted.into_iter().skip(1).collect();
        let redirects = retired
            .iter()
            .filter_map(|ret| {
                let from_url = doc_path_to_public_url(ret);
                if from_url != canonical_url {
                    Some((from_url, canonical_url.clone(), 301u16))
                } else {
                    None
                }
            })
            .collect();
        plans.push(ClusterConsolidationPlan {
            cluster_id: cluster.cluster_id.clone(),
            canonical_path: canonical,
            retired_paths: retired,
            redirects,
        });
    }
    plans
}

/// Render Cloudflare Pages / Starlight `_redirects` lines from consolidation plans (`DEBT-01`).
pub fn render_redirects_block(plans: &[ClusterConsolidationPlan]) -> String {
    let mut lines = Vec::new();
    for plan in plans {
        for (from, to, code) in &plan.redirects {
            lines.push(format!("{from} {to} {code}"));
        }
    }
    lines.sort();
    lines.dedup();
    lines.join("\n")
}

/// Idempotently upsert the delimited managed redirects block inside `_redirects` text (`ORG-01`),
/// preserving all lines outside `# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS ... # END OPENWIKI-CONSOLIDATED-REDIRECTS`
/// verbatim.
pub fn upsert_managed_redirects_section(
    existing_text: &str,
    plans: &[ClusterConsolidationPlan],
) -> String {
    let eol = if existing_text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let rendered_body = render_redirects_block(plans);
    let managed_block = if rendered_body.is_empty() {
        format!("{MANAGED_REDIRECTS_START}{eol}{MANAGED_REDIRECTS_END}")
    } else {
        let body_eol = if eol == "\r\n" {
            rendered_body.replace('\n', "\r\n")
        } else {
            rendered_body
        };
        format!("{MANAGED_REDIRECTS_START}{eol}{body_eol}{eol}{MANAGED_REDIRECTS_END}")
    };

    // Locate exact line-aligned markers if already present
    let mut start_byte = None;
    let mut end_byte = None;
    let mut offset = 0usize;
    for line in existing_text.split_inclusive('\n') {
        let clean = line.trim_end_matches(&['\r', '\n'][..]);
        if clean.trim() == MANAGED_REDIRECTS_START && start_byte.is_none() {
            start_byte = Some(offset);
        } else if clean.trim() == MANAGED_REDIRECTS_END && start_byte.is_some() {
            // Stop before the line's trailing newline so surrounding newlines stay untouched
            end_byte = Some(offset + clean.len());
            break;
        }
        offset += line.len();
    }

    if let (Some(start), Some(end)) = (start_byte, end_byte) {
        let mut out = String::with_capacity(existing_text.len() + managed_block.len());
        out.push_str(&existing_text[..start]);
        out.push_str(&managed_block);
        out.push_str(&existing_text[end..]);
        return out;
    }

    if existing_text.is_empty() {
        return format!("{managed_block}{eol}");
    }

    let mut out = String::with_capacity(existing_text.len() + managed_block.len() + 4);
    out.push_str(existing_text);
    if existing_text.ends_with("\r\n\r\n") || existing_text.ends_with("\n\n") {
        // Already separated by blank line
    } else if existing_text.ends_with('\n') {
        out.push_str(eol);
    } else {
        out.push_str(eol);
        out.push_str(eol);
    }
    out.push_str(&managed_block);
    out.push_str(eol);
    out
}

/// Load the normalized lowercase source routes (`/foo/`) inside the managed
/// `# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS` ... `# END OPENWIKI-CONSOLIDATED-REDIRECTS`
/// block of `docs-astro/public/_redirects` (matching `setup-content.mjs` and `page-index.mjs`).
#[must_use]
pub fn load_managed_redirect_source_routes(repo_root: &Path) -> HashSet<String> {
    let mut froms = HashSet::new();
    let redirects_path = repo_root.join("docs-astro/public/_redirects");
    let Ok(content) = fs::read_to_string(&redirects_path) else {
        return froms;
    };
    let mut in_managed = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == MANAGED_REDIRECTS_START {
            in_managed = true;
            continue;
        }
        if trimmed == MANAGED_REDIRECTS_END {
            in_managed = false;
            continue;
        }
        if !in_managed || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        if let (Some(raw_from), Some(_raw_to)) = (parts.next(), parts.next()) {
            let clean = raw_from.trim().to_ascii_lowercase();
            if clean.is_empty() || clean.ends_with('*') {
                continue;
            }
            let norm = if clean == "/" {
                "/".to_string()
            } else {
                format!("/{}/", clean.trim_matches('/'))
            };
            froms.insert(norm);
        }
    }
    froms
}

/// True when `page_path` resolves to a `docs/src/` Markdown page whose Starlight public URL
/// is listed in `managed_froms` (as loaded by [`load_managed_redirect_source_routes`]).
#[must_use]
pub fn is_managed_redirect_source_doc(
    repo_root: &Path,
    page_path: &str,
    managed_froms: &HashSet<String>,
) -> bool {
    if managed_froms.is_empty() {
        return false;
    }
    let raw_path = Path::new(page_path);
    let rel_str = if raw_path.is_absolute() {
        raw_path
            .strip_prefix(repo_root)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| page_path.to_string())
    } else {
        page_path.to_string()
    };
    let norm = norm_rel_path(&rel_str);
    let lower = norm.to_ascii_lowercase();
    if !norm.starts_with("docs/src/") || !(lower.ends_with(".md") || lower.ends_with(".mdx")) {
        return false;
    }
    let route = doc_path_to_public_url(&norm);
    managed_froms.contains(&route)
}

fn format_yaml_superseded_by(canonical_doc_path: &str) -> Result<String, String> {
    let trimmed = canonical_doc_path.trim();
    if trimmed.is_empty() {
        return Err("superseded_by target must not be empty".to_string());
    }
    if trimmed.contains('\n') || trimmed.contains('\r') || trimmed.contains('\0') {
        return Err("superseded_by must not contain control characters".to_string());
    }
    let quoted = serde_json::to_string(trimmed)
        .map_err(|e| format!("failed to escape superseded_by value: {e}"))?;
    Ok(format!("superseded_by: {quoted}"))
}

/// Demote a still-`status: "current"` (or omitted-status) document with valid YAML frontmatter
/// to `status: "deprecated"` and `superseded_by: "<canonical_doc_path>"`, preserving UTF-8 BOM
/// and LF/CRLF line endings. Already non-current or frontmatter-less docs are returned unchanged.
fn demote_duplicate_source_markdown(
    markdown: &str,
    canonical_doc_path: &str,
) -> Result<String, String> {
    let superseded_line = format_yaml_superseded_by(canonical_doc_path)?;
    let (bom, rest) = match markdown.strip_prefix('\u{feff}') {
        Some(r) => ("\u{feff}", r),
        None => ("", markdown),
    };
    let eol = if rest.contains("\r\n") { "\r\n" } else { "\n" };

    let open_len = if rest.starts_with("---\r\n") {
        5
    } else if rest.starts_with("---\n") {
        4
    } else {
        0
    };
    if open_len == 0 {
        return Ok(markdown.to_string());
    }

    let open_delim = &rest[..open_len];
    let after_open = &rest[open_len..];
    let mut offset = 0usize;
    let mut fm_end = None;
    for line in after_open.split_inclusive('\n') {
        let clean = line.trim_end_matches(&['\r', '\n'][..]).trim();
        if clean == "---" || clean == "..." {
            fm_end = Some(offset);
            break;
        }
        offset += line.len();
    }
    let Some(end) = fm_end else {
        return Ok(markdown.to_string());
    };

    let fm_slice = &after_open[..end];
    let tail = &after_open[end..];

    let mut status = "current".to_string();
    if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(fm_slice)
        && let Some(map) = yaml.as_mapping()
    {
        if let Some(s) = map
            .get(serde_yaml::Value::String("status".to_string()))
            .and_then(|v| v.as_str())
            && !s.trim().is_empty()
        {
            status = s.trim().to_ascii_lowercase();
        }
    } else {
        for line in fm_slice.lines() {
            let trimmed = line.trim();
            if let Some(v) = trimmed.strip_prefix("status:") {
                let s = v
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_ascii_lowercase();
                if !s.is_empty() {
                    status = s;
                }
            }
        }
    }

    if status != "current" {
        return Ok(markdown.to_string());
    }

    let mut updated_fm = String::with_capacity(fm_slice.len() + superseded_line.len() + 64);
    let mut replaced_status = false;
    let mut replaced_superseded = false;

    for line in fm_slice.split_inclusive('\n') {
        let line_eol = if line.ends_with("\r\n") {
            "\r\n"
        } else if line.ends_with('\n') {
            "\n"
        } else {
            ""
        };
        let content_part = line.trim_end_matches(&['\r', '\n'][..]);
        if !replaced_status && content_part.starts_with("status:") {
            updated_fm.push_str("status: \"deprecated\"");
            updated_fm.push_str(if line_eol.is_empty() { eol } else { line_eol });
            replaced_status = true;
        } else if !replaced_superseded && content_part.starts_with("superseded_by:") {
            updated_fm.push_str(&superseded_line);
            updated_fm.push_str(if line_eol.is_empty() { eol } else { line_eol });
            replaced_superseded = true;
        } else {
            updated_fm.push_str(line);
        }
    }

    if !replaced_status {
        if !updated_fm.is_empty() && !updated_fm.ends_with('\n') {
            updated_fm.push_str(eol);
        }
        updated_fm.push_str("status: \"deprecated\"");
        updated_fm.push_str(eol);
    }
    if !replaced_superseded {
        if !updated_fm.is_empty() && !updated_fm.ends_with('\n') {
            updated_fm.push_str(eol);
        }
        updated_fm.push_str(&superseded_line);
        updated_fm.push_str(eol);
    }

    Ok(format!("{bom}{open_delim}{updated_fm}{tail}"))
}

fn validate_redirect_plans_against_existing(
    existing_redirects_text: &str,
    plans: &[ClusterConsolidationPlan],
) -> Result<(), String> {
    let (unmanaged_froms, unmanaged_tos, mut graph) =
        parse_existing_unmanaged_redirects(existing_redirects_text);
    let mut managed_from_to: BTreeMap<String, String> = BTreeMap::new();

    for plan in plans {
        for (raw_from, raw_to, _code) in &plan.redirects {
            let from_norm = normalize_redirect_url_for_graph(raw_from);
            let to_norm = normalize_redirect_url_for_graph(raw_to);
            if from_norm.is_empty() || to_norm.is_empty() {
                return Err(format!(
                    "invalid empty redirect rule in cluster `{}`: `{raw_from}` -> `{raw_to}`",
                    plan.cluster_id
                ));
            }
            if from_norm == to_norm {
                return Err(format!(
                    "redirect self-loop detected in cluster `{}`: `{from_norm}` -> `{to_norm}`",
                    plan.cluster_id
                ));
            }
            if let Some(prev_to) = managed_from_to.get(&from_norm) {
                if prev_to != &to_norm {
                    return Err(format!(
                        "redirect source collision: `{from_norm}` maps to both `{prev_to}` and `{to_norm}`"
                    ));
                }
                continue;
            }
            if matches_existing_from_or_wildcard(&unmanaged_froms, &from_norm) {
                return Err(format!(
                    "redirect source collision: `{from_norm}` conflicts with an existing unmanaged redirect"
                ));
            }
            if matches_existing_from_or_wildcard(&unmanaged_froms, &to_norm) {
                return Err(format!(
                    "redirect target collision: `{to_norm}` (from `{from_norm}`) is already redirected by an unmanaged rule"
                ));
            }
            if unmanaged_tos.contains(&from_norm) {
                return Err(format!(
                    "redirect target collision: source `{from_norm}` is already a target of an existing unmanaged redirect"
                ));
            }
            if creates_redirect_cycle(&graph, &from_norm, &to_norm) {
                return Err(format!(
                    "redirect loop detected: adding `{from_norm}` -> `{to_norm}` creates a cycle"
                ));
            }
            managed_from_to.insert(from_norm.clone(), to_norm.clone());
            graph.entry(from_norm).or_default().push(to_norm);
        }
    }

    for (from_norm, to_norm) in &managed_from_to {
        if managed_from_to.contains_key(to_norm) {
            return Err(format!(
                "redirect target collision: managed target `{to_norm}` (from `{from_norm}`) is also a managed redirect source"
            ));
        }
    }

    Ok(())
}

fn path_has_symlink_component(repo_root: &Path, rel: &str) -> bool {
    let mut cur = repo_root.to_path_buf();
    for comp in Path::new(rel).components() {
        if let Component::Normal(seg) = comp {
            cur.push(seg);
            if let Ok(meta) = fs::symlink_metadata(&cur)
                && meta.file_type().is_symlink()
            {
                return true;
            }
        }
    }
    false
}

/// Write or update the managed redirects block in `docs-astro/public/_redirects` idempotently (`ORG-01`, `TRIAGE-01`),
/// enforcing the Cloudflare `<= MAX_CLOUDFLARE_REDIRECT_RULES` total-rule cap, target-route collision/loop rejection,
/// and path-jailed demotion of still-`status: "current"` duplicate source pages to `status: "deprecated"` with
/// `superseded_by: "<canonical_doc_path>"` (never touching `*.generated.md` or `archive/`).
/// Returns `Ok(true)` if `_redirects` or any duplicate source page changed, `Ok(false)` if already up to date.
pub fn write_consolidated_redirects(
    repo_root: &Path,
    plans: &[ClusterConsolidationPlan],
) -> Result<bool, String> {
    let target = repo_root.join("docs-astro/public/_redirects");
    let existing = if target.is_file() {
        fs::read_to_string(&target)
            .map_err(|e| format!("failed to read {}: {e}", target.display()))?
    } else {
        String::new()
    };
    validate_managed_redirects_markers(&existing)?;
    validate_redirect_plans_against_existing(&existing, plans)?;

    let updated = upsert_managed_redirects_section(&existing, plans);
    let total_rules = updated
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .count();
    if total_rules > MAX_CLOUDFLARE_REDIRECT_RULES {
        return Err(format!(
            "refusing to write _redirects: {total_rules} redirect rule(s) exceed MAX_CLOUDFLARE_REDIRECT_RULES ({MAX_CLOUDFLARE_REDIRECT_RULES})"
        ));
    }

    let mut demotions_to_write: Vec<(PathBuf, String)> = Vec::new();
    let mut seen_demotion_paths: HashSet<PathBuf> = HashSet::new();
    for plan in plans {
        let canonical_rel = norm_rel_path(&plan.canonical_path);
        for raw_retired in &plan.retired_paths {
            let trimmed_raw = raw_retired.trim();
            let norm_ret = norm_rel_path(trimmed_raw);
            let lower = norm_ret.to_ascii_lowercase();
            if is_archive_path(&norm_ret)
                || lower.ends_with(".generated.md")
                || lower.ends_with(".generated.mdx")
            {
                continue;
            }
            let raw_path = Path::new(trimmed_raw);
            let syntactically_safe = !trimmed_raw.is_empty()
                && !trimmed_raw.contains('\\')
                && !raw_path.is_absolute()
                && !raw_path.components().any(|c| {
                    matches!(
                        c,
                        Component::ParentDir | Component::RootDir | Component::Prefix(_)
                    )
                })
                && norm_ret.starts_with("docs/src/");

            if !syntactically_safe || path_has_symlink_component(repo_root, &norm_ret) {
                super::llm_verifier::validate_jailed_doc_path(repo_root, trimmed_raw)?;
                return Err(format!(
                    "refusing out-of-scope duplicate demotion path: {raw_retired}"
                ));
            }

            let candidate = repo_root.join(&norm_ret);
            match fs::symlink_metadata(&candidate) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => {
                    return Err(format!(
                        "failed to inspect duplicate source {}: {e}",
                        candidate.display()
                    ));
                }
                Ok(_) => {}
            }

            let canon_full = super::llm_verifier::validate_jailed_doc_path(repo_root, &norm_ret)?;
            if !seen_demotion_paths.insert(canon_full.clone()) {
                continue;
            }
            let original = fs::read_to_string(&canon_full)
                .map_err(|e| format!("failed to read {}: {e}", canon_full.display()))?;
            let demoted = demote_duplicate_source_markdown(&original, &canonical_rel)?;
            if demoted != original {
                demotions_to_write.push((canon_full, demoted));
            }
        }
    }

    let redirects_changed = !target.is_file() || updated != existing;
    if redirects_changed {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
        fs::write(&target, updated)
            .map_err(|e| format!("failed to write {}: {e}", target.display()))?;
    }

    let demoted_any = !demotions_to_write.is_empty();
    for (canon_full, content) in demotions_to_write {
        fs::write(&canon_full, content)
            .map_err(|e| format!("failed to write {}: {e}", canon_full.display()))?;
    }

    Ok(redirects_changed || demoted_any)
}

/// Shrink-only ratchet for KB facet backlog paths (`DEBT-03`):
/// Removes `graduated_or_retired_paths` from `current_backlog_paths` and enforces
/// that no new paths are ever added.
pub fn ratchet_kb_facet_backlog(
    current_backlog_paths: &[String],
    proposed_backlog_paths: &[String],
) -> Result<usize, String> {
    let current_set: BTreeSet<&str> = current_backlog_paths.iter().map(String::as_str).collect();
    let proposed_set: BTreeSet<&str> = proposed_backlog_paths.iter().map(String::as_str).collect();

    let added: Vec<&str> = proposed_set.difference(&current_set).copied().collect();
    if !added.is_empty() {
        return Err(format!(
            "kb-facet-backlog ratchet violation: {} new path(s) added (first: {})",
            added.len(),
            added[0]
        ));
    }
    Ok(current_set.len().saturating_sub(proposed_set.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempRepoGuard(PathBuf);

    impl TempRepoGuard {
        fn new(label: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "vox-consolidation-test-{label}-{}-{seq}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp repo");
            Self(dir)
        }

        fn write(&self, rel: &str, content: &str) {
            let full = self.0.join(rel);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).expect("create parent dirs");
            }
            fs::write(full, content).expect("write fixture file");
        }
    }

    impl Drop for TempRepoGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn duplicate_cluster_picks_generated_or_ssot_and_emits_301_redirects() {
        let clusters = vec![DuplicateCluster {
            cluster_id: "env-vars".into(),
            paths: vec![
                "docs/src/ref/env-vars.md".into(),
                "docs/src/reference/env-vars.generated.md".into(),
            ],
        }];
        let plans = plan_duplicate_cluster_consolidation(&clusters);
        assert_eq!(plans.len(), 1);
        assert_eq!(
            plans[0].canonical_path,
            "docs/src/reference/env-vars.generated.md"
        );
        let redirects = render_redirects_block(&plans);
        assert_eq!(
            redirects,
            "/ref/env-vars/ /reference/env-varsgenerated/ 301"
        );
    }

    #[test]
    fn starlight_doc_slug_matches_doc_slug_mjs_parity() {
        assert_eq!(starlight_doc_slug("index.generated.md"), "indexgenerated");
        assert_eq!(
            starlight_doc_slug("architecture/subsystems/index.generated.md"),
            "architecture/subsystems/indexgenerated"
        );
        assert_eq!(
            starlight_doc_slug("api/index.generated.md"),
            "api/indexgenerated"
        );
        assert_eq!(
            starlight_doc_slug("vox-cli.generated.md"),
            "vox-cligenerated"
        );
        assert_eq!(
            starlight_doc_slug("api/vox-cli.generated.md"),
            "api/vox-cligenerated"
        );
        assert_eq!(starlight_doc_slug("qwen-3.7-eval.md"), "qwen-37-eval");
        assert_eq!(
            starlight_doc_slug("architecture/qwen-3.7-eval.md"),
            "architecture/qwen-37-eval"
        );
        assert_eq!(starlight_doc_slug("index.md"), "");
        assert_eq!(starlight_doc_slug("tutorials/index.md"), "tutorials");
        assert_eq!(
            doc_path_to_public_url("docs/src/api/vox-cli.generated.md"),
            "/api/vox-cligenerated/"
        );
        assert_eq!(doc_path_to_public_url("docs/src/index.md"), "/");
    }

    #[test]
    fn facet_backlog_ratchet_only_shrinks() {
        let cur = vec!["a.md".to_string(), "b.md".to_string(), "c.md".to_string()];
        let shrunk = vec!["a.md".to_string()];
        assert_eq!(ratchet_kb_facet_backlog(&cur, &shrunk).unwrap(), 2);

        let expanded = vec!["a.md".to_string(), "d.md".to_string()];
        assert!(ratchet_kb_facet_backlog(&cur, &expanded).is_err());
    }

    #[test]
    fn discover_duplicate_clusters_filters_archive_sibling_phases_and_boilerplate_token_noise() {
        let repo = TempRepoGuard::new("discover");

        repo.write(
            "contracts/documentation/canonical-map.v1.yaml",
            concat!(
                "schema_version: 1\n",
                "domains:\n",
                "  - id: env-vars\n",
                "    canon_doc: docs/src/reference/env-vars.md\n",
                "    aliases:\n",
                "      - docs/src/ref/env-vars.md\n",
                "  - id: doc-inventory\n",
                "    canon_doc: docs/src/reference/doc-inventory.md\n",
                "    aliases:\n",
                "      - docs/src/ci/documentation-pointers.md\n",
                "  - id: command-compliance\n",
                "    canon_doc: docs/src/reference/command-compliance.md\n",
                "    aliases:\n",
                "      - docs/src/ci/documentation-pointers.md\n",
            ),
        );

        // (a) Archive must be excluded
        repo.write(
            "docs/src/archive/old-env.md",
            "---\ntitle: \"Environment Variables\"\nstatus: \"archived\"\n---\n\nThe canonical environment variable registry tracks every runtime knob for local execution and deployment.\n",
        );
        repo.write(
            "docs/src/reference/env-vars.md",
            "---\ntitle: \"Environment Variables\"\nstatus: \"current\"\n---\n\nThe canonical environment variable registry tracks every runtime knob for local execution and deployment.\n",
        );

        // (b) Boilerplate token overlaps & numbered siblings must NOT cluster
        repo.write(
            "docs/src/explanation/expl-security.md",
            "---\ntitle: \"Security Explanation\"\nstatus: \"current\"\n---\n\nCapability tokens restrict network and file system operations across isolated actor sandboxes.\n",
        );
        repo.write(
            "docs/src/explanation/expl-memory-model.md",
            "---\ntitle: \"Memory Model Explanation\"\nstatus: \"current\"\n---\n\nImmutable value semantics eliminate data races across concurrent actor mailboxes and durable journals.\n",
        );
        repo.write(
            "docs/src/architecture/vox-compiler-architecture-research-2026.md",
            "---\ntitle: \"Vox Compiler Architecture Research 2026\"\nstatus: \"current\"\n---\n\nLexing parsing type checking and HIR lowering run deterministically before code generation.\n",
        );
        repo.write(
            "docs/src/architecture/vox-playground-architecture-research-2026.md",
            "---\ntitle: \"Vox Playground Architecture Research 2026\"\nstatus: \"current\"\n---\n\nBrowser Monaco editing sends source text to stateless worker endpoints for interactive previews.\n",
        );
        repo.write(
            "docs/src/architecture/phase1-2026.md",
            "---\ntitle: \"Transport Hardening Phase 1\"\nstatus: \"current\"\n---\n\nTransport hardening establishes handshake framing and cipher suite negotiation for initial peer links.\n",
        );
        repo.write(
            "docs/src/architecture/phase2-2026.md",
            "---\ntitle: \"Transport Hardening Phase 2\"\nstatus: \"current\"\n---\n\nTransport hardening establishes handshake framing and cipher suite negotiation for initial peer links.\n",
        );

        // (c) Multi-domain hub alias must NOT redirect away
        repo.write(
            "docs/src/reference/doc-inventory.md",
            "---\ntitle: \"Documentation Inventory\"\nstatus: \"current\"\n---\n\nTracks all documentation files across the repository.\n",
        );
        repo.write(
            "docs/src/reference/command-compliance.md",
            "---\ntitle: \"Command Compliance\"\nstatus: \"current\"\n---\n\nEnforces parity across CLI commands and MCP tools.\n",
        );
        repo.write(
            "docs/src/ci/documentation-pointers.md",
            "---\ntitle: \"Documentation Authority Pointers\"\nstatus: \"current\"\n---\n\nCI pointer hub for doc-inventory and command-compliance.\n",
        );

        // (d1) Real 1:1 alias redirect stub
        repo.write(
            "docs/src/ref/env-vars.md",
            "---\ntitle: \"Environment variables (redirect)\"\ndescription: \"Canonical env var registry lives under docs/src/reference/env-vars.md\"\n---\n\nSee [`docs/src/reference/env-vars.md`](../reference/env-vars.md).\n",
        );

        // (d2) Real entrypoint mirror stub: ADR README -> index
        repo.write(
            "docs/src/adr/index.md",
            "---\ntitle: \"Architecture Decision Records\"\nstatus: \"current\"\n---\n\nCanonical index of architecture decision records.\n",
        );
        repo.write(
            "docs/src/adr/README.md",
            "---\ntitle: \"Architecture Decision Records (index)\"\ndescription: \"Entrypoint mirror for ADR cross-links used by CI doc gates.\"\n---\n\nSee [`index.md`](index.md).\n",
        );

        // (d3) High-similarity prose clones (one legacy, one current)
        let clone_body = concat!(
            "Durable journal compaction merges completed workflow checkpoints into immutable segments ",
            "so replay latency remains bounded under heavy multi-agent concurrency and restart storms. ",
            "Each segment records monotonic sequence bounds and cryptographic integrity hashes for ",
            "deterministic verification during crash recovery.\n"
        );
        repo.write(
            "docs/src/architecture/journal-compaction-legacy.md",
            &format!(
                "---\ntitle: \"Durable Journal Compaction Protocol\"\nstatus: \"legacy\"\n---\n\n{clone_body}"
            ),
        );
        repo.write(
            "docs/src/architecture/durable-journal-compaction.md",
            &format!(
                "---\ntitle: \"Durable Journal Compaction Protocol\"\nstatus: \"current\"\n---\n\n{clone_body}"
            ),
        );

        let clusters = discover_duplicate_clusters(&repo.0).expect("discover clusters");

        let all_clustered: BTreeSet<&str> = clusters
            .iter()
            .flat_map(|c| c.paths.iter().map(String::as_str))
            .collect();

        // Excluded items must NEVER appear
        for excluded in [
            "docs/src/archive/old-env.md",
            "docs/src/explanation/expl-security.md",
            "docs/src/explanation/expl-memory-model.md",
            "docs/src/architecture/vox-compiler-architecture-research-2026.md",
            "docs/src/architecture/vox-playground-architecture-research-2026.md",
            "docs/src/architecture/phase1-2026.md",
            "docs/src/architecture/phase2-2026.md",
            "docs/src/ci/documentation-pointers.md",
        ] {
            assert!(
                !all_clustered.contains(excluded),
                "unexpectedly clustered excluded/noisy doc {excluded}: {clusters:?}"
            );
        }

        // Real duplicates must be discovered
        assert!(
            clusters.iter().any(|c| {
                c.paths.contains(&"docs/src/ref/env-vars.md".to_string())
                    && c.paths
                        .contains(&"docs/src/reference/env-vars.md".to_string())
            }),
            "expected env-vars 1:1 alias cluster: {clusters:?}"
        );
        assert!(
            clusters.iter().any(|c| {
                c.paths.contains(&"docs/src/adr/README.md".to_string())
                    && c.paths.contains(&"docs/src/adr/index.md".to_string())
            }),
            "expected adr README->index cluster: {clusters:?}"
        );
        assert!(
            clusters.iter().any(|c| {
                c.paths
                    .contains(&"docs/src/architecture/journal-compaction-legacy.md".to_string())
                    && c.paths.contains(
                        &"docs/src/architecture/durable-journal-compaction.md".to_string(),
                    )
            }),
            "expected high-similarity journal compaction clone cluster: {clusters:?}"
        );

        // Verify canonical_rank_with_meta ordering directly
        assert!(
            canonical_rank_with_meta("docs/src/reference/env-vars.generated.md", true)
                < canonical_rank_with_meta("docs/src/architecture/wire-ssot.md", true)
        );
        assert!(
            canonical_rank_with_meta("docs/src/adr/index.md", true)
                < canonical_rank_with_meta("docs/src/adr/current-note.md", true)
        );
        assert!(
            canonical_rank_with_meta("docs/src/architecture/durable-journal-compaction.md", true)
                < canonical_rank_with_meta(
                    "docs/src/architecture/journal-compaction-legacy.md",
                    false
                )
        );

        // Verify canonical selection on discovered clusters
        let plans =
            plan_verified_duplicate_consolidation(&repo.0, &clusters, "").expect("plan verified");
        let by_canon: BTreeMap<&str, &ClusterConsolidationPlan> = plans
            .iter()
            .map(|p| (p.canonical_path.as_str(), p))
            .collect();
        assert!(by_canon.contains_key("docs/src/reference/env-vars.md"));
        assert!(by_canon.contains_key("docs/src/adr/index.md"));
        assert!(by_canon.contains_key("docs/src/architecture/durable-journal-compaction.md"));
    }

    #[test]
    fn plan_verified_consolidation_enforces_disk_existence_archive_ban_loop_guards_and_idempotent_redirects()
     {
        let repo = TempRepoGuard::new("verified-plan");

        repo.write(
            "docs/src/adr/index.md",
            "---\ntitle: \"ADR Index\"\nstatus: \"current\"\n---\n\n# ADRs\n",
        );
        repo.write(
            "docs/src/adr/README.md",
            "---\ntitle: \"ADR Mirror\"\ndescription: \"Entrypoint mirror\"\n---\n\nSee [index](index.md).\n",
        );
        repo.write(
            "docs/src/archive/legacy-a.md",
            "---\ntitle: \"Archived\"\nstatus: \"archived\"\n---\n",
        );
        repo.write(
            "docs/src/reference/live-a.md",
            "---\ntitle: \"Live A\"\nstatus: \"current\"\n---\n",
        );
        repo.write(
            "docs/src/reference/loop-a.md",
            "---\ntitle: \"Loop A\"\nstatus: \"legacy\"\n---\n",
        );
        repo.write(
            "docs/src/reference/loop-b.md",
            "---\ntitle: \"Loop B\"\nstatus: \"current\"\n---\n",
        );
        repo.write(
            "docs/src/reference/chain-a.md",
            "---\ntitle: \"Chain A\"\nstatus: \"legacy\"\n---\n",
        );
        repo.write(
            "docs/src/reference/chain-b.md",
            "---\ntitle: \"Chain B\"\nstatus: \"current\"\n---\n",
        );

        let existing_redirects = concat!(
            "# Existing manual rules\n",
            "/archive/* /retired/ 301\n",
            "/reference/loop-b/ /reference/loop-a/ 301\n",
            "/reference/chain-b/ /reference/chain-c/ 301\n",
            "/reference/chain-c/ /reference/chain-a/ 301\n",
        );
        repo.write("docs-astro/public/_redirects", existing_redirects);

        let clusters = vec![
            // Missing target on disk -> must be dropped
            DuplicateCluster {
                cluster_id: "missing-disk".into(),
                paths: vec![
                    "docs/src/reference/live-a.md".into(),
                    "docs/src/reference/does-not-exist.md".into(),
                ],
            },
            // Archive source -> must be dropped
            DuplicateCluster {
                cluster_id: "archive-ban".into(),
                paths: vec![
                    "docs/src/archive/legacy-a.md".into(),
                    "docs/src/reference/live-a.md".into(),
                ],
            },
            // Direct 2-cycle with existing rule (/reference/loop-b/ -> /reference/loop-a/) -> must be dropped
            DuplicateCluster {
                cluster_id: "direct-cycle".into(),
                paths: vec![
                    "docs/src/reference/loop-a.md".into(),
                    "docs/src/reference/loop-b.md".into(),
                ],
            },
            // Transitive 3-cycle (/reference/chain-b/ -> /reference/chain-c/ -> /reference/chain-a/) -> must be dropped
            DuplicateCluster {
                cluster_id: "transitive-cycle".into(),
                paths: vec![
                    "docs/src/reference/chain-a.md".into(),
                    "docs/src/reference/chain-b.md".into(),
                ],
            },
            // Valid uppercase slug normalization (docs/src/adr/README.md -> /adr/readme/ /adr/ 301)
            DuplicateCluster {
                cluster_id: "adr-readme".into(),
                paths: vec![
                    "docs/src/adr/README.md".into(),
                    "docs/src/adr/index.md".into(),
                ],
            },
        ];

        assert_eq!(
            doc_path_to_public_url("docs/src/adr/README.md"),
            "/adr/readme/"
        );
        assert_eq!(doc_path_to_public_url("docs/src/adr/index.md"), "/adr/");

        let plans = plan_verified_duplicate_consolidation(&repo.0, &clusters, existing_redirects)
            .expect("plan verified");
        assert_eq!(plans.len(), 1, "only adr-readme should survive: {plans:?}");
        assert_eq!(plans[0].canonical_path, "docs/src/adr/index.md");
        assert_eq!(
            plans[0].redirects,
            vec![("/adr/readme/".to_string(), "/adr/".to_string(), 301u16)]
        );

        let rendered_1 = upsert_managed_redirects_section(existing_redirects, &plans);
        assert!(rendered_1.starts_with(existing_redirects));
        assert!(rendered_1.contains(MANAGED_REDIRECTS_START));
        assert!(rendered_1.contains("/adr/readme/ /adr/ 301"));
        assert!(rendered_1.contains(MANAGED_REDIRECTS_END));

        let rendered_2 = upsert_managed_redirects_section(&rendered_1, &plans);
        assert_eq!(rendered_1, rendered_2, "upsert must be byte-identical");

        let changed_1 = write_consolidated_redirects(&repo.0, &plans).expect("write 1");
        assert!(changed_1);
        let changed_2 = write_consolidated_redirects(&repo.0, &plans).expect("write 2");
        assert!(!changed_2, "second write must be idempotent");
    }

    #[test]
    fn consolidation_ranks_canon_doc_and_stubs_guards_wildcards_slugs_and_malformed_markers() {
        let repo = TempRepoGuard::new("doubt-cycle-5");

        // 1. Canonical ranking tiers: canon_doc (0,0) < .generated.md (0,1) < ssot/index (1) < current (2) < non-current real (3) < redirect stub (4)
        assert!(
            canonical_rank_detailed("docs/src/reference/cli.md", true, true, false)
                < canonical_rank_detailed(
                    "docs/src/reference/cli.generated.md",
                    false,
                    true,
                    false
                )
        );
        assert!(
            canonical_rank_detailed("docs/src/reference/cli.generated.md", false, true, false)
                < canonical_rank_detailed("docs/src/reference/cli-ssot.md", false, true, false)
        );
        assert!(
            canonical_rank_detailed(
                "docs/src/architecture/very-long-real-legacy-doc.md",
                false,
                false,
                false
            ) < canonical_rank_detailed("docs/src/r/x.md", false, false, true),
            "redirect stub must never beat or tie a real non-current doc via shorter path.len()"
        );

        // 2. Shared github-slugger normalization strips dots like `.v1.md`
        assert_eq!(
            doc_path_to_public_url("docs/src/architecture/qwen-3.7-eval.v1.md"),
            "/architecture/qwen-37-evalv1/"
        );

        // 3. Wildcard prefix cycle guard and canonical_norm in existing_froms / wildcard prefix
        let mut graph = HashMap::new();
        graph.insert("/old/*".to_string(), vec!["/new/".to_string()]);
        assert!(
            creates_redirect_cycle(&graph, "/new/", "/old/page/"),
            "/new/ -> /old/page/ must be rejected when /old/* -> /new/ exists"
        );
        let mut splat_graph = HashMap::new();
        splat_graph.insert("/book/*".to_string(), vec!["/:splat".to_string()]);
        assert!(
            creates_redirect_cycle(&splat_graph, "/guide/", "/book/guide/"),
            "/guide/ -> /book/guide/ must be rejected when /book/* -> /:splat exists"
        );

        repo.write(
            "docs/src/book/intro.md",
            "---\ntitle: \"Book Intro\"\nstatus: \"current\"\n---\n\nCanonical under /book/*.\n",
        );
        repo.write(
            "docs/src/guides/intro.md",
            "---\ntitle: \"Guide Intro\"\nstatus: \"legacy\"\n---\n\nLegacy alias.\n",
        );
        repo.write(
            "docs/src/reference/already-redirected.md",
            "---\ntitle: \"Already Redirected\"\nstatus: \"current\"\n---\n\nLive file shadowed by manual _redirects.\n",
        );
        repo.write(
            "docs/src/reference/already-redirected-old.md",
            "---\ntitle: \"Already Redirected Old\"\nstatus: \"legacy\"\n---\n\nOld copy.\n",
        );

        let wildcard_and_existing = concat!(
            "/book/* /:splat 301\n",
            "/reference/already-redirected/ /reference/other/ 301\n",
        );
        let blocked_clusters = vec![
            DuplicateCluster {
                cluster_id: "book-wildcard".into(),
                paths: vec![
                    "docs/src/book/intro.md".into(),
                    "docs/src/guides/intro.md".into(),
                ],
            },
            DuplicateCluster {
                cluster_id: "canon-already-from".into(),
                paths: vec![
                    "docs/src/reference/already-redirected.md".into(),
                    "docs/src/reference/already-redirected-old.md".into(),
                ],
            },
        ];
        let plans = plan_verified_duplicate_consolidation(
            &repo.0,
            &blocked_clusters,
            wildcard_and_existing,
        )
        .expect("valid markers");
        assert!(
            plans.is_empty(),
            "canonical_norm matching existing_froms or wildcard must be rejected: {plans:?}"
        );

        // 4. Malformed managed markers fail closed in both planner and writer
        let unclosed = format!("/a/ /b/ 301\n{MANAGED_REDIRECTS_START}\n/c/ /d/ 301\n");
        let stray_end = format!("/a/ /b/ 301\n{MANAGED_REDIRECTS_END}\n");
        for malformed in [&unclosed, &stray_end] {
            assert!(
                validate_managed_redirects_markers(malformed).is_err(),
                "validator must fail closed on malformed markers"
            );
            assert!(
                plan_verified_duplicate_consolidation(&repo.0, &[], malformed).is_err(),
                "planner must fail closed on malformed markers"
            );
            repo.write("docs-astro/public/_redirects", malformed);
            assert!(
                write_consolidated_redirects(&repo.0, &[]).is_err(),
                "writer must fail closed on malformed markers"
            );
        }
    }

    #[test]
    fn write_consolidated_redirects_enforces_cloudflare_cap_collision_guard_and_demotes_current_sources()
     {
        let repo = TempRepoGuard::new("triage-01-consolidation");

        // 1. Cloudflare <= 1,500 rule cap fails closed without modifying _redirects
        repo.write("docs-astro/public/_redirects", "/legacy/ /new/ 301\n");
        let over_cap_redirects: Vec<(String, String, u16)> = (0..MAX_CLOUDFLARE_REDIRECT_RULES)
            .map(|i| (format!("/old-{i}/"), format!("/canon-{i}/"), 301u16))
            .collect();
        let over_cap_plan = vec![ClusterConsolidationPlan {
            cluster_id: "over-cap".into(),
            canonical_path: "docs/src/reference/canon.md".into(),
            retired_paths: Vec::new(),
            redirects: over_cap_redirects,
        }];
        let cap_err = write_consolidated_redirects(&repo.0, &over_cap_plan)
            .expect_err("1,501 total rules must exceed MAX_CLOUDFLARE_REDIRECT_RULES");
        assert!(
            cap_err.contains("MAX_CLOUDFLARE_REDIRECT_RULES"),
            "unexpected cap error: {cap_err}"
        );
        assert_eq!(
            fs::read_to_string(repo.0.join("docs-astro/public/_redirects")).unwrap(),
            "/legacy/ /new/ 301\n",
            "_redirects must remain untouched on cap failure"
        );

        // 2. Target-route collisions, conflicting sources, self-loops, and cycles fail closed
        let self_loop = vec![ClusterConsolidationPlan {
            cluster_id: "self-loop".into(),
            canonical_path: "docs/src/reference/a.md".into(),
            retired_paths: Vec::new(),
            redirects: vec![("/reference/a/".into(), "/reference/a/".into(), 301)],
        }];
        assert!(write_consolidated_redirects(&repo.0, &self_loop).is_err());

        let target_chain_collision = vec![
            ClusterConsolidationPlan {
                cluster_id: "c1".into(),
                canonical_path: "docs/src/reference/b.md".into(),
                retired_paths: Vec::new(),
                redirects: vec![("/reference/a/".into(), "/reference/b/".into(), 301)],
            },
            ClusterConsolidationPlan {
                cluster_id: "c2".into(),
                canonical_path: "docs/src/reference/c.md".into(),
                retired_paths: Vec::new(),
                redirects: vec![("/reference/b/".into(), "/reference/c/".into(), 301)],
            },
        ];
        assert!(write_consolidated_redirects(&repo.0, &target_chain_collision).is_err());

        let unmanaged_target_collision = vec![ClusterConsolidationPlan {
            cluster_id: "unmanaged-target".into(),
            canonical_path: "docs/src/reference/other.md".into(),
            retired_paths: Vec::new(),
            redirects: vec![("/new/".into(), "/reference/other/".into(), 301)],
        }];
        assert!(write_consolidated_redirects(&repo.0, &unmanaged_target_collision).is_err());

        let unmanaged_source_collision = vec![ClusterConsolidationPlan {
            cluster_id: "unmanaged-source".into(),
            canonical_path: "docs/src/reference/legacy.md".into(),
            retired_paths: Vec::new(),
            redirects: vec![("/reference/x/".into(), "/legacy/".into(), 301)],
        }];
        assert!(write_consolidated_redirects(&repo.0, &unmanaged_source_collision).is_err());

        // 3. Duplicate source demotion (BOM + CRLF preserved; legacy/generated/archive untouched)
        repo.write(
            "docs/src/reference/canon.md",
            "---\ntitle: \"Canon\"\nstatus: \"current\"\n---\n\n# Canon\n",
        );
        repo.write(
            "docs/src/ref/dup-current.md",
            "\u{feff}---\r\ntitle: \"Dup Current\"\r\nstatus: \"current\"\r\n---\r\n\r\nBody\r\n",
        );
        repo.write(
            "docs/src/ref/dup-legacy.md",
            "---\ntitle: \"Dup Legacy\"\nstatus: \"legacy\"\n---\n\nBody\n",
        );
        repo.write(
            "docs/src/ref/dup-auto.generated.md",
            "---\ntitle: \"Dup Generated\"\nstatus: \"current\"\n---\n\nBody\n",
        );
        repo.write(
            "docs/src/archive/dup-archived.md",
            "---\ntitle: \"Dup Archived\"\nstatus: \"current\"\n---\n\nBody\n",
        );

        let valid_plans = vec![ClusterConsolidationPlan {
            cluster_id: "canon-cluster".into(),
            canonical_path: "docs/src/reference/canon.md".into(),
            retired_paths: vec![
                "docs/src/ref/dup-current.md".into(),
                "docs/src/ref/dup-legacy.md".into(),
                "docs/src/ref/dup-auto.generated.md".into(),
                "docs/src/archive/dup-archived.md".into(),
            ],
            redirects: vec![
                ("/ref/dup-current/".into(), "/reference/canon/".into(), 301),
                ("/ref/dup-legacy/".into(), "/reference/canon/".into(), 301),
            ],
        }];

        assert!(write_consolidated_redirects(&repo.0, &valid_plans).expect("write valid plans"));
        let demoted_current =
            fs::read_to_string(repo.0.join("docs/src/ref/dup-current.md")).unwrap();
        assert!(demoted_current.starts_with("\u{feff}---\r\n"));
        assert!(demoted_current.contains("status: \"deprecated\"\r\n"));
        assert!(
            demoted_current.contains("superseded_by: \"docs/src/reference/canon.md\"\r\n"),
            "missing superseded_by in:\n{demoted_current}"
        );
        assert!(
            !demoted_current.replace("\r\n", "").contains('\n'),
            "CRLF must be preserved"
        );

        // Already non-current, generated, and archive docs must remain untouched
        let untouched_legacy =
            fs::read_to_string(repo.0.join("docs/src/ref/dup-legacy.md")).unwrap();
        assert!(untouched_legacy.contains("status: \"legacy\""));
        assert!(!untouched_legacy.contains("superseded_by:"));
        let untouched_gen =
            fs::read_to_string(repo.0.join("docs/src/ref/dup-auto.generated.md")).unwrap();
        assert!(untouched_gen.contains("status: \"current\""));
        let untouched_archive =
            fs::read_to_string(repo.0.join("docs/src/archive/dup-archived.md")).unwrap();
        assert!(untouched_archive.contains("status: \"current\""));

        // Second write is idempotent
        assert!(!write_consolidated_redirects(&repo.0, &valid_plans).expect("second write"));

        // 4. Managed redirect route loader & doc helper
        let managed_froms = load_managed_redirect_source_routes(&repo.0);
        assert!(managed_froms.contains("/ref/dup-current/"));
        assert!(managed_froms.contains("/ref/dup-legacy/"));
        assert!(!managed_froms.contains("/legacy/"));
        assert!(is_managed_redirect_source_doc(
            &repo.0,
            "docs/src/ref/dup-current.md",
            &managed_froms
        ));
        assert!(!is_managed_redirect_source_doc(
            &repo.0,
            "docs/src/reference/canon.md",
            &managed_froms
        ));

        // 5. Unsafe traversal retired path fails closed via validate_jailed_doc_path
        let unsafe_plan = vec![ClusterConsolidationPlan {
            cluster_id: "unsafe".into(),
            canonical_path: "docs/src/reference/canon.md".into(),
            retired_paths: vec!["docs/src/../escape.md".into()],
            redirects: vec![("/ref/dup-current/".into(), "/reference/canon/".into(), 301)],
        }];
        assert!(write_consolidated_redirects(&repo.0, &unsafe_plan).is_err());
    }
}
