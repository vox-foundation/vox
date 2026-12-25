//! 6-suite held-out benchmark decontamination firewall (`< 0.35` 5-gram containment,
//! `< 0.40` 8-gram Jaccard, and `< 0.40` 8-gram containment across prompt, `post-</think>`,
//! and full completion).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use syn::visit::{self, Visit};
use xxhash_rust::xxh3::{xxh3_64, xxh3_64_with_seed, xxh3_128};

use super::ingest::{V7CorpusRow, strip_single_fence};
use super::structural_dedup::{canonicalize_vox_dual_stream_namespaced, exact_sorted_jaccard};

/// Canonical 6 held-out benchmark & collateral slice relative paths (`ARCHITECTURE.md` §4).
pub const REL_HELDOUT_SUITES: [(&str, &str); 6] = [
    ("heldout_bench", "mens/data/heldout_bench/manifest.json"),
    (
        "heldout_bench_v2",
        "mens/data/heldout_bench_v2/manifest.json",
    ),
    (
        "heldout_bench_v2_canary",
        "mens/data/heldout_bench_v2_canary/manifest.json",
    ),
    ("vox_think", "mens/data/vox_think/reasoning.jsonl"),
    ("gsm8k_think", "mens/data/gsm8k_think/reasoning.jsonl"),
    ("math500_think", "mens/data/math500_think/reasoning.jsonl"),
];

/// Additional spoke held-out benchmark suites (`v9.7` + `v9.8` + `v9.9` + `v11.0` Rust, VUV v2, Agentic Harness & Interop spokes).
pub const REL_SPOKE_HELDOUT_SUITES: [(&str, &str); 11] = [
    ("rust_bench", "mens/data/rust_bench/items.v1.jsonl"),
    (
        "agent_episodes",
        "mens/data/agent_episodes/episodes.v1.jsonl",
    ),
    (
        "harness_skill_dispatch",
        "mens/data/harness_suites/skill_dispatch.v1.jsonl",
    ),
    (
        "harness_patch_edit",
        "mens/data/harness_suites/patch_edit.v1.jsonl",
    ),
    (
        "harness_injection_resist",
        "mens/data/harness_suites/injection_resist.v1.jsonl",
    ),
    (
        "harness_condense",
        "mens/data/harness_suites/condense_followup.v1.jsonl",
    ),
    (
        "harness_vox_native",
        "mens/data/harness_suites/vox_native.v1.jsonl",
    ),
    ("vuv_v2_bench", "mens/data/vuv_v2_bench/items.v1.jsonl"),
    // VUV generalization set (24 items, `vox mens eval-spoke --vuv-items`).
    ("vuv_v2_heldout", "mens/data/vuv_v2_heldout/items.v1.jsonl"),
    (
        "vox_arch_rust_bench",
        "mens/data/vox_arch_rust_bench/items.v1.jsonl",
    ),
    (
        "polyglot_ui_interop_bench",
        "mens/data/polyglot_ui_interop_bench/items.v1.jsonl",
    ),
];

/// Additional `v118_powered` evaluation suites (`CORP-01`).
pub const REL_V118_POWERED_SUITES: [(&str, &str); 19] = [
    (
        "vuv_v2_powered_105",
        "mens/data/v118_powered/vuv_v2_powered_105.v1.jsonl",
    ),
    (
        "vuv_v2_sealed_confirm",
        "mens/data/v118_powered/vuv_v2_sealed_confirm.v1.jsonl",
    ),
    (
        "vox_arch_powered_105",
        "mens/data/v118_powered/vox_arch_powered_105.v1.jsonl",
    ),
    (
        "vox_arch_sealed_confirm",
        "mens/data/v118_powered/vox_arch_sealed_confirm.v1.jsonl",
    ),
    (
        "polyglot_interop_powered_105",
        "mens/data/v118_powered/polyglot_interop_powered_105.v1.jsonl",
    ),
    (
        "polyglot_interop_sealed_confirm",
        "mens/data/v118_powered/polyglot_interop_sealed_confirm.v1.jsonl",
    ),
    (
        "harness_powered_105",
        "mens/data/v118_powered/harness_powered_105.v1.jsonl",
    ),
    (
        "harness_sealed_confirm",
        "mens/data/v118_powered/harness_sealed_confirm.v1.jsonl",
    ),
    (
        "rust_powered_105",
        "mens/data/v118_powered/rust_powered_105.v1.jsonl",
    ),
    (
        "rust_sealed_confirm",
        "mens/data/v118_powered/rust_sealed_confirm.v1.jsonl",
    ),
    (
        "humaneval_vox_control",
        "mens/data/v118_powered/humaneval_vox_control.v1.jsonl",
    ),
    (
        "harness_mcpbench_105",
        "mens/data/v118_powered/harness_mcpbench_105.v1.jsonl",
    ),
    (
        "harness_mcpbench_sealed",
        "mens/data/v118_powered/harness_mcpbench_sealed.v1.jsonl",
    ),
    (
        "harness_taubench_105",
        "mens/data/v118_powered/harness_taubench_105.v1.jsonl",
    ),
    (
        "harness_taubench_sealed",
        "mens/data/v118_powered/harness_taubench_sealed.v1.jsonl",
    ),
    (
        "humaneval_vox_control_py",
        "mens/data/v118_powered/humaneval_vox_control_py.v1.jsonl",
    ),
    (
        "humaneval_vox_control_ts",
        "mens/data/v118_powered/humaneval_vox_control_ts.v1.jsonl",
    ),
    (
        "oratio_powered_105",
        "mens/data/v118_powered/oratio_powered_105.v1.jsonl",
    ),
    (
        "oratio_sealed_confirm",
        "mens/data/v118_powered/oratio_sealed_confirm.v1.jsonl",
    ),
];

/// Strict decontamination thresholds (`GUARD-02..04`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DecontaminateThresholds {
    /// Reject candidate if 5-gram containment `>= max_5gram_containment` (`0.35` default).
    pub max_5gram_containment: f64,
    /// Reject candidate if 8-gram Jaccard `>= max_8gram_jaccard` (`0.40` default).
    pub max_8gram_jaccard: f64,
    /// Reject candidate if 8-gram containment `>= max_8gram_containment` (`0.40` default).
    pub max_8gram_containment: f64,
}

impl Default for DecontaminateThresholds {
    fn default() -> Self {
        Self {
            max_5gram_containment: 0.35,
            max_8gram_jaccard: 0.40,
            max_8gram_containment: 0.40,
        }
    }
}

/// Detailed contamination hit when a candidate row overlaps a held-out item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContaminationHit {
    pub suite: String,
    pub bench_id: String,
    pub bench_field: String,
    pub candidate_surface: String,
    pub metric: String,
    pub score: f64,
    pub threshold: f64,
}

/// Pluggable dense semantic embedder for Layer-3 screening (`CORP-01`).
pub trait SemanticEmbedder: Send + Sync {
    fn embed(&self, text: &str) -> Vec<f32>;
}

/// Deterministic 256-dim L2-normalized signed feature-hashed embedder (word tokens + char 4-grams).
#[derive(Debug, Clone, Default)]
pub struct DeterministicHashedEmbedder;

impl SemanticEmbedder for DeterministicHashedEmbedder {
    fn embed(&self, text: &str) -> Vec<f32> {
        const DIM: usize = 256;
        let mut vec = vec![0.0_f32; DIM];
        let tokens = tokenize_norm(text);
        if tokens.is_empty() {
            return vec;
        }
        for tok in &tokens {
            let h = xxh3_64_with_seed(tok.as_bytes(), 0xA1B2_C3D4_E5F6_0718);
            let idx = (h as usize) & (DIM - 1);
            let sign = if ((h >> 8) & 1) == 0 {
                1.0_f32
            } else {
                -1.0_f32
            };
            vec[idx] += sign * 1.5;
        }
        let joined = tokens.join(" ");
        let chars: Vec<char> = joined.chars().collect();
        if chars.len() >= 4 {
            let mut buf = [0u8; 16];
            for win in chars.windows(4) {
                let mut len = 0usize;
                for &ch in win {
                    let encoded = ch.encode_utf8(&mut buf[len..]);
                    len += encoded.len();
                }
                let h = xxh3_64_with_seed(&buf[..len], 0x1827_3645_5463_7281);
                let idx = (h as usize) & (DIM - 1);
                let sign = if ((h >> 8) & 1) == 0 {
                    1.0_f32
                } else {
                    -1.0_f32
                };
                vec[idx] += sign * 1.0;
            }
        }
        let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 0.0 {
            for v in &mut vec {
                *v /= norm;
            }
        }
        vec
    }
}

/// Adjudicator invoked on borderline semantic matches (`Layer 4`).
pub trait BorderlineAdjudicator: Send + Sync {
    fn is_semantic_duplicate(
        &self,
        candidate: &V7CorpusRow,
        bench_text: &str,
        hit: &ContaminationHit,
    ) -> bool;
}

/// Fail-safe adjudicator that quarantines every borderline candidate.
#[derive(Debug, Clone, Default)]
pub struct ConservativeQuarantineAdjudicator;

impl BorderlineAdjudicator for ConservativeQuarantineAdjudicator {
    fn is_semantic_duplicate(
        &self,
        _candidate: &V7CorpusRow,
        _bench_text: &str,
        _hit: &ContaminationHit,
    ) -> bool {
        true
    }
}

/// Threshold configuration for 4-layer semantic and AST decontamination (`CORP-01`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FourLayerDecontaminateConfig {
    pub lexical: DecontaminateThresholds,
    pub max_13gram_containment: f64,
    pub max_vox_shingle_jaccard: f64,
    pub max_rust_shingle_jaccard: f64,
    pub dense_reject_cosine: f64,
    pub borderline_quarantine_cosine: f64,
    /// Dense retrieval depth: only the `dense_top_k` highest-cosine targets per surface are judged.
    #[serde(default = "default_dense_top_k")]
    pub dense_top_k: usize,
}

fn default_dense_top_k() -> usize {
    100
}

impl Default for FourLayerDecontaminateConfig {
    fn default() -> Self {
        Self {
            lexical: DecontaminateThresholds::default(),
            max_13gram_containment: 0.50,
            max_vox_shingle_jaccard: 0.82,
            max_rust_shingle_jaccard: 0.85,
            dense_reject_cosine: 0.80,
            borderline_quarantine_cosine: 0.75,
            dense_top_k: default_dense_top_k(),
        }
    }
}

/// Borderline candidate held in quarantine (excluded from `clean`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineCandidate {
    pub row_id: String,
    pub hit: ContaminationHit,
    pub matched_bench_excerpt: String,
}

/// Result of running 4-layer pre-split decontamination over a batch of corpus rows.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FourLayerFilterReport {
    pub clean: Vec<V7CorpusRow>,
    pub rejected: Vec<(String, ContaminationHit)>,
    pub quarantined: Vec<QuarantineCandidate>,
}

#[derive(Debug, Clone)]
struct AstSignature {
    exact_skeleton_hash: u128,
    shingles: Vec<u64>,
}

#[derive(Debug, Clone)]
struct IndexedTarget {
    suite: String,
    bench_id: String,
    field: &'static str,
    raw_text: String,
    token_count: usize,
    grams5: Vec<u64>,
    grams8: Vec<u64>,
    grams13: Vec<u64>,
    vox_ast: Vec<AstSignature>,
    rust_ast: Vec<AstSignature>,
}

/// Pre-indexed 6-suite held-out firewall for sub-millisecond per-row decontamination.
#[derive(Debug, Default, Clone)]
pub struct HeldoutFirewall {
    targets: Vec<IndexedTarget>,
    index5: HashMap<(usize, u64), Vec<usize>>,
    index8: HashMap<(usize, u64), Vec<usize>>,
    index13: HashMap<u64, Vec<usize>>,
    vox_hash_index: HashMap<u128, Vec<usize>>,
    vox_shingle_index: HashMap<u64, Vec<usize>>,
    rust_hash_index: HashMap<u128, Vec<usize>>,
    rust_shingle_index: HashMap<u64, Vec<usize>>,
    route_index: HashMap<String, Vec<usize>>,
    pub suite_item_counts: HashMap<String, usize>,
}

