//! Dual-stream Vox lexical canonicalizer, 64-perm 1-pass Tabulation MinHash + `16x4` LSH,
//! medoid-confirmed exact Jaccard (`>= 0.72`), mode-aware keys, and logarithmic FPS tier caps.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use vox_compiler::lexer::{Token, lex};
use xxhash_rust::xxh3::{xxh3_64, xxh3_64_with_seed, xxh3_128};

use super::ingest::{V7CorpusRow, extract_fenced_vox_blocks, strip_single_fence};

const SYM_INT: u32 = 0x0100_0001;
const SYM_FLOAT: u32 = 0x0100_0002;
const SYM_STR: u32 = 0x0100_0003;
const ROLE_IDENT: u32 = 0x0200_0001;
const ROLE_TYPE_IDENT: u32 = 0x0200_0002;
const IDENT_ALPHA_BASE: u32 = 0x1000_0000;
const TYPE_ALPHA_BASE: u32 = 0x3000_0000;
const STDLIB_IDENT_BASE: u32 = 0x5000_0000;
const STDLIB_TYPE_BASE: u32 = 0x6000_0000;

/// Preserved Vox built-in types and ADT constructors (never alpha-renamed).
const STDLIB_TYPES: &[&str] = &[
    "Option", "Some", "None", "Result", "Ok", "Err", "Error", "Unit", "Async", "Id",
];

/// Preserved Vox soft keywords, primitive types, and stdlib methods/functions.
static STDLIB_IDENTS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    "query mutation server table index tool resource form routes url state_machine partial action \
     page test int str bool float dec list map set range assert print len push pop get slice \
     chars chars_count ord chr to_int to_float to_upper to_lower is_alnum is_alpha is_digit join \
     replace contains unwrap unwrap_or is_some is_none is_ok is_err reversed remove_at trim \
     trim_start trim_end split starts_with ends_with min max abs clamp db insert find filter all \
     count delete std"
        .split_whitespace()
        .collect()
});

static MINHASH_PERMS: LazyLock<[(u64, u64); 64]> = LazyLock::new(|| {
    let mut out = [(0u64, 0u64); 64];
    for (p, slot) in out.iter_mut().enumerate() {
        let seed_m = 0x9E37_79B9_7F4A_7C15_u64.wrapping_add(p as u64 * 2);
        let seed_a = seed_m.wrapping_add(1);
        let m = xxh3_64_with_seed(b"vox_v7_tab_mul", seed_m) | 1;
        let a = xxh3_64_with_seed(b"vox_v7_tab_add", seed_a);
        *slot = (m, a);
    }
    out
});

/// Dual-stream canonical representation of a `.vox` snippet.
#[derive(Debug, Clone)]
pub struct VoxDualStream {
    /// Human-inspectable Stream A canonical tokens (`$id_0..`, `$ty_0..`, `$INT`, `$FLOAT`, `$STR`).
    pub stream_a_repr: Vec<String>,
    /// `xxh3_128` digest over Stream A (plus optional mode namespace prefix).
    pub exact_skeleton_hash: u128,
    /// Sorted, deduplicated `xxh3_64` hashes of role-erased `k=5` token shingles (Stream B).
    pub shingles: Vec<u64>,
    /// Count of distinct AST/lexer token tags observed in the snippet.
    pub distinct_token_kinds: usize,
}

/// Origin protection tier governing cluster retention caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OriginTier {
    /// Compile-only synthetic / AST mutants (`K_max = 2`, `0` if higher tier present).
    CompileSynthetic = 0,
    /// Execution-verified synthetic templates & synthetic `<think>`: `min(4, 1 + floor(log2(|C|)))`.
    ExecSynthetic = 1,
    /// Distilled MIT/Apache teacher & repair pairs (`K_max = 8`).
    DistilledOrRepair = 2,
    /// Human, repo source pool, `humaneval_vox`, and `reasoning_replay` (`math_replay`): uncapped.
    ProtectedUncapped = 3,
}

/// Configuration for `v7` structural deduplication.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuralDedupConfig {
    /// Exact sorted-shingle Jaccard threshold against cluster medoids (`0.72` default).
    pub structural_jaccard_threshold: f64,
    /// Seed for deterministic tie-breaking.
    pub seed: u64,
}