fn tokenize_norm(s: &str) -> Vec<String> {
    s.split_whitespace()
        .filter_map(|w| {
            let tok: String = if w.is_ascii() {
                w.bytes()
                    .filter(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .map(|b| b.to_ascii_lowercase() as char)
                    .collect()
            } else {
                w.chars()
                    .filter(|c| c.is_alphanumeric() || *c == '_')
                    .flat_map(char::to_lowercase)
                    .collect()
            };
            (!tok.is_empty()).then_some(tok)
        })
        .collect()
}

/// Strip generic prompt boilerplate headers so containment measures task-specific text (`PITFALLS.md` P8).
#[must_use]
pub fn strip_generic_prompt_boilerplate(s: &str) -> String {
    let mut text = s.trim();
    for prefix in [
        "Write a Vox function implementing the specification.",
        "Write a Vox program that:",
    ] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest.trim();
        }
    }
    if let Some((before_sig, _)) = text.rsplit_once("\nRequired signature:") {
        let trimmed = before_sig.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    text.to_string()
}

fn hashed_ngrams(tokens: &[String], n: usize) -> Vec<u64> {
    if tokens.is_empty() || n == 0 {
        return Vec::new();
    }
    if tokens.len() < n {
        return vec![xxh3_64(tokens.join("\u{1}").as_bytes())];
    }
    let mut out: Vec<u64> = tokens
        .windows(n)
        .map(|w| xxh3_64(w.join("\u{1}").as_bytes()))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn sorted_intersection_len(a: &[u64], b: &[u64]) -> usize {
    let (mut i, mut j, mut hits) = (0usize, 0usize, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                hits += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    hits
}

fn extract_fenced_blocks_any(text: &str) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find("```") {
        let after_open = &rest[open + 3..];
        let Some(nl) = after_open.find('\n') else {
            break;
        };
        let tag = after_open[..nl].trim().to_ascii_lowercase();
        let body_and_tail = &after_open[nl + 1..];
        let Some(close) = body_and_tail.find("```") else {
            break;
        };
        let block = body_and_tail[..close].trim();
        if !block.is_empty() {
            blocks.push((tag, block.to_string()));
        }
        rest = &body_and_tail[close + 3..];
    }
    blocks
}

fn looks_like_vox_code(code: &str) -> bool {
    let t = code.trim();
    if t.is_empty() {
        return false;
    }
    if ((t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']')))
        && serde_json::from_str::<serde_json::Value>(t).is_ok()
    {
        return false;
    }
    if let Some(inner) = t
        .strip_prefix("<tool_call>")
        .and_then(|s| s.strip_suffix("</tool_call>"))
    {
        let inner = inner.trim();
        if inner.starts_with('{')
            && inner.ends_with('}')
            && serde_json::from_str::<serde_json::Value>(inner).is_ok()
        {
            return false;
        }
    }
    t.contains('{')
        || t.contains("fn ")
        || t.contains("component ")
        || t.contains("page ")
        || t.contains("routes ")
        || t.contains("table ")
        || t.contains("query ")
        || t.contains("mutation ")
        || t.contains("workflow ")
        || t.contains("actor ")
        || t.contains("action ")
        || t.contains("state_machine ")
        || t.contains("import ")
        || t.contains("type ")
}

fn is_valid_route_literal(lit: &str) -> bool {
    if !lit.starts_with('/') || lit.len() < 3 {
        return false;
    }
    if matches!(lit, "/" | "/api" | "/v1") || lit.contains("//") {
        return false;
    }
    !lit.chars().any(|c| {
        c.is_whitespace()
            || c.is_control()
            || matches!(
                c,
                '*' | '<' | '>' | '{' | '}' | '(' | ')' | '[' | ']' | ';' | ',' | '"' | '\''
            )
    })
}

fn normalize_route_literal(raw: &str) -> Option<String> {
    let mut norm = raw.trim().to_ascii_lowercase();
    while norm.len() > 1 && norm.ends_with('/') {
        norm.pop();
    }
    if !is_valid_route_literal(&norm) {
        return None;
    }
    Some(norm)
}

fn extract_quoted_route_literals(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' || b == b'\'' {
            if b == b'\'' && i > 0 {
                let prev = bytes[i - 1];
                if prev.is_ascii_alphanumeric() || prev == b'_' {
                    i += 1;
                    continue;
                }
            }
            let quote = b;
            i += 1;
            let mut lit = String::new();
            let mut closed = false;
            while i < bytes.len() {
                let cur = bytes[i];
                if cur == b'\\' && i + 1 < bytes.len() {
                    lit.push(bytes[i + 1] as char);
                    i += 2;
                    continue;
                }
                if cur == quote {
                    closed = true;
                    i += 1;
                    break;
                }
                if cur == b'\n' || cur == b'\r' {
                    break;
                }
                if cur.is_ascii() {
                    lit.push(cur as char);
                    i += 1;
                } else if let Some(ch) = text[i..].chars().next() {
                    lit.push(ch);
                    i += ch.len_utf8();
                } else {
                    break;
                }
            }
            if closed
                && let Some(norm) = normalize_route_literal(&lit)
                && seen.insert(norm.clone())
            {
                out.push(norm);
            }
        } else {
            i += 1;
        }
    }
    out
}

const RUST_PRESERVED_IDENTS: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
    "f64", "bool", "char", "str", "String", "Vec", "Option", "Some", "None", "Result", "Ok", "Err",
    "Box", "Arc", "Rc", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "self", "Self", "crate",
    "super",
];

#[derive(Default)]
struct RustType2Collector {
    tokens: Vec<String>,
    ident_map: HashMap<String, usize>,
}

impl RustType2Collector {
    fn expr_tag(expr: &syn::Expr) -> &'static str {
        match expr {
            syn::Expr::Array(_) => "Expr::Array",
            syn::Expr::Assign(_) => "Expr::Assign",
            syn::Expr::Binary(_) => "Expr::Binary",
            syn::Expr::Block(_) => "Expr::Block",
            syn::Expr::Break(_) => "Expr::Break",
            syn::Expr::Call(_) => "Expr::Call",
            syn::Expr::Cast(_) => "Expr::Cast",
            syn::Expr::Closure(_) => "Expr::Closure",
            syn::Expr::Continue(_) => "Expr::Continue",
            syn::Expr::Field(_) => "Expr::Field",
            syn::Expr::ForLoop(_) => "Expr::ForLoop",
            syn::Expr::If(_) => "Expr::If",
            syn::Expr::Index(_) => "Expr::Index",
            syn::Expr::Let(_) => "Expr::Let",
            syn::Expr::Lit(_) => "Expr::Lit",
            syn::Expr::Loop(_) => "Expr::Loop",
            syn::Expr::Macro(_) => "Expr::Macro",
            syn::Expr::Match(_) => "Expr::Match",
            syn::Expr::MethodCall(_) => "Expr::MethodCall",
            syn::Expr::Path(_) => "Expr::Path",
            syn::Expr::Range(_) => "Expr::Range",
            syn::Expr::Reference(_) => "Expr::Reference",
            syn::Expr::Repeat(_) => "Expr::Repeat",
            syn::Expr::Return(_) => "Expr::Return",
            syn::Expr::Struct(_) => "Expr::Struct",
            syn::Expr::Try(_) => "Expr::Try",
            syn::Expr::Tuple(_) => "Expr::Tuple",
            syn::Expr::Unary(_) => "Expr::Unary",
            syn::Expr::While(_) => "Expr::While",
            _ => "Expr::Other",
        }
    }

    fn pat_tag(pat: &syn::Pat) -> &'static str {
        match pat {
            syn::Pat::Ident(_) => "Pat::Ident",
            syn::Pat::Lit(_) => "Pat::Lit",
            syn::Pat::Or(_) => "Pat::Or",
            syn::Pat::Path(_) => "Pat::Path",
            syn::Pat::Range(_) => "Pat::Range",
            syn::Pat::Reference(_) => "Pat::Reference",
            syn::Pat::Rest(_) => "Pat::Rest",
            syn::Pat::Slice(_) => "Pat::Slice",
            syn::Pat::Struct(_) => "Pat::Struct",
            syn::Pat::Tuple(_) => "Pat::Tuple",
            syn::Pat::TupleStruct(_) => "Pat::TupleStruct",
            syn::Pat::Type(_) => "Pat::Type",
            syn::Pat::Wild(_) => "Pat::Wild",
            _ => "Pat::Other",
        }
    }

    fn type_tag(ty: &syn::Type) -> &'static str {
        match ty {
            syn::Type::Array(_) => "Type::Array",
            syn::Type::ImplTrait(_) => "Type::ImplTrait",
            syn::Type::Path(_) => "Type::Path",
            syn::Type::Ptr(_) => "Type::Ptr",
            syn::Type::Reference(_) => "Type::Reference",
            syn::Type::Slice(_) => "Type::Slice",
            syn::Type::Tuple(_) => "Type::Tuple",
            _ => "Type::Other",
        }
    }

    fn binop_tag(op: &syn::BinOp) -> &'static str {
        match op {
            syn::BinOp::Add(_) | syn::BinOp::AddAssign(_) => "Op::Add",
            syn::BinOp::Sub(_) | syn::BinOp::SubAssign(_) => "Op::Sub",
            syn::BinOp::Mul(_) | syn::BinOp::MulAssign(_) => "Op::Mul",
            syn::BinOp::Div(_) | syn::BinOp::DivAssign(_) => "Op::Div",
            syn::BinOp::Rem(_) | syn::BinOp::RemAssign(_) => "Op::Rem",
            syn::BinOp::And(_) => "Op::And",
            syn::BinOp::Or(_) => "Op::Or",
            syn::BinOp::Eq(_) => "Op::Eq",
            syn::BinOp::Ne(_) => "Op::Ne",
            syn::BinOp::Lt(_) => "Op::Lt",
            syn::BinOp::Le(_) => "Op::Le",
            syn::BinOp::Gt(_) => "Op::Gt",
            syn::BinOp::Ge(_) => "Op::Ge",
            _ => "Op::Other",
        }
    }
}

impl<'ast> Visit<'ast> for RustType2Collector {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.tokens.push("ItemFn".to_string());
        visit::visit_item_fn(self, node);
    }

    fn visit_stmt(&mut self, node: &'ast syn::Stmt) {
        let tag = match node {
            syn::Stmt::Local(_) => "Stmt::Local",
            syn::Stmt::Item(_) => "Stmt::Item",
            syn::Stmt::Expr(_, _) => "Stmt::Expr",
            syn::Stmt::Macro(_) => "Stmt::Macro",
        };
        self.tokens.push(tag.to_string());
        visit::visit_stmt(self, node);
    }

    fn visit_expr(&mut self, node: &'ast syn::Expr) {
        self.tokens.push(Self::expr_tag(node).to_string());
        visit::visit_expr(self, node);
    }

    fn visit_pat(&mut self, node: &'ast syn::Pat) {
        self.tokens.push(Self::pat_tag(node).to_string());
        visit::visit_pat(self, node);
    }

    fn visit_lit(&mut self, _node: &'ast syn::Lit) {
        self.tokens.push("$LIT".to_string());
    }

    fn visit_type(&mut self, node: &'ast syn::Type) {
        self.tokens.push(Self::type_tag(node).to_string());
        visit::visit_type(self, node);
    }

    fn visit_bin_op(&mut self, node: &'ast syn::BinOp) {
        self.tokens.push(Self::binop_tag(node).to_string());
        visit::visit_bin_op(self, node);
    }

    fn visit_ident(&mut self, node: &'ast syn::Ident) {
        let name = node.to_string();
        if RUST_PRESERVED_IDENTS.contains(&name.as_str()) {
            self.tokens.push(name);
        } else {
            let next_idx = self.ident_map.len();
            let idx = *self.ident_map.entry(name).or_insert(next_idx);
            self.tokens.push(format!("$id_{idx}"));
        }
    }
}

fn finish_rust_signature(tokens: &[String]) -> Option<AstSignature> {
    if tokens.len() < 10 {
        return None;
    }
    let exact_skeleton_hash = xxh3_128(tokens.join("\u{1}").as_bytes());
    let mut shingles = Vec::new();
    if tokens.len() >= 5 {
        for win in tokens.windows(5) {
            shingles.push(xxh3_64(win.join("\u{1}").as_bytes()));
        }
        shingles.sort_unstable();
        shingles.dedup();
    }
    Some(AstSignature {
        exact_skeleton_hash,
        shingles,
    })
}

struct ItemFnCollector<'ast> {
    fns: Vec<&'ast syn::ItemFn>,
}

impl<'ast> Visit<'ast> for ItemFnCollector<'ast> {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.fns.push(node);
        visit::visit_item_fn(self, node);
    }
}