impl Default for StructuralDedupConfig {
    fn default() -> Self {
        Self {
            structural_jaccard_threshold: 0.72,
            seed: 96,
        }
    }
}

/// Audit summary emitted by [`deduplicate_v7_rows`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StructuralDedupReport {
    pub input_rows: usize,
    pub exact_byte_dups_dropped: usize,
    pub clusters_formed: usize,
    pub synthetic_clones_pruned: usize,
    pub output_rows: usize,
    pub kept_by_origin: BTreeMap<String, usize>,
}

/// Logarithmic cluster cap for synthetic template clusters: `min(4, 1 + floor(log2(|C|)))`.
#[must_use]
pub fn logarithmic_cluster_cap(cluster_size: usize) -> usize {
    if cluster_size == 0 {
        0
    } else {
        (1 + cluster_size.ilog2() as usize).min(4)
    }
}

/// Classify a row's origin protection tier.
#[must_use]
pub fn classify_origin_tier(row: &V7CorpusRow) -> OriginTier {
    let orig = row.origin.trim().to_ascii_lowercase();
    let cat = row.category.trim().to_ascii_lowercase();
    let src = row.source.trim().to_ascii_lowercase();

    if matches!(
        orig.as_str(),
        "human"
            | "repo_source_pool"
            | "humaneval_vox"
            | "humaneval_vox_training_eligible"
            | "reasoning_replay"
            | "math_replay"
            | "math_symbolic_replay"
    ) || matches!(
        cat.as_str(),
        "reasoning_replay" | "math_replay" | "math_symbolic_replay" | "humaneval_verified"
    ) || (orig.is_empty()
        && (src.starts_with("apps/")
            || src.starts_with("examples/")
            || src.starts_with("scripts/")
            || src.starts_with("crates/")))
    {
        return OriginTier::ProtectedUncapped;
    }

    if orig.starts_with("mit_teacher")
        || orig == "vox.repair_trace"
        || cat == "error_correction"
        || row.task_family == "error_correction"
        || cat == "debug_pair"
    {
        return OriginTier::DistilledOrRepair;
    }

    if orig == "semantic_mutant" || orig == "dogfood_v4_synthetic" {
        return OriginTier::CompileSynthetic;
    }

    OriginTier::ExecSynthetic
}

fn token_static_tag(tok: &Token) -> u32 {
    let s = format!("{tok:?}");
    let head = s.split('(').next().unwrap_or(&s);
    (xxh3_64(head.as_bytes()) as u32) | 0x4000_0000
}

/// Run the single-pass `vox_compiler::lexer::lex` dual-stream canonicalizer.
#[must_use]
pub fn canonicalize_vox_dual_stream_namespaced(code: &str, namespace: &str) -> VoxDualStream {
    let spanned = lex(code);
    let mut ident_map: HashMap<String, u32> = HashMap::new();
    let mut type_map: HashMap<String, u32> = HashMap::new();
    let mut stream_a_nums: Vec<u32> = Vec::with_capacity(spanned.len());
    let mut stream_b_nums: Vec<u32> = Vec::with_capacity(spanned.len());
    let mut stream_a_repr: Vec<String> = Vec::with_capacity(spanned.len());
    let mut distinct_tags: HashSet<u32> = HashSet::new();

    for sp in spanned {
        match sp.token {
            Token::Comment | Token::Newline | Token::Eof => continue,
            Token::IntLit(_) => {
                stream_a_nums.push(SYM_INT);
                stream_b_nums.push(SYM_INT);
                stream_a_repr.push("$INT".to_string());
                distinct_tags.insert(SYM_INT);
            }
            Token::FloatLit(_) | Token::DecLit(_) => {
                stream_a_nums.push(SYM_FLOAT);
                stream_b_nums.push(SYM_FLOAT);
                stream_a_repr.push("$FLOAT".to_string());
                distinct_tags.insert(SYM_FLOAT);
            }
            Token::StringLit(_)
            | Token::RawStringLit(_)
            | Token::SingleStringLit(_)
            | Token::TemplateStringLit(_) => {
                stream_a_nums.push(SYM_STR);
                stream_b_nums.push(SYM_STR);
                stream_a_repr.push("$STR".to_string());
                distinct_tags.insert(SYM_STR);
            }
            Token::Ident(name) => {
                if let Some(pos) = STDLIB_IDENTS.iter().position(|&w| w == name) {
                    let sym = STDLIB_IDENT_BASE + pos as u32;
                    stream_a_nums.push(sym);
                    stream_b_nums.push(sym);
                    stream_a_repr.push(name);
                    distinct_tags.insert(sym);
                } else {
                    let next_idx = ident_map.len() as u32;
                    let idx = *ident_map.entry(name).or_insert(next_idx);
                    stream_a_nums.push(IDENT_ALPHA_BASE + idx);
                    stream_b_nums.push(ROLE_IDENT);
                    stream_a_repr.push(format!("$id_{idx}"));
                    distinct_tags.insert(ROLE_IDENT);
                }
            }
            Token::TypeIdent(name) => {
                if let Some(pos) = STDLIB_TYPES.iter().position(|&w| w == name) {
                    let sym = STDLIB_TYPE_BASE + pos as u32;
                    stream_a_nums.push(sym);
                    stream_b_nums.push(sym);
                    stream_a_repr.push(name);
                    distinct_tags.insert(sym);
                } else {
                    let next_idx = type_map.len() as u32;
                    let idx = *type_map.entry(name).or_insert(next_idx);
                    stream_a_nums.push(TYPE_ALPHA_BASE + idx);
                    stream_b_nums.push(ROLE_TYPE_IDENT);
                    stream_a_repr.push(format!("$ty_{idx}"));
                    distinct_tags.insert(ROLE_TYPE_IDENT);
                }
            }
            other => {
                let repr = other.to_string();
                let tag = token_static_tag(&other);
                stream_a_nums.push(tag);
                stream_b_nums.push(tag);
                stream_a_repr.push(repr);
                distinct_tags.insert(tag);
            }
        }
    }

    let mut a_bytes = Vec::with_capacity(namespace.len() + 1 + stream_a_nums.len() * 4);
    a_bytes.extend_from_slice(namespace.as_bytes());
    a_bytes.push(0xFF);
    for sym in &stream_a_nums {
        a_bytes.extend_from_slice(&sym.to_le_bytes());
    }
    let exact_skeleton_hash = xxh3_128(&a_bytes);

    let mut shingles = Vec::new();
    if !stream_b_nums.is_empty() {
        let k = 5.min(stream_b_nums.len());
        let mut buf = Vec::with_capacity(namespace.len() + 1 + k * 4);
        for win in stream_b_nums.windows(k) {
            buf.clear();
            buf.extend_from_slice(namespace.as_bytes());
            buf.push(0xFE);
            for sym in win {
                buf.extend_from_slice(&sym.to_le_bytes());
            }
            shingles.push(xxh3_64(&buf));
        }
        shingles.sort_unstable();
        shingles.dedup();
    }

    VoxDualStream {
        stream_a_repr,
        exact_skeleton_hash,
        shingles,
        distinct_token_kinds: distinct_tags.len(),
    }
}

/// Canonicalize a bare `.vox` snippet without an extra mode namespace.
#[must_use]
pub fn canonicalize_vox_dual_stream(code: &str) -> VoxDualStream {
    canonicalize_vox_dual_stream_namespaced(code, "")
}

/// 64-permutation 1-pass Tabulation MinHash over sorted `u64` shingles.
#[must_use]
pub fn minhash_64(shingles: &[u64]) -> [u32; 64] {
    let mut sig = [u32::MAX; 64];
    let perms = &*MINHASH_PERMS;
    for &h in shingles {
        for p in 0..64 {
            let (m, a) = perms[p];
            let v = ((h.wrapping_mul(m).wrapping_add(a)) >> 32) as u32;
            if v < sig[p] {
                sig[p] = v;
            }
        }
    }
    sig
}

fn lsh_bands_16x4(sig: &[u32; 64]) -> [u64; 16] {
    let mut bands = [0u64; 16];
    for (b, slot) in bands.iter_mut().enumerate() {
        let base = b * 4;
        let mut bytes = [0u8; 17];
        bytes[0] = b as u8;
        for r in 0..4 {
            bytes[1 + r * 4..5 + r * 4].copy_from_slice(&sig[base + r].to_le_bytes());
        }
        *slot = xxh3_64(&bytes);
    }
    bands
}