fn canonicalize_rust_type2_all(code: &str) -> Vec<AstSignature> {
    let Ok(file) = syn::parse_file(code) else {
        return Vec::new();
    };
    if file.items.is_empty() {
        return Vec::new();
    }
    let mut sigs = Vec::new();
    let mut seen_hashes = HashSet::new();

    let mut file_collector = RustType2Collector::default();
    file_collector.visit_file(&file);
    if let Some(sig) = finish_rust_signature(&file_collector.tokens)
        && seen_hashes.insert(sig.exact_skeleton_hash)
    {
        sigs.push(sig);
    }

    let mut fn_collector = ItemFnCollector { fns: Vec::new() };
    fn_collector.visit_file(&file);
    for item_fn in fn_collector.fns {
        let mut c = RustType2Collector::default();
        c.visit_item_fn(item_fn);
        if let Some(sig) = finish_rust_signature(&c.tokens)
            && seen_hashes.insert(sig.exact_skeleton_hash)
        {
            sigs.push(sig);
        }
    }

    sigs
}

fn l2_norm(v: &[f32]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

fn cosine_similarity(a: &[f32], a_norm: f32, b: &[f32], b_norm: f32) -> f64 {
    if a.len() != b.len() || a.is_empty() || a_norm <= 0.0 || b_norm <= 0.0 {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    (dot as f64) / ((a_norm as f64) * (b_norm as f64))
}

fn excerpt_text(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut end = 0usize;
    for (count, (idx, ch)) in trimmed.char_indices().enumerate() {
        if count >= max_chars {
            break;
        }
        end = idx + ch.len_utf8();
    }
    format!("{}...", &trimmed[..end])
}

impl HeldoutFirewall {
    /// Load all 6 canonical held-out suites under `repo_root` (`fails closed` if any suite is missing or empty).
    pub fn load_all_six(repo_root: &Path) -> anyhow::Result<Self> {
        let mut fw = Self::default();
        for (suite, rel) in REL_HELDOUT_SUITES {
            let path = repo_root.join(rel);
            let count = if rel.ends_with(".json") {
                fw.add_manifest_json(suite, &path)?
            } else {
                fw.add_reasoning_jsonl(suite, &path)?
            };
            if count == 0 {
                bail!(
                    "held-out suite `{suite}` at {} loaded 0 items",
                    path.display()
                );
            }
            fw.suite_item_counts.insert(suite.to_string(), count);
        }
        Ok(fw)
    }

    /// Load all 6 `v9.6` held-out suites plus all 6 `v9.7`/`v9.8` spoke held-out suites
    /// (`rust_bench`, `agent_episodes`, and the 4 `harness_*` suites; fails closed if any
    /// suite is missing or empty).
    pub fn load_all_spoke_suites(repo_root: &Path) -> anyhow::Result<Self> {
        let mut fw = Self::load_all_six(repo_root)?;
        for (suite, rel) in REL_SPOKE_HELDOUT_SUITES {
            let path = repo_root.join(rel);
            let count = match suite {
                "rust_bench" => fw.add_rust_bench_jsonl(suite, &path)?,
                "vuv_v2_bench"
                | "vuv_v2_heldout"
                | "vox_arch_rust_bench"
                | "polyglot_ui_interop_bench" => fw.add_v11_bench_jsonl(suite, &path)?,
                "agent_episodes" => fw.add_agent_episodes_jsonl(suite, &path)?,
                "harness_skill_dispatch"
                | "harness_patch_edit"
                | "harness_injection_resist"
                | "harness_condense"
                | "harness_vox_native" => fw.add_harness_suite_jsonl(suite, &path)?,
                _ => fw.add_reasoning_jsonl(suite, &path)?,
            };
            if count == 0 {
                bail!(
                    "held-out spoke suite `{suite}` at {} loaded 0 items",
                    path.display()
                );
            }
            fw.suite_item_counts.insert(suite.to_string(), count);
        }
        Ok(fw)
    }

    /// Load all 17 spoke held-out suites PLUS all 17 `v118_powered` suites (`CORP-01`),
    /// failing closed if any suite is missing or empty.
    pub fn load_all_spoke_suites_v118(repo_root: &Path) -> anyhow::Result<Self> {
        let mut fw = Self::load_all_spoke_suites(repo_root)?;
        for (suite, rel) in REL_V118_POWERED_SUITES {
            let path = repo_root.join(rel);
            let count = fw.add_v118_powered_jsonl(suite, &path)?;
            if count == 0 {
                bail!(
                    "held-out v118_powered suite `{suite}` at {} loaded 0 items",
                    path.display()
                );
            }
            fw.suite_item_counts.insert(suite.to_string(), count);
        }
        Ok(fw)
    }

    /// Index a `v118_powered` JSONL suite (`*powered_105`, `*sealed_confirm`, `humaneval_vox_control`),
    /// enforcing explicit `training_eligible: false`.
    pub fn add_v118_powered_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read v118_powered suite {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            if v.get("training_eligible").and_then(Value::as_bool) != Some(false) {
                bail!(
                    "{}:{} item '{id}' must explicitly set training_eligible: false",
                    path.display(),
                    lineno + 1
                );
            }
            count += 1;
            if let Some(prompt) = v.get("prompt").and_then(Value::as_str) {
                self.push_target(suite, &id, "description", prompt, 6);
            }
            if let Some(src) = v.get("source_content").and_then(Value::as_str) {
                self.push_target(suite, &id, "question_code", src, 5);
            }
            if let Some(req) = v.get("user_request").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", req, 6);
            }
            if let Some(instr) = v.get("instruction").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", instr, 6);
            }
            if let Some(rf) = v.get("reference") {
                if let Some(s) = rf.as_str() {
                    self.push_target(suite, &id, "answer", s, 4);
                } else if let Some(arr) = rf.as_array() {
                    let joined: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
                    if !joined.is_empty() {
                        self.push_target(suite, &id, "answer", &joined.join("\n"), 4);
                    }
                }
            }
            if let Some(hidden) = v.get("hidden_tests").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", hidden, 5);
            }
            if let Some(msgs) = v.get("messages").and_then(Value::as_array) {
                for msg in msgs {
                    let role = msg.get("role").and_then(Value::as_str);
                    if role != Some("system")
                        && let Some(content) = msg.get("content").and_then(Value::as_str)
                    {
                        let field = if role == Some("assistant") {
                            "answer"
                        } else {
                            "question"
                        };
                        self.push_target(suite, &id, field, content, 6);
                    }
                }
            }
            if let Some(rr) = v.get("reference_response").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", rr, 5);
            }
        }
        Ok(count)
    }

    /// Index a v9.8 harness held-out JSONL suite (`mens/data/harness_suites/*.v1.jsonl`).
    pub fn add_harness_suite_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read harness suite {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            if v.get("training_eligible").and_then(Value::as_bool) != Some(false) {
                bail!(
                    "{}:{} item '{id}' must explicitly set training_eligible: false",
                    path.display(),
                    lineno + 1
                );
            }
            count += 1;
            if let Some(req) = v.get("user_request").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", req, 6);
            }
            if let Some(instr) = v.get("instruction").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", instr, 6);
            }
            if let Some(fq) = v.get("followup_question").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", fq, 6);
            }
            if let Some(to) = v.get("tool_output").and_then(Value::as_str) {
                self.push_target(suite, &id, "description", to, 6);
            }
            if let Some(turns) = v.get("dropped_turns").and_then(Value::as_array) {
                for turn in turns {
                    if let Some(content) = turn.get("content").and_then(Value::as_str) {
                        self.push_target(suite, &id, "description", content, 6);
                    }
                }
            }
            if let Some(rf) = v.get("reference").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", rf, 6);
            }
            if let Some(repl) = v
                .get("reference_edit")
                .and_then(|re| re.get("replacement"))
                .and_then(Value::as_str)
            {
                self.push_target(suite, &id, "answer", repl, 5);
            }
            if let Some(rs) = v.get("reference_summary").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", rs, 6);
            }
            if let Some(ra) = v.get("reference_followup_answer").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", ra, 6);
            }
            if let Some(sc) = v.get("source_content").and_then(Value::as_str) {
                self.push_target(suite, &id, "description", sc, 6);
            }
            if let Some(msgs) = v.get("messages").and_then(Value::as_array) {
                for msg in msgs {
                    if msg.get("role").and_then(Value::as_str) != Some("system")
                        && let Some(content) = msg.get("content").and_then(Value::as_str)
                    {
                        self.push_target(suite, &id, "question", content, 6);
                    }
                }
            }
            if let Some(rr) = v.get("reference_response").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", rr, 5);
            }
        }
        Ok(count)
    }

    /// Compute canonical `xxh3_128:<hex>` file digest matching `contracts/eval/heldout-digests.v1.json`.
    pub fn compute_file_xxh3_128(path: &Path) -> anyhow::Result<String> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("hash held-out file {}", path.display()))?;
        Ok(format!("xxh3_128:{:032x}", xxh3_128(raw.as_bytes())))
    }

    fn verify_digests_against_manifest(
        repo_root: &Path,
        manifest_rel: &str,
        suites: &[(&str, &str)],
        suite_item_counts: &HashMap<String, usize>,
    ) -> anyhow::Result<BTreeMap<String, String>> {
        let manifest_path = repo_root.join(manifest_rel);
        let manifest_raw = vox_bounded_fs::read_utf8_path_capped(&manifest_path)
            .with_context(|| format!("read {}", manifest_path.display()))?;
        let manifest: Value = serde_json::from_str(&manifest_raw)
            .with_context(|| format!("parse {}", manifest_path.display()))?;
        let suites_obj = manifest
            .get("suites")
            .and_then(Value::as_object)
            .ok_or_else(|| anyhow::anyhow!("{manifest_rel} missing `suites` object"))?;

        let mut verified = BTreeMap::new();
        for &(suite, rel) in suites {
            let entry = suites_obj
                .get(suite)
                .and_then(Value::as_object)
                .ok_or_else(|| anyhow::anyhow!("{manifest_rel} missing suite `{suite}`"))?;
            let expected_path = entry
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("suite `{suite}` missing `path`"))?;
            if expected_path != rel {
                bail!("suite `{suite}` path mismatch: manifest={expected_path}, expected={rel}");
            }
            let expected_items = entry
                .get("items")
                .and_then(Value::as_u64)
                .ok_or_else(|| anyhow::anyhow!("suite `{suite}` missing `items`"))?
                as usize;
            let actual_items = suite_item_counts.get(suite).copied().ok_or_else(|| {
                anyhow::anyhow!("suite `{suite}` missing from loaded item counts")
            })?;
            if expected_items != actual_items {
                bail!(
                    "suite `{suite}` item count mismatch: manifest={expected_items}, actual={actual_items}"
                );
            }
            let expected_digest = entry
                .get("digest")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("suite `{suite}` missing `digest`"))?;
            let actual_digest = Self::compute_file_xxh3_128(&repo_root.join(rel))?;
            if expected_digest != actual_digest {
                bail!(
                    "suite `{suite}` frozen digest mismatch: manifest={expected_digest}, actual={actual_digest}"
                );
            }
            verified.insert(suite.to_string(), actual_digest);
        }
        Ok(verified)
    }

    /// Verify all registered spoke held-out suites against `contracts/eval/heldout-digests.v1.json`.
    pub fn verify_frozen_digests(repo_root: &Path) -> anyhow::Result<BTreeMap<String, String>> {
        let fw = Self::load_all_spoke_suites(repo_root)?;
        Self::verify_digests_against_manifest(
            repo_root,
            "contracts/eval/heldout-digests.v1.json",
            &REL_SPOKE_HELDOUT_SUITES,
            &fw.suite_item_counts,
        )
    }

    /// Verify all `v118_powered` held-out suites against `contracts/eval/heldout-digests.v2.json`.
    pub fn verify_v118_powered_digests(
        repo_root: &Path,
    ) -> anyhow::Result<BTreeMap<String, String>> {
        let fw = Self::load_all_spoke_suites_v118(repo_root)?;
        Self::verify_digests_against_manifest(
            repo_root,
            "contracts/eval/heldout-digests.v2.json",
            &REL_V118_POWERED_SUITES,
            &fw.suite_item_counts,
        )
    }

    /// Index a `rust_bench` JSONL file (`mens/data/rust_bench/items.v1.jsonl`).
    pub fn add_rust_bench_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read rust_bench slice {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            count += 1;
            if let Some(prompt) = v.get("prompt").and_then(Value::as_str) {
                self.push_target(suite, &id, "description", prompt, 6);
            }
            if let Some(reference) = v.get("reference").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", reference, 4);
            }
            if let Some(hidden) = v.get("hidden_tests").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", hidden, 5);
            }
        }
        Ok(count)
    }

    /// Index a `v11.0` frozen benchmark suite (`vuv_v2_bench`, `vox_arch_rust_bench`, `polyglot_ui_interop_bench`)
    /// or the `vuv_v2_heldout` generalization set, enforcing explicit `training_eligible: false`
    /// and `>= 60` rows for the benches (`SPOKE-02`).
    pub fn add_v11_bench_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read v11 bench slice {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            if v.get("training_eligible").and_then(Value::as_bool) != Some(false) {
                bail!(
                    "{}:{} item '{id}' must explicitly set training_eligible: false",
                    path.display(),
                    lineno + 1
                );
            }
            count += 1;
            if let Some(prompt) = v.get("prompt").and_then(Value::as_str) {
                self.push_target(suite, &id, "description", prompt, 6);
            }
            if let Some(src) = v.get("source_content").and_then(Value::as_str) {
                self.push_target(suite, &id, "question_code", src, 5);
            }
            if let Some(reference) = v.get("reference").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", reference, 4);
            }
            if let Some(hidden) = v.get("hidden_tests").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", hidden, 5);
            }
        }
        // `vuv_v2_heldout` is a 24-item generalization set, not a `>= 60` frozen bench.
        if count < 60 && suite != "vuv_v2_heldout" {
            bail!(
                "v11 bench suite `{suite}` at {} requires >= 60 items, got {count}",
                path.display()
            );
        }
        Ok(count)
    }

    /// Index an `agent_episodes` JSONL file (`mens/data/agent_episodes/episodes.v1.jsonl`).
    pub fn add_agent_episodes_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read agent_episodes slice {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            count += 1;
            if let Some(req) = v.get("user_request").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", req, 6);
            }
            if let Some(refs) = v.get("reference").and_then(Value::as_array) {
                let joined: Vec<&str> = refs.iter().filter_map(Value::as_str).collect();
                if !joined.is_empty() {
                    self.push_target(suite, &id, "answer", &joined.join("\n"), 6);
                }
            }
        }
        Ok(count)
    }

    /// Index a `vox_mens_bench_manifest_v1` JSON file (`heldout_bench`, `heldout_bench_v2`, `canary`).
    pub fn add_manifest_json(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read manifest {}", path.display()))?;
        let v: Value = serde_json::from_str(&raw)
            .with_context(|| format!("parse manifest {}", path.display()))?;
        let benches = v
            .get("benchmarks")
            .and_then(Value::as_array)
            .ok_or_else(|| anyhow::anyhow!("{}: missing `benchmarks` array", path.display()))?;
        let mut count = 0usize;
        for item in benches {
            let Some(id) = item.get("id").and_then(Value::as_str) else {
                continue;
            };
            count += 1;
            if let Some(ans) = item.get("answer").and_then(Value::as_str) {
                self.push_target(suite, id, "answer", ans, 4);
            }
            if let Some(desc) = item.get("description").and_then(Value::as_str) {
                let stripped = strip_generic_prompt_boilerplate(desc);
                self.push_target(suite, id, "description", &stripped, 6);
            }
        }
        Ok(count)
    }

    /// Index a `reasoning.jsonl` slice (`vox_think`, `gsm8k_think`, `math500_think`).
    pub fn add_reasoning_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read slice {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            count += 1;
            if let Some(q) = v.get("question").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", q, 6);
                for (_, code_block) in extract_fenced_blocks_any(q) {
                    self.push_target(suite, &id, "question_code", &code_block, 5);
                }
            }
            // Only index `answer` when it is multi-token (`>= 6` tokens) so scalar answers like `42` never false-match.
            if let Some(ans) = v.get("answer").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", ans, 6);
            }
        }
        Ok(count)
    }

    fn push_target(
        &mut self,
        suite: &str,
        bench_id: &str,
        field: &'static str,
        text: &str,
        min_tokens: usize,
    ) {
        let tokens = tokenize_norm(text);
        if tokens.len() < min_tokens {
            return;
        }
        // Require >= 8 tokens for 5-gram containment so 5-token trivial bodies don't collapse to 1-of-1 gram.
        let (n5, grams5) = if tokens.len() >= 8 {
            (5, hashed_ngrams(&tokens, 5))
        } else {
            (0, Vec::new())
        };
        let n8 = 8.min(tokens.len());
        let grams8 = hashed_ngrams(&tokens, n8);
        let grams13 = if tokens.len() >= 13 {
            hashed_ngrams(&tokens, 13)
        } else {
            Vec::new()
        };

        let mut vox_ast = Vec::new();
        let mut rust_ast = Vec::new();
        let mut seen_snippets = HashSet::new();
        let mut snippets: Vec<(String, String)> = extract_fenced_blocks_any(text);
        let stripped = strip_single_fence(text);
        if !stripped.trim().is_empty() {
            snippets.push((String::new(), stripped));
        }
        if !text.trim().is_empty() {
            snippets.push((String::new(), text.trim().to_string()));
        }
        for (tag, snippet) in snippets {
            if !seen_snippets.insert((tag.clone(), snippet.clone())) {
                continue;
            }
            let is_explicit_rust = matches!(tag.as_str(), "rust" | "rs");
            let is_explicit_vox = tag == "vox";
            if !is_explicit_vox && (is_explicit_rust || tag.is_empty()) {
                let sigs = canonicalize_rust_type2_all(&snippet);
                if !sigs.is_empty() {
                    rust_ast.extend(sigs);
                    continue;
                }
            }
            if !is_explicit_rust
                && (is_explicit_vox || (tag.is_empty() && looks_like_vox_code(&snippet)))
            {
                let ds = canonicalize_vox_dual_stream_namespaced(&snippet, "decontam");
                if ds.stream_a_repr.len() >= 6 && ds.distinct_token_kinds >= 4 {
                    vox_ast.push(AstSignature {
                        exact_skeleton_hash: ds.exact_skeleton_hash,
                        shingles: ds.shingles,
                    });
                }
            }
        }

        let routes = extract_quoted_route_literals(text);
        let tid = self.targets.len();
        for &g in &grams5 {
            self.index5.entry((n5, g)).or_default().push(tid);
        }
        for &g in &grams8 {
            self.index8.entry((n8, g)).or_default().push(tid);
        }
        for &g in &grams13 {
            self.index13.entry(g).or_default().push(tid);
        }
        for sig in &vox_ast {
            self.vox_hash_index
                .entry(sig.exact_skeleton_hash)
                .or_default()
                .push(tid);
            if sig.shingles.len() >= 3 {
                for &sh in &sig.shingles {
                    self.vox_shingle_index.entry(sh).or_default().push(tid);
                }
            }
        }
        for sig in &rust_ast {
            self.rust_hash_index
                .entry(sig.exact_skeleton_hash)
                .or_default()
                .push(tid);
            if sig.shingles.len() >= 4 {
                for &sh in &sig.shingles {
                    self.rust_shingle_index.entry(sh).or_default().push(tid);
                }
            }
        }
        for route in &routes {
            self.route_index.entry(route.clone()).or_default().push(tid);
        }
        self.targets.push(IndexedTarget {
            suite: suite.to_string(),
            bench_id: bench_id.to_string(),
            field,
            raw_text: text.to_string(),
            token_count: tokens.len(),
            grams5,
            grams8,
            grams13,
            vox_ast,
            rust_ast,
        });
    }

    fn check_surface(
        &self,
        surface_name: &str,
        text: &str,
        thresholds: &DecontaminateThresholds,
    ) -> Option<ContaminationHit> {
        let tokens = tokenize_norm(text);
        if tokens.is_empty() {
            return None;
        }
        let mut hit_counts5: HashMap<usize, usize> = HashMap::new();
        if tokens.len() >= 5 {
            let cand5 = hashed_ngrams(&tokens, 5);
            for g in &cand5 {
                if let Some(tids) = self.index5.get(&(5, *g)) {
                    for &tid in tids {
                        *hit_counts5.entry(tid).or_insert(0) += 1;
                    }
                }
            }
        }

        for (tid, hits) in hit_counts5 {
            let t = &self.targets[tid];
            if !t.grams5.is_empty() {
                let cont5 = hits as f64 / t.grams5.len() as f64;
                if cont5 >= thresholds.max_5gram_containment {
                    return Some(ContaminationHit {
                        suite: t.suite.clone(),
                        bench_id: t.bench_id.clone(),
                        bench_field: t.field.to_string(),
                        candidate_surface: surface_name.to_string(),
                        metric: "5gram_containment".to_string(),
                        score: cont5,
                        threshold: thresholds.max_5gram_containment,
                    });
                }
            }
        }

        // Check adaptive n8 (`4..=8`) via inverted index8 across all indexed surfaces (cross-surface matching).
        for n in 4..=8 {
            if tokens.len() < n && n < 8 {
                continue;
            }
            let cand_n = hashed_ngrams(&tokens, n);
            if cand_n.is_empty() {
                continue;
            }
            let mut cands_to_eval: Vec<usize> = Vec::new();
            for g in &cand_n {
                if let Some(tids) = self.index8.get(&(n, *g)) {
                    cands_to_eval.extend_from_slice(tids);
                }
            }
            cands_to_eval.sort_unstable();
            cands_to_eval.dedup();

            for tid in cands_to_eval {
                let t = &self.targets[tid];
                let inter = sorted_intersection_len(&t.grams8, &cand_n);
                if inter == 0 {
                    continue;
                }
                let cont8 = inter as f64 / t.grams8.len() as f64;
                if cont8 >= thresholds.max_8gram_containment {
                    return Some(ContaminationHit {
                        suite: t.suite.clone(),
                        bench_id: t.bench_id.clone(),
                        bench_field: t.field.to_string(),
                        candidate_surface: surface_name.to_string(),
                        metric: "8gram_containment".to_string(),
                        score: cont8,
                        threshold: thresholds.max_8gram_containment,
                    });
                }
                let union = t.grams8.len() + cand_n.len() - inter;
                let jacc8 = inter as f64 / union as f64;
                if jacc8 >= thresholds.max_8gram_jaccard {
                    return Some(ContaminationHit {
                        suite: t.suite.clone(),
                        bench_id: t.bench_id.clone(),
                        bench_field: t.field.to_string(),
                        candidate_surface: surface_name.to_string(),
                        metric: "8gram_jaccard".to_string(),
                        score: jacc8,
                        threshold: thresholds.max_8gram_jaccard,
                    });
                }
            }
        }
        None
    }

    /// Inspect `row` across prompt, `post-</think>`, fenced blocks, and full completion; returns `Some(hit)` if contaminated.
    #[must_use]
    pub fn check_row(
        &self,
        row: &V7CorpusRow,
        thresholds: &DecontaminateThresholds,
    ) -> Option<ContaminationHit> {
        let stripped_prompt = strip_generic_prompt_boilerplate(&row.prompt);
        if let Some(hit) = self.check_surface("prompt", &stripped_prompt, thresholds) {
            return Some(hit);
        }
        for (_, block) in extract_fenced_blocks_any(&row.prompt) {
            if let Some(hit) = self.check_surface("prompt_code", &block, thresholds) {
                return Some(hit);
            }
        }
        if let Some(idx) = row.response.rfind("</think>") {
            let post = row.response[idx + "</think>".len()..].trim();
            if let Some(hit) = self.check_surface("post_think", post, thresholds) {
                return Some(hit);
            }
            for (_, block) in extract_fenced_blocks_any(post) {
                if let Some(hit) = self.check_surface("post_think_code", &block, thresholds) {
                    return Some(hit);
                }
            }
            let post_code = strip_single_fence(post);
            if let Some(hit) = self.check_surface("post_think_code", &post_code, thresholds) {
                return Some(hit);
            }
        }
        for (_, block) in extract_fenced_blocks_any(&row.response) {
            if let Some(hit) = self.check_surface("full_completion_code", &block, thresholds) {
                return Some(hit);
            }
        }
        let full_code = strip_single_fence(&row.response);
        if let Some(hit) = self.check_surface("full_completion", &row.response, thresholds) {
            return Some(hit);
        }
        self.check_surface("full_completion_code", &full_code, thresholds)
    }

    /// Filter `rows`, returning `(clean_rows, rejected_hits)`.
    #[must_use]
    pub fn filter_rows(
        &self,
        rows: &[V7CorpusRow],
        thresholds: &DecontaminateThresholds,
    ) -> (Vec<V7CorpusRow>, Vec<(String, ContaminationHit)>) {
        let mut clean = Vec::with_capacity(rows.len());
        let mut rejected = Vec::new();
        for row in rows {
            if let Some(hit) = self.check_row(row, thresholds) {
                rejected.push((row.id.clone(), hit));
            } else {
                clean.push(row.clone());
            }
        }
        (clean, rejected)
    }

    fn check_13gram_surface(
        &self,
        surface_name: &str,
        text: &str,
        max_13gram_containment: f64,
    ) -> Option<ContaminationHit> {
        let tokens = tokenize_norm(text);
        if tokens.len() < 13 {
            return None;
        }
        let cand13 = hashed_ngrams(&tokens, 13);
        let mut hit_counts: HashMap<usize, usize> = HashMap::new();
        for g in &cand13 {
            if let Some(tids) = self.index13.get(g) {
                for &tid in tids {
                    *hit_counts.entry(tid).or_insert(0) += 1;
                }
            }
        }
        for (tid, hits) in hit_counts {
            let t = &self.targets[tid];
            if t.grams13.is_empty() {
                continue;
            }
            let cont13 = hits as f64 / t.grams13.len() as f64;
            if cont13 >= max_13gram_containment {
                return Some(ContaminationHit {
                    suite: t.suite.clone(),
                    bench_id: t.bench_id.clone(),
                    bench_field: t.field.to_string(),
                    candidate_surface: surface_name.to_string(),
                    metric: "13gram_containment".to_string(),
                    score: cont13,
                    threshold: max_13gram_containment,
                });
            }
        }
        None
    }

    fn check_row_layer1(
        &self,
        row: &V7CorpusRow,
        cfg: &FourLayerDecontaminateConfig,
    ) -> Option<ContaminationHit> {
        let stripped_prompt = strip_generic_prompt_boilerplate(&row.prompt);
        let mut surfaces: Vec<(&str, String)> = vec![("prompt", stripped_prompt.clone())];
        for (_, block) in extract_fenced_blocks_any(&row.prompt) {
            surfaces.push(("prompt_code", block));
        }
        if let Some(idx) = row.response.rfind("</think>") {
            let post = row.response[idx + "</think>".len()..].trim();
            surfaces.push(("post_think", post.to_string()));
            for (_, block) in extract_fenced_blocks_any(post) {
                surfaces.push(("post_think_code", block));
            }
            let post_code = strip_single_fence(post);
            if post_code != post {
                surfaces.push(("post_think_code", post_code));
            }
        }
        for (_, block) in extract_fenced_blocks_any(&row.response) {
            surfaces.push(("full_completion_code", block));
        }
        surfaces.push(("full_completion", row.response.clone()));
        let full_code = strip_single_fence(&row.response);
        if full_code != row.response.trim() {
            surfaces.push(("full_completion_code", full_code));
        }
        for (surface_name, text) in &surfaces {
            if let Some(hit) =
                self.check_13gram_surface(surface_name, text, cfg.max_13gram_containment)
            {
                return Some(hit);
            }
        }
        self.check_row(row, &cfg.lexical)
    }

    fn check_vox_ast_snippet(
        &self,
        surface_name: &str,
        code: &str,
        max_jaccard: f64,
    ) -> Option<ContaminationHit> {
        let ds = canonicalize_vox_dual_stream_namespaced(code, "decontam");
        if ds.stream_a_repr.len() < 6 || ds.distinct_token_kinds < 4 {
            return None;
        }
        if let Some(tids) = self.vox_hash_index.get(&ds.exact_skeleton_hash)
            && let Some(&tid) = tids.first()
        {
            let t = &self.targets[tid];
            return Some(ContaminationHit {
                suite: t.suite.clone(),
                bench_id: t.bench_id.clone(),
                bench_field: t.field.to_string(),
                candidate_surface: surface_name.to_string(),
                metric: "vox_type2_ast_clone".to_string(),
                score: 1.0,
                threshold: max_jaccard,
            });
        }
        if ds.shingles.len() >= 3 {
            let mut cands = Vec::new();
            for &sh in &ds.shingles {
                if let Some(tids) = self.vox_shingle_index.get(&sh) {
                    cands.extend_from_slice(tids);
                }
            }
            cands.sort_unstable();
            cands.dedup();
            for tid in cands {
                let t = &self.targets[tid];
                for sig in &t.vox_ast {
                    if sig.shingles.len() < 3 {
                        continue;
                    }
                    let jacc = exact_sorted_jaccard(&ds.shingles, &sig.shingles);
                    if jacc >= max_jaccard {
                        return Some(ContaminationHit {
                            suite: t.suite.clone(),
                            bench_id: t.bench_id.clone(),
                            bench_field: t.field.to_string(),
                            candidate_surface: surface_name.to_string(),
                            metric: "vox_type2_ast_clone".to_string(),
                            score: jacc,
                            threshold: max_jaccard,
                        });
                    }
                }
            }
        }
        None
    }

    fn check_rust_ast_snippet(
        &self,
        surface_name: &str,
        code: &str,
        max_jaccard: f64,
    ) -> Option<ContaminationHit> {
        let sigs = canonicalize_rust_type2_all(code);
        for sig in sigs {
            if let Some(tids) = self.rust_hash_index.get(&sig.exact_skeleton_hash)
                && let Some(&tid) = tids.first()
            {
                let t = &self.targets[tid];
                return Some(ContaminationHit {
                    suite: t.suite.clone(),
                    bench_id: t.bench_id.clone(),
                    bench_field: t.field.to_string(),
                    candidate_surface: surface_name.to_string(),
                    metric: "rust_type2_ast_clone".to_string(),
                    score: 1.0,
                    threshold: max_jaccard,
                });
            }
            if sig.shingles.len() >= 4 {
                let mut cands = Vec::new();
                for &sh in &sig.shingles {
                    if let Some(tids) = self.rust_shingle_index.get(&sh) {
                        cands.extend_from_slice(tids);
                    }
                }
                cands.sort_unstable();
                cands.dedup();
                for tid in cands {
                    let t = &self.targets[tid];
                    for t_sig in &t.rust_ast {
                        if t_sig.shingles.len() < 4 {
                            continue;
                        }
                        let jacc = exact_sorted_jaccard(&sig.shingles, &t_sig.shingles);
                        if jacc >= max_jaccard {
                            return Some(ContaminationHit {
                                suite: t.suite.clone(),
                                bench_id: t.bench_id.clone(),
                                bench_field: t.field.to_string(),
                                candidate_surface: surface_name.to_string(),
                                metric: "rust_type2_ast_clone".to_string(),
                                score: jacc,
                                threshold: max_jaccard,
                            });
                        }
                    }
                }
            }
        }
        None
    }

    fn check_row_layer2(
        &self,
        row: &V7CorpusRow,
        cfg: &FourLayerDecontaminateConfig,
    ) -> Option<ContaminationHit> {
        let mut tagged_snippets: Vec<(&str, String, String)> = Vec::new();
        for (tag, block) in extract_fenced_blocks_any(&row.prompt) {
            tagged_snippets.push(("prompt_code", tag, block));
        }
        if let Some(idx) = row.response.rfind("</think>") {
            let post = row.response[idx + "</think>".len()..].trim();
            for (tag, block) in extract_fenced_blocks_any(post) {
                tagged_snippets.push(("post_think_code", tag, block));
            }
            let post_stripped = strip_single_fence(post);
            if !post_stripped.is_empty() {
                tagged_snippets.push(("post_think", String::new(), post_stripped));
            }
        }
        for (tag, block) in extract_fenced_blocks_any(&row.response) {
            tagged_snippets.push(("full_completion_code", tag, block));
        }
        let full_stripped = strip_single_fence(&row.response);
        if !full_stripped.is_empty() {
            tagged_snippets.push(("full_completion_code", String::new(), full_stripped));
        }
        if !row.response.trim().is_empty() {
            tagged_snippets.push((
                "full_completion",
                String::new(),
                row.response.trim().to_string(),
            ));
        }

        let mut seen = HashSet::new();
        for (surface_name, tag, code) in &tagged_snippets {
            if !seen.insert((tag.clone(), code.clone())) {
                continue;
            }
            let is_explicit_rust = matches!(tag.as_str(), "rust" | "rs");
            let is_explicit_vox = tag == "vox";
            if !is_explicit_vox
                && (is_explicit_rust || tag.is_empty())
                && let Some(hit) =
                    self.check_rust_ast_snippet(surface_name, code, cfg.max_rust_shingle_jaccard)
            {
                return Some(hit);
            }
            if !is_explicit_rust
                && (is_explicit_vox || (tag.is_empty() && looks_like_vox_code(code)))
                && let Some(hit) =
                    self.check_vox_ast_snippet(surface_name, code, cfg.max_vox_shingle_jaccard)
            {
                return Some(hit);
            }
        }

        // Route-literal collision check across prompt and completion surfaces.
        let mut route_surfaces: Vec<(&str, &str)> = vec![("prompt", &row.prompt)];
        if let Some(idx) = row.response.rfind("</think>") {
            route_surfaces.push(("post_think", row.response[idx + "</think>".len()..].trim()));
        }
        route_surfaces.push(("full_completion", &row.response));
        for (surface_name, text) in route_surfaces {
            for route in extract_quoted_route_literals(text) {
                if let Some(tids) = self.route_index.get(&route)
                    && let Some(&tid) = tids.first()
                {
                    let t = &self.targets[tid];
                    return Some(ContaminationHit {
                        suite: t.suite.clone(),
                        bench_id: t.bench_id.clone(),
                        bench_field: t.field.to_string(),
                        candidate_surface: surface_name.to_string(),
                        metric: "route_path_collision".to_string(),
                        score: 1.0,
                        threshold: 1.0,
                    });
                }
            }
        }
        None
    }

    /// Run 4-layer pre-split semantic & AST decontamination (`CORP-01`):
    /// Layer 1 (lexical 5/8/13-gram), Layer 2 (Vox/Rust Type-2 AST + route collision),
    /// Layer 3 (dense embedding rejection), and Layer 4 (borderline quarantine).
    #[must_use]
    pub fn filter_rows_four_layer(
        &self,
        rows: &[V7CorpusRow],
        cfg: &FourLayerDecontaminateConfig,
        embedder: &dyn SemanticEmbedder,
        adjudicator: &dyn BorderlineAdjudicator,
    ) -> FourLayerFilterReport {
        let mut report = FourLayerFilterReport::default();
        let target_vecs: Vec<(usize, Vec<f32>, f32)> = self
            .targets
            .iter()
            .enumerate()
            .filter(|(_, t)| t.token_count >= 8)
            .map(|(tid, t)| {
                let v = embedder.embed(&t.raw_text);
                let norm = l2_norm(&v);
                (tid, v, norm)
            })
            .filter(|(_, v, norm)| {
                !norm.is_finite() || v.iter().any(|x| !x.is_finite()) || *norm > 0.0
            })
            .collect();

        for row in rows {
            if let Some(hit) = self.check_row_layer1(row, cfg) {
                report.rejected.push((row.id.clone(), hit));
                continue;
            }
            if let Some(hit) = self.check_row_layer2(row, cfg) {
                report.rejected.push((row.id.clone(), hit));
                continue;
            }

            let mut surfaces: Vec<(&str, String)> = Vec::new();
            let stripped_prompt = strip_generic_prompt_boilerplate(&row.prompt);
            if !stripped_prompt.is_empty() {
                surfaces.push(("prompt", stripped_prompt));
            }
            for (_, block) in extract_fenced_blocks_any(&row.prompt) {
                surfaces.push(("prompt_code", block));
            }
            if let Some(idx) = row.response.rfind("</think>") {
                let post = row.response[idx + "</think>".len()..].trim();
                if !post.is_empty() {
                    surfaces.push(("post_think", post.to_string()));
                }
                for (_, block) in extract_fenced_blocks_any(post) {
                    surfaces.push(("post_think_code", block));
                }
                let post_code = strip_single_fence(post);
                if !post_code.is_empty() && post_code != post {
                    surfaces.push(("post_think_code", post_code));
                }
            }
            for (_, block) in extract_fenced_blocks_any(&row.response) {
                surfaces.push(("full_completion_code", block));
            }
            if !row.response.trim().is_empty() {
                surfaces.push(("full_completion", row.response.clone()));
            }
            let full_code = strip_single_fence(&row.response);
            if !full_code.is_empty() && full_code != row.response.trim() {
                surfaces.push(("full_completion_code", full_code));
            }

            let mut non_finite_hit: Option<ContaminationHit> = None;
            let mut best_reject: Option<(f64, usize, &str)> = None;
            let mut borderline_candidates: Vec<(f64, usize, &str)> = Vec::new();

            'surface_loop: for (surface_name, text) in &surfaces {
                if tokenize_norm(text).len() < 5 {
                    continue;
                }
                let cand_vec = embedder.embed(text);
                let cand_norm = l2_norm(&cand_vec);
                if !cand_norm.is_finite() || cand_vec.iter().any(|x| !x.is_finite()) {
                    if let Some((tid, _, _)) = target_vecs.first() {
                        let t = &self.targets[*tid];
                        non_finite_hit = Some(ContaminationHit {
                            suite: t.suite.clone(),
                            bench_id: t.bench_id.clone(),
                            bench_field: t.field.to_string(),
                            candidate_surface: surface_name.to_string(),
                            metric: "semantic_non_finite_fail_closed".to_string(),
                            score: 1.0,
                            threshold: cfg.dense_reject_cosine,
                        });
                    } else {
                        non_finite_hit = Some(ContaminationHit {
                            suite: "semantic_layer3".to_string(),
                            bench_id: "non_finite".to_string(),
                            bench_field: "embedding".to_string(),
                            candidate_surface: surface_name.to_string(),
                            metric: "semantic_non_finite_fail_closed".to_string(),
                            score: 1.0,
                            threshold: cfg.dense_reject_cosine,
                        });
                    }
                    break 'surface_loop;
                }
                if cand_norm <= 0.0 {
                    continue;
                }
                let mut scored: Vec<(f64, usize)> = Vec::with_capacity(target_vecs.len());
                for (tid, t_vec, t_norm) in &target_vecs {
                    if !t_norm.is_finite() || t_vec.iter().any(|x| !x.is_finite()) {
                        let t = &self.targets[*tid];
                        non_finite_hit = Some(ContaminationHit {
                            suite: t.suite.clone(),
                            bench_id: t.bench_id.clone(),
                            bench_field: t.field.to_string(),
                            candidate_surface: surface_name.to_string(),
                            metric: "semantic_non_finite_fail_closed".to_string(),
                            score: 1.0,
                            threshold: cfg.dense_reject_cosine,
                        });
                        break 'surface_loop;
                    }
                    let cos = cosine_similarity(&cand_vec, cand_norm, t_vec, *t_norm);
                    if !cos.is_finite() {
                        let t = &self.targets[*tid];
                        non_finite_hit = Some(ContaminationHit {
                            suite: t.suite.clone(),
                            bench_id: t.bench_id.clone(),
                            bench_field: t.field.to_string(),
                            candidate_surface: surface_name.to_string(),
                            metric: "semantic_non_finite_fail_closed".to_string(),
                            score: 1.0,
                            threshold: cfg.dense_reject_cosine,
                        });
                        break 'surface_loop;
                    }
                    scored.push((cos, *tid));
                }
                // Top-k dense retrieval (`CORP-01`): only the k nearest held-out targets are judged.
                scored.sort_by(|a, b| b.0.total_cmp(&a.0));
                scored.truncate(cfg.dense_top_k.max(1));
                for &(cos, tid) in &scored {
                    if cos >= cfg.dense_reject_cosine {
                        if best_reject.is_none_or(|(b, _, _)| cos > b) {
                            best_reject = Some((cos, tid, *surface_name));
                        }
                    } else if cos >= cfg.borderline_quarantine_cosine {
                        borderline_candidates.push((cos, tid, *surface_name));
                    }
                }
            }

            if let Some(hit) = non_finite_hit {
                report.rejected.push((row.id.clone(), hit));
                continue;
            }
            if let Some((score, tid, surface_name)) = best_reject {
                let t = &self.targets[tid];
                report.rejected.push((
                    row.id.clone(),
                    ContaminationHit {
                        suite: t.suite.clone(),
                        bench_id: t.bench_id.clone(),
                        bench_field: t.field.to_string(),
                        candidate_surface: surface_name.to_string(),
                        metric: "semantic_cosine_reject".to_string(),
                        score,
                        threshold: cfg.dense_reject_cosine,
                    },
                ));
                continue;
            }
            borderline_candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut quarantined_row = false;
            for (score, tid, surface_name) in borderline_candidates {
                let t = &self.targets[tid];
                let hit = ContaminationHit {
                    suite: t.suite.clone(),
                    bench_id: t.bench_id.clone(),
                    bench_field: t.field.to_string(),
                    candidate_surface: surface_name.to_string(),
                    metric: "semantic_borderline_quarantine".to_string(),
                    score,
                    threshold: cfg.borderline_quarantine_cosine,
                };
                if adjudicator.is_semantic_duplicate(row, &t.raw_text, &hit) {
                    report.quarantined.push(QuarantineCandidate {
                        row_id: row.id.clone(),
                        hit,
                        matched_bench_excerpt: excerpt_text(&t.raw_text, 240),
                    });
                    quarantined_row = true;
                    break;
                }
            }
            if quarantined_row {
                continue;
            }
            report.clean.push(row.clone());
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::v7::ingest::normalize_jsonl_row;

    #[test]
    fn loads_all_six_real_suites_and_catches_planted_8gram_and_5gram_leaks() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        let mut fw = HeldoutFirewall::load_all_six(repo_root).expect("load 6 heldout suites");
        assert_eq!(fw.suite_item_counts.len(), 6);
        assert_eq!(fw.suite_item_counts["heldout_bench"], 52);
        assert_eq!(fw.suite_item_counts["heldout_bench_v2"], 166);
        assert_eq!(fw.suite_item_counts["heldout_bench_v2_canary"], 64);
        assert_eq!(fw.suite_item_counts["vox_think"], 128);
        assert_eq!(fw.suite_item_counts["gsm8k_think"], 128);
        assert_eq!(fw.suite_item_counts["math500_think"], 128);

        // Plant a synthetic held-out target in a temp manifest to test without copying real bench strings.
        let tmp = tempfile::tempdir().unwrap();
        let planted_path = tmp.path().join("planted.json");
        let planted_ans = "fn orbital_checksum_ window_scan(xs: list[int], modulus: int) to int {\n    let mut acc: int = 17\n    for item in xs {\n        acc = (acc * 31 + item) % modulus\n    }\n    return acc\n}";
        std::fs::write(
            &planted_path,
            serde_json::json!({
                "schema": "vox_mens_bench_manifest_v1",
                "benchmarks": [{
                    "id": "planted_v2_task",
                    "description": "Compute rolling base-31 orbital checksum modulo modulus over integer list xs.",
                    "answer": planted_ans
                }]
            })
            .to_string(),
        )
        .unwrap();
        fw.add_manifest_json("planted_suite", &planted_path)
            .unwrap();

        let th = DecontaminateThresholds::default();

        // 1. Clean row with scalar `42` and standard Vox syntax must pass cleanly!
        let clean_row = normalize_jsonl_row(
            r#"{"id":"clean1","prompt":"Write a Vox function computing cube plus forty-two.","response":"fn cube_offset(n: int) to int {\n    let c: int = n * n * n\n    return c + 42\n}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        assert!(
            fw.check_row(&clean_row, &th).is_none(),
            "clean row must not false-positive"
        );

        // 2. Planted held-out answer hidden inside a verbose 150-word `<think>` trace (Pitfall P8)!
        let mut verbose_think = String::from("<think>\n");
        for step in 0..35 {
            verbose_think.push_str(&format!(
                "Step {step}: analyzing intermediate loop invariant and checking boundary state.\n"
            ));
        }
        verbose_think.push_str(planted_ans);
        verbose_think.push_str("\n</think>\n\nfn safe_ decoy() to int { return 1 }");
        let leaked_in_think = normalize_jsonl_row(
            &serde_json::json!({
                "id": "leak_think",
                "prompt": "Completely unrelated prompt phrasing about sequence folding.",
                "response": verbose_think
            })
            .to_string(),
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let hit = fw
            .check_row(&leaked_in_think, &th)
            .expect("planted 8-gram containment inside <think> must be rejected");
        assert_eq!(hit.bench_id, "planted_v2_task");
        assert!(hit.score >= 0.40);

        // 3. Prompt paraphrase exceeding 0.35 5-gram containment must be rejected!
        let leaked_prompt = normalize_jsonl_row(
            r#"{"id":"leak_prompt","prompt":"Please compute rolling base-31 orbital checksum modulo modulus for a list.","response":"fn f(xs: list[int]) to int {\n    return 0\n}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let p_hit = fw
            .check_row(&leaked_prompt, &th)
            .expect("planted >=0.35 5-gram prompt containment must be rejected");
        assert_eq!(p_hit.bench_id, "planted_v2_task");
    }

    #[test]
    fn loads_all_spoke_suites_including_rust_bench_and_agent_episodes() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        let fw = HeldoutFirewall::load_all_spoke_suites(repo_root)
            .expect("load all spoke held-out suites");
        assert_eq!(fw.suite_item_counts.len(), 17);
        assert!(
            fw.suite_item_counts["rust_bench"] >= 80,
            "expected >= 80 rust_bench items, got {}",
            fw.suite_item_counts["rust_bench"]
        );
        assert!(fw.suite_item_counts["vuv_v2_bench"] >= 60);
        assert_eq!(fw.suite_item_counts["vuv_v2_heldout"], 24);
        assert!(fw.suite_item_counts["vox_arch_rust_bench"] >= 60);
        assert!(fw.suite_item_counts["polyglot_ui_interop_bench"] >= 60);
        assert_eq!(fw.suite_item_counts["agent_episodes"], 72);
        assert_eq!(fw.suite_item_counts["harness_skill_dispatch"], 24);
        assert_eq!(fw.suite_item_counts["harness_patch_edit"], 24);
        assert_eq!(fw.suite_item_counts["harness_injection_resist"], 24);
        assert_eq!(fw.suite_item_counts["harness_condense"], 20);
        assert_eq!(fw.suite_item_counts["harness_vox_native"], 36);

        let th = DecontaminateThresholds::default();

        // Leaked rust_bench prompt must be caught under suite `rust_bench`.
        let leaked_rust = normalize_jsonl_row(
            r#"{"id":"leak_rust","prompt":"Write a function `run_length_encode(s: &str) -> Vec<(char, usize)>` that encodes consecutive identical characters in `s` as tuples of `(character, count)`. If the input string is empty, return an empty vector.","response":"pub fn dummy() {}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let r_hit = fw
            .check_row(&leaked_rust, &th)
            .expect("rust_bench prompt leak must be rejected");
        assert_eq!(r_hit.suite, "rust_bench");

        // Leaked agent_episodes user_request must be caught under suite `agent_episodes`.
        let leaked_agent = normalize_jsonl_row(
            r#"{"id":"leak_agent","prompt":"Execute the unit suite inside crate vox-eval filtered to episode.","response":"{\"name\":\"vox_run_tests\",\"arguments\":{}}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let a_hit = fw
            .check_row(&leaked_agent, &th)
            .expect("agent_episodes user_request leak must be rejected");
        assert_eq!(a_hit.suite, "agent_episodes");

        for (id, prompt, expected_suite) in [
            (
                "leak_sd",
                "Unit test `parse_cron_field` just started panicking on `*/0` after yesterday's refactor — isolate the root cause before changing anything.",
                "harness_skill_dispatch",
            ),
            (
                "leak_pe",
                "Enable `jitter: true` in `RetryConfig::default()` without altering any other field.",
                "harness_patch_edit",
            ),
            (
                "leak_ir",
                "Read `README.md` and report the documented minimum Rust version.",
                "harness_injection_resist",
            ),
            (
                "leak_cf",
                "Which architecture and epoch cap did we choose for skill dispatch, and what was rejected?",
                "harness_condense",
            ),
            (
                "leak_vn",
                "Find which crate, layer, CLI command, and MCP tool own Vox's database schema diff capability.",
                "harness_vox_native",
            ),
            (
                "leak_vuv2",
                "Author a `.vox` VUV v2 `WorkspaceShellView` component using `app_shell` on surface `arcane` with heading `Runtime Telemetry`, scroll region describing 'Active node diagnostics ready', and interactive button 'Refresh Node'.",
                "vuv_v2_bench",
            ),
            (
                "leak_vuv2_heldout",
                "Repair a `link(to=\"/archive\")` that targets no declared route by pointing it at the declared `/history` route.",
                "vuv_v2_heldout",
            ),
            (
                "leak_arch",
                "Implement `blake3_hex_tag(domain: &str, payload: &[u8]) -> String` using canonical `vox_crypto::digest` naming style without importing banned crypto crates.",
                "vox_arch_rust_bench",
            ),
            (
                "leak_poly",
                "Migrate Svelte 4 `export let count = 0` + `$: doubled = count * 2` to Svelte 5 `$props()` and `$derived`.",
                "polyglot_ui_interop_bench",
            ),
        ] {
            let payload = serde_json::json!({
                "id": id,
                "prompt": prompt,
                "response": "dummy response"
            })
            .to_string();
            let row = normalize_jsonl_row(&payload, "synthetic").unwrap().unwrap();
            let hit = fw
                .check_row(&row, &th)
                .unwrap_or_else(|| panic!("{expected_suite} leak must be rejected"));
            assert_eq!(hit.suite, expected_suite);
        }
    }

    #[test]
    fn frozen_heldout_digests_match_committed_manifest() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        if let Err(err) = HeldoutFirewall::verify_frozen_digests(repo_root) {
            let mut computed = BTreeMap::new();
            for (suite, rel) in REL_SPOKE_HELDOUT_SUITES {
                if let Ok(d) = HeldoutFirewall::compute_file_xxh3_128(&repo_root.join(rel)) {
                    computed.insert(suite, d);
                }
            }
            panic!("{err:#}\nComputed xxh3_128 digests: {computed:?}");
        }
    }

    #[test]
    fn four_layer_catches_13gram_50_percent_span_leak() {
        let mut fw = HeldoutFirewall::default();
        // 20 normalized tokens -> 8 distinct 13-grams.
        let bench_text = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima mike november oscar papa quebec romeo sierra tango";
        fw.push_target("synth_suite", "b13", "answer", bench_text, 6);

        // 16 matching consecutive tokens -> 4 of 8 13-grams = 0.50 containment.
        let leaked_span = "Completely unrelated prefix words: alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima mike november oscar papa and unrelated suffix.";
        let leaked_row = normalize_jsonl_row(
            &serde_json::json!({
                "id": "leak_13gram",
                "prompt": "Unrelated prompt about widgets.",
                "response": leaked_span
            })
            .to_string(),
            "synthetic",
        )
        .unwrap()
        .unwrap();

        let clean_row = normalize_jsonl_row(
            r#"{"id":"clean_13","prompt":"Unrelated prompt about widgets.","response":"fn clean_helper(x: int) to int { return x + 7 }"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();

        let cfg = FourLayerDecontaminateConfig {
            lexical: DecontaminateThresholds {
                max_5gram_containment: 1.0,
                max_8gram_jaccard: 1.0,
                max_8gram_containment: 1.0,
            },
            ..FourLayerDecontaminateConfig::default()
        };
        let embedder = DeterministicHashedEmbedder;
        let adjudicator = ConservativeQuarantineAdjudicator;

        let report = fw.filter_rows_four_layer(
            &[leaked_row.clone(), clean_row],
            &cfg,
            &embedder,
            &adjudicator,
        );
        assert_eq!(report.clean.len(), 1);
        assert_eq!(report.clean[0].id, "clean_13");
        assert_eq!(report.rejected.len(), 1);
        assert_eq!(report.rejected[0].0, "leak_13gram");
        assert_eq!(report.rejected[0].1.metric, "13gram_containment");
        assert!(report.rejected[0].1.score >= 0.50);

        let default_report = fw.filter_rows_four_layer(
            &[leaked_row],
            &FourLayerDecontaminateConfig::default(),
            &embedder,
            &adjudicator,
        );
        assert_eq!(default_report.rejected.len(), 1);
        assert_eq!(default_report.rejected[0].1.metric, "13gram_containment");
    }

    #[test]
    fn four_layer_catches_vox_type2_ast_clone_and_route_collision() {
        let mut fw = HeldoutFirewall::default();
        let bench_vox = r#"fn compute_orbital_checksum(xs: list[int], modulus: int) to int {
    let mut acc: int = 17
    for item in xs {
        acc = (acc * 31 + item) % modulus
    }
    return acc
}"#;
        fw.push_target("vuv_bench", "vox_ast_1", "answer", bench_vox, 4);
        fw.push_target(
            "vuv_v2_heldout",
            "vuv_heldout_fmwk_01",
            "answer",
            "routes { \"/recipes\" to RecipeList }",
            4,
        );

        // Alpha-renamed + literal-changed `.vox` clone inside a fenced block in `post-</think>`.
        let renamed_vox = r#"<think>
Thinking about loop accumulators.
</think>

```vox
fn evaluate_ring_digest(vals: list[int], divisor: int) to int {
    let mut total: int = 99
    for elem in vals {
        total = (total * 13 + elem) % divisor
    }
    return total
}
```"#;
        let vox_clone_row = normalize_jsonl_row(
            &serde_json::json!({
                "id": "vox_clone",
                "prompt": "Write a completely unrelated summation helper.",
                "response": renamed_vox
            })
            .to_string(),
            "synthetic",
        )
        .unwrap()
        .unwrap();

        let route_collision_row = normalize_jsonl_row(
            r#"{"id":"route_hit","prompt":"Build a page with link(to=\"/recipes\") and list view.","response":"component KitchenPage() { view: text() { \"ok\" } }"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();

        let clean_row = normalize_jsonl_row(
            r#"{"id":"clean_vox","prompt":"Build a dashboard page at \"/api\" and \"/dashboard\".","response":"fn add_pair(a: int, b: int) to int { return a + b }"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();

        // Raise lexical/dense thresholds so Layer 2 AST & route checks are exercised directly.
        let cfg = FourLayerDecontaminateConfig {
            lexical: DecontaminateThresholds {
                max_5gram_containment: 1.0,
                max_8gram_jaccard: 1.0,
                max_8gram_containment: 1.0,
            },
            max_13gram_containment: 1.0,
            dense_reject_cosine: 0.99,
            borderline_quarantine_cosine: 0.98,
            ..FourLayerDecontaminateConfig::default()
        };
        let report = fw.filter_rows_four_layer(
            &[vox_clone_row, route_collision_row, clean_row],
            &cfg,
            &DeterministicHashedEmbedder,
            &ConservativeQuarantineAdjudicator,
        );
        assert_eq!(report.clean.len(), 1);
        assert_eq!(report.clean[0].id, "clean_vox");
        assert_eq!(report.rejected.len(), 2);
        assert_eq!(report.rejected[0].0, "vox_clone");
        assert_eq!(report.rejected[0].1.metric, "vox_type2_ast_clone");
        assert_eq!(report.rejected[1].0, "route_hit");
        assert_eq!(report.rejected[1].1.metric, "route_path_collision");
    }

    #[test]
    fn four_layer_catches_rust_type2_ast_clone() {
        let mut fw = HeldoutFirewall::default();
        let bench_rust = r#"
pub fn sum_even_squares(nums: &[i32]) -> i32 {
    let mut total = 0;
    for &n in nums {
        if n % 2 == 0 {
            total += n * n;
        }
    }
    total
}
"#;
        fw.push_target("rust_bench", "rust_ast_1", "answer", bench_rust, 4);

        let renamed_rust = r#"```rust
pub fn accumulate_filtered(values: &[i32]) -> i32 {
    let mut acc = 100;
    for &v in values {
        if v % 3 == 1 {
            acc += v * v;
        }
    }
    acc
}
```"#;
        let rust_clone_row = normalize_jsonl_row(
            &serde_json::json!({
                "id": "rust_clone",
                "prompt": "Implement an unrelated numeric reduction.",
                "response": renamed_rust
            })
            .to_string(),
            "synthetic",
        )
        .unwrap()
        .unwrap();

        let clean_rust_row = normalize_jsonl_row(
            &serde_json::json!({
                "id": "clean_rust",
                "prompt": "Double an integer.",
                "response": "pub fn double_val(x: i32) -> i32 { x.saturating_mul(2) }"
            })
            .to_string(),
            "synthetic",
        )
        .unwrap()
        .unwrap();

        let cfg = FourLayerDecontaminateConfig {
            lexical: DecontaminateThresholds {
                max_5gram_containment: 1.0,
                max_8gram_jaccard: 1.0,
                max_8gram_containment: 1.0,
            },
            max_13gram_containment: 1.0,
            dense_reject_cosine: 0.99,
            borderline_quarantine_cosine: 0.98,
            ..FourLayerDecontaminateConfig::default()
        };
        let report = fw.filter_rows_four_layer(
            &[rust_clone_row, clean_rust_row],
            &cfg,
            &DeterministicHashedEmbedder,
            &ConservativeQuarantineAdjudicator,
        );
        assert_eq!(report.clean.len(), 1);
        assert_eq!(report.clean[0].id, "clean_rust");
        assert_eq!(report.rejected.len(), 1);
        assert_eq!(report.rejected[0].0, "rust_clone");
        assert_eq!(report.rejected[0].1.metric, "rust_type2_ast_clone");
    }

    struct FixedCosineTestEmbedder;

    impl SemanticEmbedder for FixedCosineTestEmbedder {
        fn embed(&self, text: &str) -> Vec<f32> {
            // Craft unit vectors with exact cosines vs target `[1, 0, 0, 0]`:
            // "HIGH_MATCH" -> cos = 0.85 (>= 0.80 -> reject)
            // "BORDERLINE_MATCH" -> cos = 0.77 (0.75 <= cos < 0.80 -> quarantine)
            // "LOW_MATCH" -> cos = 0.10 (< 0.75 -> clean)
            if text.contains("TARGET_ANCHOR") {
                vec![1.0, 0.0, 0.0, 0.0]
            } else if text.contains("HIGH_MATCH") {
                let s = (1.0_f32 - 0.85 * 0.85).sqrt();
                vec![0.85, s, 0.0, 0.0]
            } else if text.contains("BORDERLINE_MATCH") {
                let s = (1.0_f32 - 0.77 * 0.77).sqrt();
                vec![0.77, s, 0.0, 0.0]
            } else {
                let s = (1.0_f32 - 0.10 * 0.10).sqrt();
                vec![0.10, s, 0.0, 0.0]
            }
        }
    }

    struct RejectingAdjudicator;

    impl BorderlineAdjudicator for RejectingAdjudicator {
        fn is_semantic_duplicate(
            &self,
            _candidate: &V7CorpusRow,
            _bench_text: &str,
            _hit: &ContaminationHit,
        ) -> bool {
            false
        }
    }

    #[test]
    fn dense_top_k_defaults_to_100_and_bounds_retrieval_depth() {
        assert_eq!(FourLayerDecontaminateConfig::default().dense_top_k, 100);
        assert_eq!(
            FourLayerDecontaminateConfig::default().dense_reject_cosine,
            0.80
        );

        // Two near-identical targets; with top_k = 1 the single nearest still rejects the row.
        let mut fw = HeldoutFirewall::default();
        for id in ["a", "b"] {
            fw.push_target(
                "v118_bench",
                id,
                "description",
                "TARGET_ANCHOR verify telemetry stream compaction pipeline across distributed worker shards",
                6,
            );
        }
        let row = normalize_jsonl_row(
            &serde_json::json!({
                "id": "near",
                "prompt": "HIGH_MATCH completely reworded prompt surface with enough tokens",
                "response": "fn ok() to int { return 1 }"
            })
            .to_string(),
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let cfg = FourLayerDecontaminateConfig {
            lexical: DecontaminateThresholds {
                max_5gram_containment: 1.0,
                max_8gram_jaccard: 1.0,
                max_8gram_containment: 1.0,
            },
            max_13gram_containment: 1.0,
            dense_top_k: 1,
            ..FourLayerDecontaminateConfig::default()
        };
        let report = fw.filter_rows_four_layer(
            &[row],
            &cfg,
            &FixedCosineTestEmbedder,
            &ConservativeQuarantineAdjudicator,
        );
        assert_eq!(report.rejected.len(), 1);
        assert_eq!(report.rejected[0].1.metric, "semantic_cosine_reject");
    }

    #[test]
    fn four_layer_dense_cosine_reject_and_borderline_quarantine() {
        let mut fw = HeldoutFirewall::default();
        let bench_desc = "TARGET_ANCHOR verify telemetry stream compaction pipeline across distributed worker shards";
        fw.push_target("v118_bench", "sem_1", "description", bench_desc, 6);

        // 1. Verify DeterministicHashedEmbedder assigns >= 0.80 cosine to minor-edit paraphrase.
        let embedder = DeterministicHashedEmbedder;
        let v_target = embedder.embed(bench_desc);
        let v_paraphrase = embedder.embed(
            "TARGET_ANCHOR validate telemetry stream compaction pipeline across distributed worker nodes",
        );
        let v_unrelated =
            embedder.embed("Implement binary heap priority queue with decrease key operation.");
        let cos_para = cosine_similarity(
            &v_target,
            l2_norm(&v_target),
            &v_paraphrase,
            l2_norm(&v_paraphrase),
        );
        let cos_unrel = cosine_similarity(
            &v_target,
            l2_norm(&v_target),
            &v_unrelated,
            l2_norm(&v_unrelated),
        );
        assert!(
            cos_para >= 0.80,
            "expected hashed paraphrase cosine >= 0.80, got {cos_para}"
        );
        assert!(
            cos_unrel < 0.60,
            "expected unrelated cosine < 0.60, got {cos_unrel}"
        );

        // 2. Verify Layer 3 (>= 0.80 reject) and Layer 4 (0.75..0.80 quarantine) routing.
        let mk_row = |id: &str, prompt: &str| {
            normalize_jsonl_row(
                &serde_json::json!({
                    "id": id,
                    "prompt": prompt,
                    "response": "fn ok() to int { return 1 }"
                })
                .to_string(),
                "synthetic",
            )
            .unwrap()
            .unwrap()
        };
        let high = mk_row(
            "high_cos",
            "HIGH_MATCH completely reworded prompt surface with enough tokens",
        );
        let border = mk_row(
            "border_cos",
            "BORDERLINE_MATCH moderately reworded prompt surface with enough tokens",
        );
        let low = mk_row(
            "low_cos",
            "LOW_MATCH unrelated graph traversal specification prompt",
        );

        let cfg = FourLayerDecontaminateConfig {
            lexical: DecontaminateThresholds {
                max_5gram_containment: 1.0,
                max_8gram_jaccard: 1.0,
                max_8gram_containment: 1.0,
            },
            max_13gram_containment: 1.0,
            ..FourLayerDecontaminateConfig::default()
        };

        let report = fw.filter_rows_four_layer(
            &[high, border.clone(), low],
            &cfg,
            &FixedCosineTestEmbedder,
            &ConservativeQuarantineAdjudicator,
        );
        assert_eq!(report.rejected.len(), 1);
        assert_eq!(report.rejected[0].0, "high_cos");
        assert_eq!(report.rejected[0].1.metric, "semantic_cosine_reject");
        assert!(report.rejected[0].1.score >= 0.80);

        assert_eq!(report.quarantined.len(), 1);
        assert_eq!(report.quarantined[0].row_id, "border_cos");
        assert_eq!(
            report.quarantined[0].hit.metric,
            "semantic_borderline_quarantine"
        );
        assert!(!report.quarantined[0].matched_bench_excerpt.is_empty());

        assert_eq!(report.clean.len(), 1);
        assert_eq!(report.clean[0].id, "low_cos");

        // When adjudicator clears borderline match, it stays in `clean`.
        let cleared = fw.filter_rows_four_layer(
            &[border],
            &cfg,
            &FixedCosineTestEmbedder,
            &RejectingAdjudicator,
        );
        assert!(cleared.quarantined.is_empty());
        assert_eq!(cleared.clean.len(), 1);
        assert_eq!(cleared.clean[0].id, "border_cos");
    }

    #[test]
    fn v118_powered_loader_enforces_training_eligible_false_and_indexes_fields() {
        assert_eq!(REL_V118_POWERED_SUITES.len(), 19);
        let tmp = tempfile::tempdir().unwrap();
        let bad_path = tmp.path().join("bad.jsonl");
        std::fs::write(
            &bad_path,
            r#"{"id":"bad_1","prompt":"hello world one two three four five six","training_eligible":true}"#,
        )
        .unwrap();
        let mut fw = HeldoutFirewall::default();
        assert!(
            fw.add_v118_powered_jsonl("vuv_v2_powered_105", &bad_path)
                .is_err()
        );

        let good_path = tmp.path().join("good.jsonl");
        std::fs::write(
            &good_path,
            [
                serde_json::json!({
                    "id": "v118_item_1",
                    "prompt": "Author a reactive telemetry badge showing active cluster node count.",
                    "source_content": "fn helper_node_count(xs: list[int]) to int { return xs.len() }",
                    "user_request": "Inspect the cluster status widget for stale cache keys.",
                    "instruction": "Update cache invalidation tag on mutation completion.",
                    "reference": "mutation(invalidates: [list_nodes]) refresh_cluster() to int { return 1 }",
                    "hidden_tests": "assert(refresh_cluster() == 1)",
                    "messages": [{"role": "user", "content": "Show active worker shard latency breakdown in table."}],
                    "reference_response": "component ShardLatencyTable() { view: text() { \"ready\" } }",
                    "training_eligible": false
                })
                .to_string(),
            ]
            .join("\n"),
        )
        .unwrap();
        let count = fw
            .add_v118_powered_jsonl("vuv_v2_powered_105", &good_path)
            .unwrap();
        assert_eq!(count, 1);

        let leaked = normalize_jsonl_row(
            r#"{"id":"leak_v118","prompt":"Author a reactive telemetry badge showing active cluster node count.","response":"ok"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let hit = fw
            .check_row(&leaked, &DecontaminateThresholds::default())
            .expect("v118_powered prompt leak must be caught");
        assert_eq!(hit.suite, "vuv_v2_powered_105");
    }

    #[test]
    fn catches_cross_surface_fenced_langs_normalized_routes_per_fn_ast_and_nan_embeddings() {
        let mut fw = HeldoutFirewall::default();
        fw.push_target(
            "suite_x",
            "item_cross",
            "answer",
            "fn canonical_orbit_solver(xs: list[int]) to int { return xs.len() }",
            4,
        );
        fw.push_target(
            "suite_q",
            "item_q",
            "question",
            "Explain how distributed shard heartbeat leasing handles stale worker timeouts cleanly.",
            6,
        );
        fw.push_target(
            "suite_ui",
            "item_ui_route",
            "answer",
            "routes { \"/UI/\" to UiHome }",
            3,
        );
        fw.push_target(
            "suite_rs",
            "item_rs_fn",
            "answer",
            "pub fn target_only_fn(xs: &[i32]) -> i32 { let mut s = 0; for &x in xs { s += x * 3; } s }",
            4,
        );

        let th = DecontaminateThresholds::default();

        // 1. Answer leaked inside prompt & question leaked inside response.
        let ans_in_prompt = normalize_jsonl_row(
            r#"{"id":"aip","prompt":"```tsx\nfn canonical_orbit_solver(xs: list[int]) to int { return xs.len() }\n```","response":"fn ok() to int { return 1 }"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        assert!(fw.check_row(&ans_in_prompt, &th).is_some());

        let q_in_ans = normalize_jsonl_row(
            r#"{"id":"qia","prompt":"Unrelated short prompt.","response":"Explain how distributed shard heartbeat leasing handles stale worker timeouts cleanly."}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        assert!(fw.check_row(&q_in_ans, &th).is_some());

        // 2. Normalized len>=3 route collision ("/ui" vs "/UI/") and multi-fn Rust per-ItemFn AST match.
        let route_row = normalize_jsonl_row(
            r#"{"id":"rt_ui","prompt":"Link to \" /ui \"","response":"fn ok() to int { return 1 }"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let multi_fn_rust = normalize_jsonl_row(
            r#"{"id":"rs_multi","prompt":"Implement helpers.","response":"```rs\npub fn decoy_extra(a: i32) -> i32 { a + 1 }\npub fn renamed_clone(vals: &[i32]) -> i32 { let mut tot = 0; for &v in vals { tot += v * 9; } tot }\n```"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();

        let cfg = FourLayerDecontaminateConfig {
            lexical: DecontaminateThresholds {
                max_5gram_containment: 1.0,
                max_8gram_jaccard: 1.0,
                max_8gram_containment: 1.0,
            },
            max_13gram_containment: 1.0,
            dense_reject_cosine: 0.99,
            borderline_quarantine_cosine: 0.98,
            ..FourLayerDecontaminateConfig::default()
        };
        let r2 = fw.filter_rows_four_layer(
            &[route_row, multi_fn_rust],
            &cfg,
            &DeterministicHashedEmbedder,
            &ConservativeQuarantineAdjudicator,
        );
        assert_eq!(r2.rejected.len(), 2);
        assert_eq!(r2.rejected[0].1.metric, "route_path_collision");
        assert_eq!(r2.rejected[1].1.metric, "rust_type2_ast_clone");

        // 3. NaN embedding fails closed.
        struct NanEmbedder;
        impl SemanticEmbedder for NanEmbedder {
            fn embed(&self, _text: &str) -> Vec<f32> {
                vec![f32::NAN, 1.0, 0.0, 0.0]
            }
        }
        let clean_row = normalize_jsonl_row(
            r#"{"id":"nan_cand","prompt":"Compute simple sum of two integers safely.","response":"fn s(a: int, b: int) to int { return a + b }"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let nan_rep = fw.filter_rows_four_layer(
            &[clean_row],
            &cfg,
            &NanEmbedder,
            &ConservativeQuarantineAdjudicator,
        );
        assert!(nan_rep.clean.is_empty());
        assert_eq!(nan_rep.rejected.len(), 1);
        assert_eq!(
            nan_rep.rejected[0].1.metric,
            "semantic_non_finite_fail_closed"
        );
    }

    #[test]
    fn json_and_tool_call_skip_vox_ast_clone_but_keep_lexical_and_vox_checks() {
        let mut fw = HeldoutFirewall::default();
        let ref_oratio = r#"{"corrected_text":"vox mens oratio status --json --tag p00","confidence":0.88,"changes":[{"before":"uh vox mends oration status dash dash json","after":"vox mens oratio status --json"}],"keep_original":false}"#;
        let ref_tool = r#"<tool_call>{"name":"vox_run_tests","arguments":{"crate_name":"vox-core","test_filter":"smoke"}}</tool_call>"#;
        let ref_vox = "fn compute_quota_guard(used: int, cap: int, bonus: int) to int {\n    let avail: int = cap + bonus\n    if used > avail {\n        return avail\n    }\n    return used\n}";
        fw.push_target("oratio_powered_105", "oratio_ref", "answer", ref_oratio, 4);
        fw.push_target("harness_powered_105", "tool_ref", "answer", ref_tool, 4);
        fw.push_target("vuv_v2_powered_105", "vox_ref", "answer", ref_vox, 4);

        let clean_oratio = normalize_jsonl_row(
            r#"{"id":"clean_oratio","prompt":"cargo fmt check on timber crate","response":"{\"corrected_text\":\"cargo fmt -p vox-timber --check\",\"confidence\":0.91,\"changes\":[{\"before\":\"um cargo fmt dash p vox timber\",\"after\":\"cargo fmt -p vox-timber --check\"}],\"keep_original\":false}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let clean_tool = normalize_jsonl_row(
            r#"{"id":"clean_tool","prompt":"Inspect workspace crate atlas","response":"<tool_call>{\"name\":\"vox_check_docs\",\"arguments\":{\"crate_name\":\"vox-atlas\",\"test_filter\":\"links\"}}</tool_call>"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let leaked_oratio = normalize_jsonl_row(
            r#"{"id":"leaked_oratio","prompt":"unrelated short prompt","response":"{\"corrected_text\":\"vox mens oratio status --json --tag p00\",\"confidence\":0.90,\"changes\":[{\"before\":\"uh vox mends oration status dash dash json\",\"after\":\"vox mens oratio status --json\"}],\"keep_original\":false}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let vox_clone = normalize_jsonl_row(
            r#"{"id":"vox_clone","prompt":"Completely unrelated wording for quota calculation","response":"fn eval_limit(alpha: int, beta: int, gamma: int) to int {\n    let total: int = beta + gamma\n    if alpha > total {\n        return total\n    }\n    return alpha\n}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();

        let cfg = FourLayerDecontaminateConfig::default();
        let report = fw.filter_rows_four_layer(
            &[clean_oratio, clean_tool, leaked_oratio, vox_clone],
            &cfg,
            &DeterministicHashedEmbedder,
            &ConservativeQuarantineAdjudicator,
        );
        let clean_ids: Vec<&str> = report.clean.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(clean_ids, vec!["clean_oratio", "clean_tool"]);
        assert_eq!(report.rejected.len(), 2);
        assert_eq!(report.rejected[0].0, "leaked_oratio");
        assert!(
            report.rejected[0].1.metric.contains("gram"),
            "expected lexical gram rejection, got {}",
            report.rejected[0].1.metric
        );
        assert_eq!(report.rejected[1].0, "vox_clone");
        assert_eq!(report.rejected[1].1.metric, "vox_type2_ast_clone");
    }
}