/// Exact two-pointer Jaccard similarity over sorted, deduplicated `u64` slices (`O(|a| + |b|)`).
#[must_use]
pub fn exact_sorted_jaccard(a: &[u64], b: &[u64]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (mut i, mut j, mut inter) = (0usize, 0usize, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                inter += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    let union = a.len() + b.len() - inter;
    if union == 0 {
        1.0
    } else {
        inter as f64 / union as f64
    }
}

/// Extract normalized compiler diagnostic kind for `error_correction` deduplication keys.
#[must_use]
pub fn extract_diagnostic_kind(prompt: &str) -> String {
    for line in prompt.lines() {
        let t = line.trim();
        let diag = if let Some(rest) = t.strip_prefix("- ") {
            Some(rest)
        } else {
            t.find("Error:").map(|idx| &t[idx + "Error:".len()..])
        };
        if let Some(raw) = diag {
            let mut cleaned = String::with_capacity(raw.len());
            for tok in raw.split_whitespace() {
                let is_line_loc = tok == "line"
                    || tok.strip_prefix("line").is_some_and(|s| {
                        !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == ':')
                    });
                if is_line_loc || tok.chars().all(|c| c.is_ascii_digit() || c == ':') {
                    continue;
                }
                let norm: String = tok
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '/' | '@'))
                    .map(|c| c.to_ascii_lowercase())
                    .collect();
                if !norm.is_empty() {
                    if !cleaned.is_empty() {
                        cleaned.push('_');
                    }
                    cleaned.push_str(&norm);
                }
                if cleaned.len() >= 48 {
                    break;
                }
            }
            if !cleaned.is_empty() {
                return cleaned;
            }
        }
    }
    "generic_diag".to_string()
}

fn surface_word_trigrams(text: &str) -> Vec<u64> {
    let toks: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_')
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .collect();
    if toks.is_empty() {
        return Vec::new();
    }
    let k = 3.min(toks.len());
    let mut out: Vec<u64> = toks
        .windows(k)
        .map(|w| xxh3_64(w.join("\u{1f}").as_bytes()))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Mode-aware extraction of `(partition_key, structural_dual_stream)` for a `V7CorpusRow`.
#[must_use]
pub fn extract_row_structural_key(row: &V7CorpusRow) -> (String, VoxDualStream) {
    let cat = row.category.trim().to_ascii_lowercase();
    let fam = row.task_family.trim().to_ascii_lowercase();

    // 1. `<think>` traces (`vox_reasoning_*`): strictly key on prompt `.vox` program AST!
    if cat.starts_with("vox_reasoning") || (fam == "vox_reasoning" && cat != "reasoning_replay") {
        let prompt_blocks = extract_fenced_vox_blocks(&row.prompt);
        let code = prompt_blocks
            .last()
            .map(String::as_str)
            .unwrap_or(row.prompt.as_str());
        return (
            "vox_reasoning".to_string(),
            canonicalize_vox_dual_stream_namespaced(code, "vox_reasoning"),
        );
    }

    // 2. `error_correction`: key on `(diagnostic_kind, repaired_code_skeleton)`.
    if cat == "error_correction" || fam == "error_correction" || cat.ends_with("_error_fix") {
        let diag = extract_diagnostic_kind(&row.prompt);
        let resp_blocks = extract_fenced_vox_blocks(&row.response);
        let repaired = resp_blocks
            .last()
            .cloned()
            .unwrap_or_else(|| strip_single_fence(&row.response));
        let part = format!("error_correction:{diag}");
        return (
            part.clone(),
            canonicalize_vox_dual_stream_namespaced(&repaired, &part),
        );
    }

    // 3. Pure prose / JSON / math replay rows: word 5-gram fallback.
    if matches!(
        cat.as_str(),
        "reasoning_replay"
            | "math_replay"
            | "math_symbolic_replay"
            | "vox_docs_qa"
            | "vox_docs_idiom_qa"
            | "tool_selection"
            | "argument_generation"
    ) && !row.lane.eq_ignore_ascii_case("vox_codegen_strict")
    {
        let surf = format!("{}\n{}", row.prompt, row.response);
        let shingles = surface_word_trigrams(&surf);
        let hash = xxh3_128(surf.trim().as_bytes());
        return (
            format!("prose:{cat}"),
            VoxDualStream {
                stream_a_repr: Vec::new(),
                exact_skeleton_hash: hash,
                shingles,
                distinct_token_kinds: 1,
            },
        );
    }

    // 4. Direct / `<think> -> Vox code` codegen rows: strip `<think>...</think>` and fences.
    let post_think = if let Some(idx) = row.response.rfind("</think>") {
        &row.response[idx + "</think>".len()..]
    } else {
        row.response.as_str()
    };
    let blocks = extract_fenced_vox_blocks(post_think);
    let code = blocks
        .last()
        .cloned()
        .unwrap_or_else(|| strip_single_fence(post_think));
    let part = format!("codegen:{cat}");
    (
        part.clone(),
        canonicalize_vox_dual_stream_namespaced(&code, &part),
    )
}

/// Greedy Farthest-Point Sampling (FPS) selecting `k_max` surface-diverse indices from `members`.
fn select_fps_representatives(
    members: &[usize],
    k_max: usize,
    tiers: &[OriginTier],
    streams: &[VoxDualStream],
    surf_3grams: &[Vec<u64>],
    seed: u64,
) -> Vec<usize> {
    if members.len() <= k_max {
        return members.to_vec();
    }
    let mut selected: Vec<usize> = members
        .iter()
        .copied()
        .filter(|&idx| tiers[idx] == OriginTier::ProtectedUncapped)
        .collect();

    if selected.is_empty() {
        let s0 = *members
            .iter()
            .max_by_key(|&&idx| {
                let tie = xxh3_64_with_seed(&idx.to_le_bytes(), seed);
                (tiers[idx], streams[idx].distinct_token_kinds, tie)
            })
            .expect("non-empty cluster");
        selected.push(s0);
    }
    if selected.len() >= k_max {
        return selected;
    }

    let mut is_sel: HashSet<usize> = selected.iter().copied().collect();
    let mut min_dist: Vec<f64> = members
        .iter()
        .map(|&idx| {
            selected
                .iter()
                .map(|&s| 1.0 - exact_sorted_jaccard(&surf_3grams[idx], &surf_3grams[s]))
                .fold(f64::INFINITY, f64::min)
        })
        .collect();

    while selected.len() < k_max {
        let mut best_pos = None;
        let mut best_score = (-1.0_f64, OriginTier::CompileSynthetic, 0u64);
        for (pos, &idx) in members.iter().enumerate() {
            if is_sel.contains(&idx) {
                continue;
            }
            let tie = xxh3_64_with_seed(&idx.to_le_bytes(), seed);
            let cand = (min_dist[pos], tiers[idx], tie);
            if cand > best_score {
                best_score = cand;
                best_pos = Some(pos);
            }
        }
        let Some(chosen_pos) = best_pos else { break };
        let chosen_idx = members[chosen_pos];
        is_sel.insert(chosen_idx);
        selected.push(chosen_idx);
        for (pos, &idx) in members.iter().enumerate() {
            if !is_sel.contains(&idx) {
                let d = 1.0 - exact_sorted_jaccard(&surf_3grams[idx], &surf_3grams[chosen_idx]);
                if d < min_dist[pos] {
                    min_dist[pos] = d;
                }
            }
        }
    }
    selected
}

/// Deduplicate and cluster-cap `V7CorpusRow` items deterministically on CPU.
#[must_use]
pub fn deduplicate_v7_rows(
    rows: &[V7CorpusRow],
    cfg: &StructuralDedupConfig,
) -> (Vec<V7CorpusRow>, StructuralDedupReport) {
    let mut report = StructuralDedupReport {
        input_rows: rows.len(),
        ..Default::default()
    };

    // Pass 0: remove exact normalized `(prompt, response)` duplicates.
    let mut seen_exact: HashSet<u128> = HashSet::with_capacity(rows.len());
    let mut unique_rows: Vec<&V7CorpusRow> = Vec::with_capacity(rows.len());
    for row in rows {
        let key = format!("{}\u{0}{}", row.prompt.trim(), row.response.trim());
        if seen_exact.insert(xxh3_128(key.as_bytes())) {
            unique_rows.push(row);
        } else {
            report.exact_byte_dups_dropped += 1;
        }
    }

    let n = unique_rows.len();
    let tiers: Vec<OriginTier> = unique_rows
        .iter()
        .map(|r| classify_origin_tier(r))
        .collect();
    let mut partitions: Vec<String> = Vec::with_capacity(n);
    let mut streams: Vec<VoxDualStream> = Vec::with_capacity(n);
    let mut surf_3grams: Vec<Vec<u64>> = Vec::with_capacity(n);

    for row in &unique_rows {
        let (part, dual) = extract_row_structural_key(row);
        partitions.push(part);
        streams.push(dual);
        surf_3grams.push(surface_word_trigrams(&format!(
            "{}\n{}",
            row.prompt, row.response
        )));
    }

    // Stage 1: Group exact Stream A skeleton hashes within each mode/category partition.
    let mut skeleton_groups: BTreeMap<(String, u128), Vec<usize>> = BTreeMap::new();
    for idx in 0..n {
        skeleton_groups
            .entry((partitions[idx].clone(), streams[idx].exact_skeleton_hash))
            .or_default()
            .push(idx);
    }

    // Order skeleton groups deterministically (highest tier first, largest group first).
    let mut ordered_groups: Vec<(String, usize, Vec<usize>)> = skeleton_groups
        .into_iter()
        .map(|((part, _), members)| {
            let rep = *members
                .iter()
                .max_by_key(|&&i| (tiers[i], streams[i].distinct_token_kinds, usize::MAX - i))
                .expect("non-empty group");
            (part, rep, members)
        })
        .collect();
    ordered_groups.sort_by_key(|(part, rep, members)| {
        (
            std::cmp::Reverse(tiers[*rep]),
            std::cmp::Reverse(members.len()),
            part.clone(),
            *rep,
        )
    });

    // Stage 2: 64-perm Tabulation MinHash + 16x4 LSH confirmed by exact Jaccard >= 0.72 vs medoid.
    struct Cluster {
        medoid: usize,
        members: Vec<usize>,
    }
    let mut clusters: Vec<Cluster> = Vec::new();
    let mut lsh_buckets: HashMap<(String, u8, u64), Vec<usize>> = HashMap::new();

    for (part, rep, members) in ordered_groups {
        let sig = minhash_64(&streams[rep].shingles);
        let bands = lsh_bands_16x4(&sig);
        let mut candidate_clusters: Vec<usize> = Vec::new();
        for (b, &bh) in bands.iter().enumerate() {
            if let Some(c_ids) = lsh_buckets.get(&(part.clone(), b as u8, bh)) {
                candidate_clusters.extend_from_slice(c_ids);
            }
        }
        candidate_clusters.sort_unstable();
        candidate_clusters.dedup();

        let mut best_cid: Option<(usize, f64)> = None;
        for cid in candidate_clusters {
            let med = clusters[cid].medoid;
            let jac = exact_sorted_jaccard(&streams[rep].shingles, &streams[med].shingles);
            if jac >= cfg.structural_jaccard_threshold
                && best_cid.is_none_or(|(_, best_j)| jac > best_j)
            {
                best_cid = Some((cid, jac));
            }
        }

        if let Some((cid, _)) = best_cid {
            clusters[cid].members.extend(members);
        } else {
            let cid = clusters.len();
            for (b, &bh) in bands.iter().enumerate() {
                lsh_buckets
                    .entry((part.clone(), b as u8, bh))
                    .or_default()
                    .push(cid);
            }
            clusters.push(Cluster {
                medoid: rep,
                members,
            });
        }
    }

    report.clusters_formed = clusters.len();

    // Stage 3: Tier-aware cluster caps + surface 3-gram Greedy FPS selection.
    let mut keep_flags = vec![false; n];
    for cluster in &clusters {
        let protected_count = cluster
            .members
            .iter()
            .filter(|&&i| tiers[i] == OriginTier::ProtectedUncapped)
            .count();
        let top_non_protected = cluster
            .members
            .iter()
            .filter(|&&i| tiers[i] != OriginTier::ProtectedUncapped)
            .map(|&i| tiers[i])
            .max();

        let total_cap = match top_non_protected {
            None => protected_count,
            Some(OriginTier::DistilledOrRepair) => protected_count.max(8),
            Some(OriginTier::ExecSynthetic) => {
                let synth_cap = logarithmic_cluster_cap(cluster.members.len());
                protected_count.max(synth_cap)
            }
            Some(OriginTier::CompileSynthetic) => {
                if protected_count > 0 {
                    protected_count
                } else {
                    2.min(cluster.members.len())
                }
            }
            Some(OriginTier::ProtectedUncapped) => unreachable!(),
        };

        let chosen = select_fps_representatives(
            &cluster.members,
            total_cap,
            &tiers,
            &streams,
            &surf_3grams,
            cfg.seed,
        );
        report.synthetic_clones_pruned += cluster.members.len().saturating_sub(chosen.len());
        for idx in chosen {
            keep_flags[idx] = true;
        }
    }

    let mut out = Vec::new();
    for (idx, row) in unique_rows.into_iter().enumerate() {
        if keep_flags[idx] {
            *report.kept_by_origin.entry(row.origin.clone()).or_insert(0) += 1;
            out.push(row.clone());
        }
    }
    report.output_rows = out.len();
    (out, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_row(
        id: &str,
        category: &str,
        origin: &str,
        response_mode: &str,
        task_family: &str,
        prompt: &str,
        response: &str,
    ) -> V7CorpusRow {
        V7CorpusRow {
            id: id.to_string(),
            category: category.to_string(),
            origin: origin.to_string(),
            response_mode: response_mode.to_string(),
            lane: "vox_codegen".to_string(),
            task_family: task_family.to_string(),
            source: String::new(),
            prompt: prompt.to_string(),
            response: response.to_string(),
            think_tokens_est: 0,
            construct_tags: vec!["fn".to_string()],
            rating: 5,
            difficulty: Some(3),
            mix_weight: 1.0,
            test_harness: None,
            training_eligible: true,
        }
    }

    #[test]
    fn real_rover_nav_and_delim_depth_parametric_clones_collapse_with_fps() {
        let mut rows = Vec::new();
        // 55 real `rover_nav` clones mirroring v94_synth_exec.rs lines 1734-1750.
        for idx in 0..55 {
            let bound = 4 + (idx as i64 % 6);
            let mode = idx % 2;
            let fname = format!("rover_nav_{idx}_b{bound}");
            let prompt = format!(
                "Implement `{fname}(cmds)` on `[-{bound}, {bound}]` returning mode {mode}."
            );
            let code = format!(
                "fn bound_{idx}(v: int) to int {{\n    if v < -{bound} {{ return -{bound} }}\n    if v > {bound} {{ return {bound} }}\n    return v\n}}\n\nfn {fname}(cmds: list[str]) to int {{\n    let mut x: int = 0\n    let mut y: int = 0\n    for c in cmds {{\n        let ps: list[str] = c.split(\":\")\n        if c.trim() == \"HOME\" {{ x = 0 y = 0 }} else {{ x = bound_{idx}(x + ps.len()) }}\n    }}\n    if {mode} == 0 {{ return x + y }}\n    return x\n}}"
            );
            rows.push(make_row(
                &fname,
                "state_machine",
                "v94_synth_exec_verified",
                "code_only",
                "vox_codegen",
                &prompt,
                &code,
            ));
        }

        // 55 real `delim_depth` clones mirroring v94_synth_exec.rs lines 1957-1970.
        let pairs = [("(", ")"), ("[", "]"), ("{", "}"), ("<", ">"), ("(", "]")];
        for idx in 0..55 {
            let (o, c) = pairs[idx % pairs.len()];
            let bonus = (idx as i64 % 5) + 1;
            let fname = format!("delim_depth_{idx}");
            let prompt = format!("Implement `{fname}(text)` balancing `{o}` and `{c}` +{bonus}.");
            let code = format!(
                "fn {fname}(text: str) to int {{\n    let mut depth: int = 0\n    let mut max_d: int = 0\n    for ch in text.chars() {{\n        if ch == \"{o}\" {{ depth = depth + 1 if depth > max_d {{ max_d = depth }} }} else if ch == \"{c}\" {{ depth = depth - 1 if depth < 0 {{ return -1 }} }}\n    }}\n    if depth != 0 {{ return -1 }}\n    return max_d + {bonus}\n}}"
            );
            rows.push(make_row(
                &fname,
                "string_parsing",
                "v94_synth_exec_verified",
                "code_only",
                "vox_codegen",
                &prompt,
                &code,
            ));
        }

        let s0 = canonicalize_vox_dual_stream(&rows[0].response);
        let s1 = canonicalize_vox_dual_stream(&rows[1].response);
        assert_eq!(s0.exact_skeleton_hash, s1.exact_skeleton_hash);
        assert!(s0.stream_a_repr.iter().any(|t| t == "$id_0"));
        assert!(s0.stream_a_repr.iter().any(|t| t == "$INT"));
        assert!(s0.stream_a_repr.iter().any(|t| t == "split"));

        let (kept, rep) = deduplicate_v7_rows(&rows, &StructuralDedupConfig::default());
        // Each 55-clone family caps at min(4, 1 + floor(log2(55))) = 4 => 8 total kept!
        assert_eq!(rep.clusters_formed, 2);
        assert_eq!(kept.len(), 8);
        assert_eq!(rep.synthetic_clones_pruned, 102);
    }

    #[test]
    fn think_boilerplate_preserved_across_distinct_prompt_asts_and_replay_uncapped() {
        let shared_think = "<think>\nI will follow the code literally and not rely on what the function names suggest.\nI will execute the program statement by statement, writing every intermediate value.\nCheck pass: verified final return value matches literal trace. ✓\n</think>\n\n42";
        let r1 = make_row(
            "t1",
            "vox_reasoning_literal_debug",
            "synthetic",
            "reasoning_trace",
            "vox_reasoning",
            "Trace:\n```vox\nfn f(n: int) to int { let mut s: int = 0 for i in range(0, n) { s = s + i } return s }\nfn main() to int { return f(5) }\n```",
            shared_think,
        );
        let r2 = make_row(
            "t2",
            "vox_reasoning_literal_debug",
            "synthetic",
            "reasoning_trace",
            "vox_reasoning",
            "Trace:\n```vox\ntype Op = | Add(x: int) | Neg\nfn apply(op: Op) to int { match op { Add(x) => x, Neg => -1 } }\nfn main() to int { return apply(Add(42)) }\n```",
            shared_think,
        );
        // 10 reasoning_replay rows + 6 human rows sharing structure must stay 100% uncapped.
        let mut rows = vec![r1, r2];
        for k in 0..10 {
            rows.push(make_row(
                &format!("replay_{k}"),
                "reasoning_replay",
                "reasoning_replay",
                "reasoning_trace",
                "vox_reasoning",
                &format!("Box {k} has {} apples in {} crates.", k + 12, k + 3),
                &format!(
                    "<think>\nMultiply {} * {}.\n</think>\n\n{}",
                    k + 12,
                    k + 3,
                    (k + 12) * (k + 3)
                ),
            ));
        }
        for k in 0..6 {
            rows.push(make_row(
                &format!("hum_{k}"),
                "function",
                "humaneval_vox_training_eligible",
                "code_only",
                "vox_codegen",
                &format!("Human task {k}"),
                &format!("fn h_{k}(n: int) to int {{ return n + {k} }}"),
            ));
        }
        let (kept, _) = deduplicate_v7_rows(&rows, &StructuralDedupConfig::default());
        assert_eq!(
            kept.len(),
            rows.len(),
            "distinct <think> ASTs + replay + humaneval must survive"
        );
    }

    #[test]
    fn error_correction_preserves_distinct_diagnostics_on_same_repaired_fn() {
        let fixed = "fn add_one(x: int) to int {\n    return x + 1\n}";
        let e1 = make_row(
            "ec1",
            "error_correction",
            "synthetic",
            "code_only",
            "error_correction",
            "The compiler reports:\n- line 1: Invalid keyword 'fun'\n```vox\nfun add_one(x: int) to int { return x + 1 }\n```",
            fixed,
        );
        let e2 = make_row(
            "ec2",
            "error_correction",
            "synthetic",
            "code_only",
            "error_correction",
            "The compiler reports:\n- line 2: Type mismatch expected int found str\n```vox\nfn add_one(x: int) to int { return \"bad\" }\n```",
            fixed,
        );
        let (kept, _) = deduplicate_v7_rows(&[e1, e2], &StructuralDedupConfig::default());
        assert_eq!(
            kept.len(),
            2,
            "distinct compiler fixes on same base fn must be kept"
        );
        let k_lin = extract_diagnostic_kind("- line 14:2: expected linear type across 3 lines");
        assert!(k_lin.contains("linear"), "got: {k_lin}");
        assert!(k_lin.contains("lines"), "got: {k_lin}");
        assert!(!k_lin.starts_with("line_14"), "got: {k_lin}");
    }
}
