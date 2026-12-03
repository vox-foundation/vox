//! Extended curated >=120 self-contained `std`-only Rust 2024 programming tasks (`RUST-05` v2).
//!
//! Focuses on exact parameter/return type fidelity, ownership and borrowing, generic trait bounds,
//! explicit `std::collections` imports, Rust 2024 idioms, and boundary/overflow cases.
//! Strictly disjoint from all frozen held-out evaluation suites.

use super::bank::CuratedRustTask;

macro_rules! task {
    ($id:expr, $fam:expr, $prompt:expr, $sig:expr, $code:expr, $tests:expr) => {
        CuratedRustTask {
            id: $id,
            family: $fam,
            prompt: $prompt,
            signature: $sig,
            impl_code: $code,
            test_code: $tests,
        }
    };
}

/// Return the extended 120 curated standalone Rust 2024 tasks across 12 families.
pub fn extended_rust_2024_tasks() -> Vec<CuratedRustTask> {
    let mut all = Vec::with_capacity(128);
    all.extend_from_slice(OWNERSHIP_AND_BORROWING);
    all.extend_from_slice(NUMERIC_PRECISION);
    all.extend_from_slice(ITERATOR_ADAPTERS);
    all.extend_from_slice(ERROR_RECOVERY);
    all.extend_from_slice(RUST_2024_IDIOMS);
    all.extend_from_slice(COLLECTIONS_ORDER);
    all.extend_from_slice(COMBINATORICS_NUM);
    all.extend_from_slice(PARSING_GRAMMAR);
    all.extend_from_slice(TRAIT_GENERICS);
    all.extend_from_slice(TREE_TRIE_DS);
    all.extend_from_slice(STATE_MACHINE_SIM);
    all.extend_from_slice(MATRIX_GRID_ALGOS);
    all
}

// ============================================================================
// 1. ownership_borrowing (difficulty = 2)
// ============================================================================
const OWNERSHIP_AND_BORROWING: &[CuratedRustTask] = &[
    task!(
        "rv98x_001_split_pair_owned",
        "ownership_borrowing",
        "Split `text` on the first occurrence of `delim` and return owned trimmed `(left, right)` strings, or `None` if `delim` is absent.",
        "pub fn split_trimmed_pair(text: &str, delim: char) -> Option<(String, String)>",
        r#"pub fn split_trimmed_pair(text: &str, delim: char) -> Option<(String, String)> {
    let (left, right) = text.split_once(delim)?;
    Some((left.trim().to_string(), right.trim().to_string()))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_trimmed_pair(" k = v = 1 ", '='), Some(("k".into(), "v = 1".into()))); assert_eq!(split_trimmed_pair("abc", '='), None); } }"#
    ),
    task!(
        "rv98x_002_borrow_or_default",
        "ownership_borrowing",
        "Return a borrowed slice to the longest string in `items`, or `fallback` if `items` is empty; break length ties in favor of the earlier element.",
        "pub fn longest_or_fallback<'a>(items: &'a [String], fallback: &'a str) -> &'a str",
        r#"pub fn longest_or_fallback<'a>(items: &'a [String], fallback: &'a str) -> &'a str {
    let mut best: Option<&'a str> = None;
    for s in items {
        let cur = s.as_str();
        if best.is_none_or(|b| cur.len() > b.len()) {
            best = Some(cur);
        }
    }
    best.unwrap_or(fallback)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let v = vec!["ab".into(), "cde".into(), "fgh".into()]; assert_eq!(longest_or_fallback(&v, "none"), "cde"); assert_eq!(longest_or_fallback(&[], "none"), "none"); } }"#
    ),
    task!(
        "rv98x_003_cow_replace_tabs",
        "ownership_borrowing",
        "Expand each `'\\t'` in `line` to `spaces` ASCII space characters using `Cow<'_, str>` so lines without tabs do not allocate.",
        "pub fn expand_tabs(line: &str, spaces: usize) -> std::borrow::Cow<'_, str>",
        r#"use std::borrow::Cow;

pub fn expand_tabs(line: &str, spaces: usize) -> Cow<'_, str> {
    if !line.contains('\t') {
        return Cow::Borrowed(line);
    }
    let pad = " ".repeat(spaces);
    Cow::Owned(line.replace('\t', &pad))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; use std::borrow::Cow; #[test] fn t() { assert!(matches!(expand_tabs("plain", 4), Cow::Borrowed("plain"))); assert_eq!(expand_tabs("a\tb", 2), "a  b"); } }"#
    ),
    task!(
        "rv98x_004_dedup_preserve_order",
        "ownership_borrowing",
        "Deduplicate `items` in-place while preserving the first occurrence of every element.",
        "pub fn dedup_keep_first<T: Eq + std::hash::Hash + Clone>(items: &mut Vec<T>)",
        r#"use std::collections::HashSet;
use std::hash::Hash;

pub fn dedup_keep_first<T: Eq + Hash + Clone>(items: &mut Vec<T>) {
    let mut seen = HashSet::with_capacity(items.len());
    items.retain(|item| seen.insert(item.clone()));
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut v = vec![3, 1, 3, 2, 1, 4]; dedup_keep_first(&mut v); assert_eq!(v, vec![3, 1, 2, 4]); } }"#
    ),
    task!(
        "rv98x_005_take_matching_prefix",
        "ownership_borrowing",
        "Drain and return all leading elements from `items` that satisfy `pred`, leaving the remainder in `items`.",
        "pub fn drain_prefix_while<T>(items: &mut Vec<T>, mut pred: impl FnMut(&T) -> bool) -> Vec<T>",
        r#"pub fn drain_prefix_while<T>(items: &mut Vec<T>, mut pred: impl FnMut(&T) -> bool) -> Vec<T> {
    let cut = items
        .iter()
        .position(|x| !pred(x))
        .unwrap_or(items.len());
    items.drain(..cut).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut v = vec![2, 4, 6, 7, 8]; let taken = drain_prefix_while(&mut v, |x| x % 2 == 0); assert_eq!(taken, vec![2, 4, 6]); assert_eq!(v, vec![7, 8]); } }"#
    ),
    task!(
        "rv98x_006_swap_remove_matching",
        "ownership_borrowing",
        "Move all elements matching `pred` out of `pool` into a returned `Vec<T>`, keeping the relative order of remaining elements in `pool`.",
        "pub fn extract_matching<T>(pool: &mut Vec<T>, mut pred: impl FnMut(&T) -> bool) -> Vec<T>",
        r#"pub fn extract_matching<T>(pool: &mut Vec<T>, mut pred: impl FnMut(&T) -> bool) -> Vec<T> {
    let mut extracted = Vec::new();
    let old = std::mem::take(pool);
    for item in old {
        if pred(&item) {
            extracted.push(item);
        } else {
            pool.push(item);
        }
    }
    extracted
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut p = vec![1, 2, 3, 4, 5]; let evens = extract_matching(&mut p, |x| x % 2 == 0); assert_eq!(evens, vec![2, 4]); assert_eq!(p, vec![1, 3, 5]); } }"#
    ),
    task!(
        "rv98x_007_index_mut_disjoint",
        "ownership_borrowing",
        "Swap elements at indices `i` and `j` if both are within bounds, returning `true` if the indices were valid.",
        "pub fn checked_swap<T>(slice: &mut [T], i: usize, j: usize) -> bool",
        r#"pub fn checked_swap<T>(slice: &mut [T], i: usize, j: usize) -> bool {
    if i >= slice.len() || j >= slice.len() {
        return false;
    }
    slice.swap(i, j);
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut a = [10, 20, 30]; assert!(checked_swap(&mut a, 0, 2)); assert_eq!(a, [30, 20, 10]); assert!(!checked_swap(&mut a, 1, 5)); } }"#
    ),
    task!(
        "rv98x_008_join_borrowed_refs",
        "ownership_borrowing",
        "Join non-empty trimmed slices from `parts` with `sep`, avoiding intermediate `Vec<String>` clones.",
        "pub fn join_non_empty(parts: &[&str], sep: &str) -> String",
        r#"pub fn join_non_empty(parts: &[&str], sep: &str) -> String {
    let mut out = String::new();
    for raw in parts {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str(sep);
        }
        out.push_str(trimmed);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(join_non_empty(&["  a ", "", "  ", "b\n"], "::"), "a::b"); assert_eq!(join_non_empty(&[" "], ","), ""); } }"#
    ),
    task!(
        "rv98x_009_entry_or_insert_counter",
        "ownership_borrowing",
        "Append each `key` to an entry's vector in `index` if not already present (case-sensitive), preserving insertion order per bucket.",
        "pub fn add_unique_tag(index: &mut std::collections::HashMap<String, Vec<String>>, bucket: &str, tag: &str) -> bool",
        r#"use std::collections::HashMap;

pub fn add_unique_tag(
    index: &mut HashMap<String, Vec<String>>,
    bucket: &str,
    tag: &str,
) -> bool {
    let list = index.entry(bucket.to_string()).or_default();
    if list.iter().any(|existing| existing == tag) {
        return false;
    }
    list.push(tag.to_string());
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; use std::collections::HashMap; #[test] fn t() { let mut m = HashMap::new(); assert!(add_unique_tag(&mut m, "a", "x")); assert!(!add_unique_tag(&mut m, "a", "x")); assert!(add_unique_tag(&mut m, "a", "y")); assert_eq!(m["a"], vec!["x", "y"]); } }"#
    ),
    task!(
        "rv98x_010_split_first_last_borrowed",
        "ownership_borrowing",
        "Return references `(first, last)` to the boundary elements of `slice`, or `None` if `slice` is empty (when length is 1, both point to that element).",
        "pub fn ends_of<T>(slice: &[T]) -> Option<(&T, &T)>",
        r#"pub fn ends_of<T>(slice: &[T]) -> Option<(&T, &T)> {
    Some((slice.first()?, slice.last()?))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(ends_of::<i32>(&[]), None); assert_eq!(ends_of(&[7]), Some((&7, &7))); assert_eq!(ends_of(&[1, 2, 3]), Some((&1, &3))); } }"#
    ),
];

// ============================================================================
// 2. numeric_precision (difficulty = 2)
// ============================================================================
const NUMERIC_PRECISION: &[CuratedRustTask] = &[
    task!(
        "rv98x_011_checked_weighted_avg",
        "numeric_precision",
        "Compute the integer floor weighted average `sum(val * weight) / sum(weight)` over `(i64, u64)` pairs using `i128` accumulation, returning `None` if total weight is 0 or overflow occurs.",
        "pub fn weighted_floor_avg(samples: &[(i64, u64)]) -> Option<i64>",
        r#"pub fn weighted_floor_avg(samples: &[(i64, u64)]) -> Option<i64> {
    let mut num: i128 = 0;
    let mut den: i128 = 0;
    for &(v, w) in samples {
        let wi = i128::from(w);
        num = num.checked_add(i128::from(v).checked_mul(wi)?)?;
        den = den.checked_add(wi)?;
    }
    if den == 0 {
        return None;
    }
    i64::try_from(num.div_euclid(den)).ok()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(weighted_floor_avg(&[(10, 1), (20, 3)]), Some(17)); assert_eq!(weighted_floor_avg(&[(-5, 2), (0, 2)]), Some(-3)); assert_eq!(weighted_floor_avg(&[(5, 0)]), None); } }"#
    ),
    task!(
        "rv98x_012_saturating_dot_product",
        "numeric_precision",
        "Compute the dot product of equal-length `&[i32]` slices into `i64` without overflow; return `None` if their lengths differ.",
        "pub fn dot_product_i64(a: &[i32], b: &[i32]) -> Option<i64>",
        r#"pub fn dot_product_i64(a: &[i32], b: &[i32]) -> Option<i64> {
    if a.len() != b.len() {
        return None;
    }
    let mut acc: i64 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        acc = acc.checked_add(i64::from(x) * i64::from(y))?;
    }
    Some(acc)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(dot_product_i64(&[1, -2, 3], &[4, 5, 6]), Some(12)); assert_eq!(dot_product_i64(&[1], &[]), None); } }"#
    ),
    task!(
        "rv98x_013_ceil_div_u64",
        "numeric_precision",
        "Compute `ceil(a / b)` for `u64` without intermediate `a + b - 1` overflow, returning `None` when `b == 0`.",
        "pub fn checked_ceil_div(a: u64, b: u64) -> Option<u64>",
        r#"pub fn checked_ceil_div(a: u64, b: u64) -> Option<u64> {
    if b == 0 {
        return None;
    }
    Some(a / b + u64::from(!a.is_multiple_of(b)))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_ceil_div(0, 5), Some(0)); assert_eq!(checked_ceil_div(10, 5), Some(2)); assert_eq!(checked_ceil_div(11, 5), Some(3)); assert_eq!(checked_ceil_div(u64::MAX, 2), Some((u64::MAX / 2) + 1)); assert_eq!(checked_ceil_div(1, 0), None); } }"#
    ),
    task!(
        "rv98x_014_clamp_f64_finite",
        "numeric_precision",
        "Normalize a finite `value` from `[min, max]` into `[0.0, 1.0]`, returning `None` if any input is non-finite or `min >= max`.",
        "pub fn normalize_unit(value: f64, min: f64, max: f64) -> Option<f64>",
        r#"pub fn normalize_unit(value: f64, min: f64, max: f64) -> Option<f64> {
    if !value.is_finite() || !min.is_finite() || !max.is_finite() || min >= max {
        return None;
    }
    Some(((value - min) / (max - min)).clamp(0.0, 1.0))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(normalize_unit(5.0, 0.0, 10.0), Some(0.5)); assert_eq!(normalize_unit(15.0, 0.0, 10.0), Some(1.0)); assert_eq!(normalize_unit(f64::NAN, 0.0, 10.0), None); assert_eq!(normalize_unit(1.0, 5.0, 5.0), None); } }"#
    ),
    task!(
        "rv98x_015_nearest_multiple",
        "numeric_precision",
        "Round `n` up to the smallest multiple of `step` (`>= n`) using checked arithmetic; if `step == 0`, return `Some(n)`.",
        "pub fn round_up_multiple(n: u64, step: u64) -> Option<u64>",
        r#"pub fn round_up_multiple(n: u64, step: u64) -> Option<u64> {
    if step == 0 {
        return Some(n);
    }
    let rem = n % step;
    if rem == 0 {
        Some(n)
    } else {
        n.checked_add(step - rem)
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(round_up_multiple(14, 5), Some(15)); assert_eq!(round_up_multiple(15, 5), Some(15)); assert_eq!(round_up_multiple(u64::MAX, 4), None); assert_eq!(round_up_multiple(7, 0), Some(7)); } }"#
    ),
    task!(
        "rv98x_016_abs_diff_sum",
        "numeric_precision",
        "Return the sum of absolute pairwise differences `|a[i] - b[i]|` across two `i64` slices up to their shorter length without signed overflow.",
        "pub fn l1_distance_u128(a: &[i64], b: &[i64]) -> u128",
        r#"pub fn l1_distance_u128(a: &[i64], b: &[i64]) -> u128 {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| u128::from(x.abs_diff(y)))
        .sum()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(l1_distance_u128(&[i64::MIN], &[i64::MAX]), u128::from(u64::MAX)); assert_eq!(l1_distance_u128(&[1, 5], &[4, 2, 99]), 6); } }"#
    ),
    task!(
        "rv98x_017_bps_ratio",
        "numeric_precision",
        "Convert a `part / total` fraction to rounded-down basis points (`0..=10_000`), clamping `part > total` to `10_000` and returning `0` when `total == 0`.",
        "pub fn ratio_bps(part: u64, total: u64) -> u16",
        r#"pub fn ratio_bps(part: u64, total: u64) -> u16 {
    if total == 0 {
        return 0;
    }
    let clamped = part.min(total);
    let bps = (u128::from(clamped) * 10_000) / u128::from(total);
    bps as u16
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(ratio_bps(1, 4), 2500); assert_eq!(ratio_bps(50, 10), 10_000); assert_eq!(ratio_bps(1, 0), 0); } }"#
    ),
    task!(
        "rv98x_018_midpoint_i64",
        "numeric_precision",
        "Compute the exact floor midpoint `(a + b) / 2` for two `i64` values without overflow.",
        "pub fn floor_midpoint(a: i64, b: i64) -> i64",
        r#"pub fn floor_midpoint(a: i64, b: i64) -> i64 {
    (i128::from(a) + i128::from(b)).div_euclid(2) as i64
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(floor_midpoint(i64::MAX, i64::MAX), i64::MAX); assert_eq!(floor_midpoint(i64::MIN, i64::MIN), i64::MIN); assert_eq!(floor_midpoint(-3, 0), -2); } }"#
    ),
    task!(
        "rv98x_019_percentile_nearest_rank",
        "numeric_precision",
        "Compute the nearest-rank `p`-th percentile (`p` clamped to `1..=100`) from an unsorted `i64` slice; return `None` if empty.",
        "pub fn percentile_rank(values: &[i64], p: u8) -> Option<i64>",
        r#"pub fn percentile_rank(values: &[i64], p: u8) -> Option<i64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let pct = usize::from(p.clamp(1, 100));
    let rank_one_based = (pct * sorted.len()).div_ceil(100).max(1);
    Some(sorted[rank_one_based - 1])
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(percentile_rank(&[], 50), None); assert_eq!(percentile_rank(&[50, 10, 40, 20, 30], 95), Some(50)); assert_eq!(percentile_rank(&[50, 10, 40, 20, 30], 40), Some(20)); } }"#
    ),
    task!(
        "rv98x_020_prefix_saturating_sum",
        "numeric_precision",
        "Return a vector of saturating cumulative sums for `nums: &[i64]`.",
        "pub fn saturating_prefix_sums(nums: &[i64]) -> Vec<i64>",
        r#"pub fn saturating_prefix_sums(nums: &[i64]) -> Vec<i64> {
    let mut acc: i64 = 0;
    nums.iter()
        .map(|&x| {
            acc = acc.saturating_add(x);
            acc
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(saturating_prefix_sums(&[i64::MAX, 5, -10]), vec![i64::MAX, i64::MAX, i64::MAX - 10]); } }"#
    ),
];

// ============================================================================
// 3. iterator_adapters (difficulty = 2)
// ============================================================================
const ITERATOR_ADAPTERS: &[CuratedRustTask] = &[
    task!(
        "rv98x_021_chunk_maxes",
        "iterator_adapters",
        "Divide `nums` into contiguous chunks of size `chunk_size` (last chunk may be shorter) and return the maximum of each chunk; return empty `Vec` if `chunk_size == 0`.",
        "pub fn chunk_maxima(nums: &[i32], chunk_size: usize) -> Vec<i32>",
        r#"pub fn chunk_maxima(nums: &[i32], chunk_size: usize) -> Vec<i32> {
    if chunk_size == 0 || nums.is_empty() {
        return Vec::new();
    }
    nums.chunks(chunk_size)
        .filter_map(|c| c.iter().copied().max())
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(chunk_maxima(&[3, 1, 4, 1, 5], 2), vec![3, 4, 5]); assert_eq!(chunk_maxima(&[1, 2], 0), Vec::<i32>::new()); } }"#
    ),
    task!(
        "rv98x_022_run_length_encode",
        "iterator_adapters",
        "Run-length encode consecutive equal items from `slice` as `(item, count)` pairs.",
        "pub fn rle_encode<T: Eq + Clone>(slice: &[T]) -> Vec<(T, usize)>",
        r#"pub fn rle_encode<T: Eq + Clone>(slice: &[T]) -> Vec<(T, usize)> {
    let mut out: Vec<(T, usize)> = Vec::new();
    for item in slice {
        if let Some((last, count)) = out.last_mut()
            && *last == *item
        {
            *count += 1;
        } else {
            out.push((item.clone(), 1));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(rle_encode(&['a', 'a', 'b', 'a']), vec![('a', 2), ('b', 1), ('a', 1)]); assert!(rle_encode::<i32>(&[]).is_empty()); } }"#
    ),
    task!(
        "rv98x_023_count_transitions",
        "iterator_adapters",
        "Count how many times adjacent elements in `slice` change value.",
        "pub fn count_value_changes<T: PartialEq>(slice: &[T]) -> usize",
        r#"pub fn count_value_changes<T: PartialEq>(slice: &[T]) -> usize {
    slice.windows(2).filter(|w| w[0] != w[1]).count()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_value_changes(&[1, 1, 2, 2, 2, 1]), 2); assert_eq!(count_value_changes(&[5]), 0); } }"#
    ),
    task!(
        "rv98x_024_zip_longest_sum",
        "iterator_adapters",
        "Sum corresponding elements of `a` and `b` using `i64` arithmetic, treating missing positions in the shorter slice as `0`.",
        "pub fn pairwise_sum_longest(a: &[i32], b: &[i32]) -> Vec<i64>",
        r#"pub fn pairwise_sum_longest(a: &[i32], b: &[i32]) -> Vec<i64> {
    let len = a.len().max(b.len());
    (0..len)
        .map(|i| {
            let av = a.get(i).copied().map_or(0, i64::from);
            let bv = b.get(i).copied().map_or(0, i64::from);
            av + bv
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(pairwise_sum_longest(&[1, 2, 3], &[10]), vec![11, 2, 3]); } }"#
    ),
    task!(
        "rv98x_025_partition_positive_negative",
        "iterator_adapters",
        "Partition `nums` into `(non_negative, negative)` vectors while preserving relative order in each bucket.",
        "pub fn split_sign(nums: &[i32]) -> (Vec<i32>, Vec<i32>)",
        r#"pub fn split_sign(nums: &[i32]) -> (Vec<i32>, Vec<i32>) {
    nums.iter().copied().partition(|&x| x >= 0)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_sign(&[-2, 0, 5, -1, 3]), (vec![0, 5, 3], vec![-2, -1])); } }"#
    ),
    task!(
        "rv98x_026_enumerate_peaks",
        "iterator_adapters",
        "Return sorted 0-based indices of all strict local maxima in `nums` (strictly greater than both left and right neighbors).",
        "pub fn strict_peak_indices(nums: &[i64]) -> Vec<usize>",
        r#"pub fn strict_peak_indices(nums: &[i64]) -> Vec<usize> {
    if nums.len() < 3 {
        return Vec::new();
    }
    nums.windows(3)
        .enumerate()
        .filter_map(|(i, w)| (w[1] > w[0] && w[1] > w[2]).then_some(i + 1))
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(strict_peak_indices(&[1, 3, 2, 5, 5, 4, 6, 1]), vec![1, 6]); assert!(strict_peak_indices(&[1, 2]).is_empty()); } }"#
    ),
    task!(
        "rv98x_027_flatten_nonempty_lines",
        "iterator_adapters",
        "Given multiline text, return `(1_based_line_no, trimmed_line)` for each non-empty trimmed line.",
        "pub fn numbered_nonempty_lines(text: &str) -> Vec<(usize, &str)>",
        r#"pub fn numbered_nonempty_lines(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .filter_map(|(idx, line)| {
            let trimmed = line.trim();
            (!trimmed.is_empty()).then_some((idx + 1, trimmed))
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(numbered_nonempty_lines(" a\n\n  b \n"), vec![(1, "a"), (3, "b")]); } }"#
    ),
    task!(
        "rv98x_028_all_distinct_window",
        "iterator_adapters",
        "Find the starting index of the first contiguous window of length `k` where all elements are pairwise distinct; return `None` if `k == 0`, `k > slice.len()`, or none exists.",
        "pub fn first_distinct_window<T: Eq + std::hash::Hash>(slice: &[T], k: usize) -> Option<usize>",
        r#"use std::collections::HashSet;
use std::hash::Hash;

pub fn first_distinct_window<T: Eq + Hash>(slice: &[T], k: usize) -> Option<usize> {
    if k == 0 || k > slice.len() {
        return None;
    }
    slice.windows(k).position(|w| {
        let mut seen = HashSet::with_capacity(k);
        w.iter().all(|item| seen.insert(item))
    })
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(first_distinct_window(&[1, 2, 1, 3, 4], 3), Some(1)); assert_eq!(first_distinct_window(&[1, 1, 1], 2), None); assert_eq!(first_distinct_window(&[1, 2], 0), None); } }"#
    ),
    task!(
        "rv98x_029_interleave_slices",
        "iterator_adapters",
        "Interleave elements from `a` and `b` strictly alternating, then append any leftover tail from the longer slice.",
        "pub fn interleave_vecs<T: Clone>(a: &[T], b: &[T]) -> Vec<T>",
        r#"pub fn interleave_vecs<T: Clone>(a: &[T], b: &[T]) -> Vec<T> {
    let min_len = a.len().min(b.len());
    let mut out = Vec::with_capacity(a.len() + b.len());
    for i in 0..min_len {
        out.push(a[i].clone());
        out.push(b[i].clone());
    }
    out.extend_from_slice(&a[min_len..]);
    out.extend_from_slice(&b[min_len..]);
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(interleave_vecs(&[1, 3], &[2, 4, 5, 6]), vec![1, 2, 3, 4, 5, 6]); } }"#
    ),
    task!(
        "rv98x_030_running_min_max",
        "iterator_adapters",
        "Compute the running `(min_so_far, max_so_far)` pair at each position of `nums`.",
        "pub fn running_bounds(nums: &[i64]) -> Vec<(i64, i64)>",
        r#"pub fn running_bounds(nums: &[i64]) -> Vec<(i64, i64)> {
    let mut out = Vec::with_capacity(nums.len());
    let mut cur: Option<(i64, i64)> = None;
    for &x in nums {
        let next = match cur {
            Some((lo, hi)) => (lo.min(x), hi.max(x)),
            None => (x, x),
        };
        cur = Some(next);
        out.push(next);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(running_bounds(&[4, 2, 7, 1]), vec![(4, 4), (2, 4), (2, 7), (1, 7)]); assert!(running_bounds(&[]).is_empty()); } }"#
    ),
];

// ============================================================================
// 4. error_recovery (difficulty = 2)
// ============================================================================
const ERROR_RECOVERY: &[CuratedRustTask] = &[
    task!(
        "rv98x_031_parse_csv_ints_partition",
        "error_recovery",
        "Parse comma-separated `i64` tokens from `input` (ignoring empty trimmed segments). Return `(parsed_values, invalid_tokens)` without failing on bad tokens.",
        "pub fn parse_ints_lenient(input: &str) -> (Vec<i64>, Vec<String>)",
        r#"pub fn parse_ints_lenient(input: &str) -> (Vec<i64>, Vec<String>) {
    let mut good = Vec::new();
    let mut bad = Vec::new();
    for raw in input.split(',') {
        let tok = raw.trim();
        if tok.is_empty() {
            continue;
        }
        match tok.parse::<i64>() {
            Ok(v) => good.push(v),
            Err(_) => bad.push(tok.to_string()),
        }
    }
    (good, bad)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_ints_lenient("10, foo, -3, , 99"), (vec![10, -3, 99], vec!["foo".to_string()])); } }"#
    ),
    task!(
        "rv98x_032_parse_port_range",
        "error_recovery",
        "Parse either a single port (`\"8080\"`) or inclusive range (`\"8000-8010\"`) into `(u16, u16)` (`start <= end`, non-zero ports). Return `Err` with context on invalid syntax or inverted range.",
        "pub fn parse_port_range(spec: &str) -> Result<(u16, u16), String>",
        r#"pub fn parse_port_range(spec: &str) -> Result<(u16, u16), String> {
    let s = spec.trim();
    if s.is_empty() {
        return Err("empty port spec".to_string());
    }
    let (a, b) = match s.split_once('-') {
        Some((l, r)) => (
            l.trim().parse::<u16>().map_err(|e| format!("bad start port: {e}"))?,
            r.trim().parse::<u16>().map_err(|e| format!("bad end port: {e}"))?,
        ),
        None => {
            let p = s.parse::<u16>().map_err(|e| format!("bad port: {e}"))?;
            (p, p)
        }
    };
    if a == 0 || b == 0 {
        return Err("port 0 is not allowed".to_string());
    }
    if a > b {
        return Err(format!("inverted port range {a}..={b}"));
    }
    Ok((a, b))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_port_range("80"), Ok((80, 80))); assert_eq!(parse_port_range("8000-8010"), Ok((8000, 8010))); assert!(parse_port_range("8010-8000").is_err()); assert!(parse_port_range("0").is_err()); } }"#
    ),
    task!(
        "rv98x_033_parse_duration_ms",
        "error_recovery",
        "Parse a non-negative integer duration ending in `ms`, `s`, `m`, or `h` into milliseconds (`u64`), returning an error string on unknown unit, overflow, or invalid number.",
        "pub fn parse_duration_ms(raw: &str) -> Result<u64, String>",
        r#"pub fn parse_duration_ms(raw: &str) -> Result<u64, String> {
    let s = raw.trim();
    let (num_str, mult) = if let Some(n) = s.strip_suffix("ms") {
        (n, 1u64)
    } else if let Some(n) = s.strip_suffix('s') {
        (n, 1_000)
    } else if let Some(n) = s.strip_suffix('m') {
        (n, 60_000)
    } else if let Some(n) = s.strip_suffix('h') {
        (n, 3_600_000)
    } else {
        return Err(format!("missing/unknown unit in '{s}'"));
    };
    let val: u64 = num_str.trim().parse().map_err(|e| format!("invalid number: {e}"))?;
    val.checked_mul(mult).ok_or_else(|| "duration overflow".to_string())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_duration_ms("250ms"), Ok(250)); assert_eq!(parse_duration_ms("3s"), Ok(3000)); assert_eq!(parse_duration_ms("2m"), Ok(120_000)); assert!(parse_duration_ms("10d").is_err()); } }"#
    ),
    task!(
        "rv98x_034_parse_bool_strict",
        "error_recovery",
        "Parse ASCII boolean literals (`true`/`false`/`1`/`0`/`yes`/`no`, case-insensitive) into `Result<bool, String>`.",
        "pub fn parse_bool_flag(raw: &str) -> Result<bool, String>",
        r#"pub fn parse_bool_flag(raw: &str) -> Result<bool, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Ok(true),
        "false" | "0" | "no" | "off" => Ok(false),
        other => Err(format!("invalid bool flag: '{other}'")),
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_bool_flag(" YES "), Ok(true)); assert_eq!(parse_bool_flag("0"), Ok(false)); assert!(parse_bool_flag("maybe").is_err()); } }"#
    ),
    task!(
        "rv98x_035_validate_unique_nonempty_ids",
        "error_recovery",
        "Validate that every string in `ids` is non-empty, ASCII alphanumeric/underscore/hyphen only, and unique; return all validated strings or the first error reason.",
        "pub fn validate_ids(ids: &[&str]) -> Result<Vec<String>, String>",
        r#"use std::collections::HashSet;

pub fn validate_ids(ids: &[&str]) -> Result<Vec<String>, String> {
    let mut seen = HashSet::with_capacity(ids.len());
    let mut out = Vec::with_capacity(ids.len());
    for &raw in ids {
        if raw.is_empty() {
            return Err("empty id".to_string());
        }
        if !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(format!("invalid characters in id '{raw}'"));
        }
        if !seen.insert(raw) {
            return Err(format!("duplicate id '{raw}'"));
        }
        out.push(raw.to_string());
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(validate_ids(&["a_1", "b-2"]), Ok(vec!["a_1".into(), "b-2".into()])); assert!(validate_ids(&["a", "a"]).is_err()); assert!(validate_ids(&["bad space"]).is_err()); } }"#
    ),
    task!(
        "rv98x_036_collect_first_error_or_all",
        "error_recovery",
        "Apply fallible parser `f` to every item in `inputs`, returning all parsed results or the `(0-based index, error)` of the first failure.",
        "pub fn map_all_indexed<T, U, E>(inputs: &[T], mut f: impl FnMut(&T) -> Result<U, E>) -> Result<Vec<U>, (usize, E)>",
        r#"pub fn map_all_indexed<T, U, E>(
    inputs: &[T],
    mut f: impl FnMut(&T) -> Result<U, E>,
) -> Result<Vec<U>, (usize, E)> {
    let mut out = Vec::with_capacity(inputs.len());
    for (i, item) in inputs.iter().enumerate() {
        match f(item) {
            Ok(val) => out.push(val),
            Err(err) => return Err((i, err)),
        }
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(map_all_indexed(&["1", "x", "3"], |s| s.parse::<i32>().map_err(|_| "nan")), Err((1, "nan"))); assert_eq!(map_all_indexed(&["1", "2"], |s| s.parse::<i32>()), Ok(vec![1, 2])); } }"#
    ),
    task!(
        "rv98x_037_parse_key_value_lines",
        "error_recovery",
        "Parse `KEY=VALUE` config lines into a `BTreeMap<String, String>`, skipping empty lines and `#` comment lines; reject missing `=`, empty keys, or duplicate keys.",
        "pub fn parse_kv_strict(text: &str) -> Result<std::collections::BTreeMap<String, String>, String>",
        r#"use std::collections::BTreeMap;

pub fn parse_kv_strict(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!("line {}: missing '='", idx + 1));
        };
        let key = k.trim();
        if key.is_empty() {
            return Err(format!("line {}: empty key", idx + 1));
        }
        if map.contains_key(key) {
            return Err(format!("line {}: duplicate key '{key}'", idx + 1));
        }
        map.insert(key.to_string(), v.trim().to_string());
    }
    Ok(map)
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = parse_kv_strict("# c\nhost = localhost\nport=8080\n").unwrap(); assert_eq!(m["host"], "localhost"); assert!(parse_kv_strict("a=1\na=2").is_err()); } }"##
    ),
    task!(
        "rv98x_038_safe_slice_subrange",
        "error_recovery",
        "Return `&slice[start..start + len]` as `Option<&[T]>` using checked arithmetic so out-of-bounds or overflow never panics.",
        "pub fn safe_subslice<T>(slice: &[T], start: usize, len: usize) -> Option<&[T]>",
        r#"pub fn safe_subslice<T>(slice: &[T], start: usize, len: usize) -> Option<&[T]> {
    let end = start.checked_add(len)?;
    slice.get(start..end)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(safe_subslice(&[10, 20, 30, 40], 1, 2), Some(&[20, 30][..])); assert_eq!(safe_subslice(&[1, 2], usize::MAX, 2), None); } }"#
    ),
    task!(
        "rv98x_039_parse_semicolon_bytes",
        "error_recovery",
        "Parse a colon-delimited hex byte string (`\"0a:ff:10\"`) into `Vec<u8>`, requiring each segment to be exactly 2 hex digits.",
        "pub fn parse_hex_mac(raw: &str) -> Result<Vec<u8>, String>",
        r#"pub fn parse_hex_mac(raw: &str) -> Result<Vec<u8>, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("empty hex sequence".to_string());
    }
    let mut bytes = Vec::new();
    for part in s.split(':') {
        if part.len() != 2 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("invalid hex octet '{part}'"));
        }
        let b = u8::from_str_radix(part, 16).map_err(|e| e.to_string())?;
        bytes.push(b);
    }
    Ok(bytes)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_hex_mac("0a:FF:10"), Ok(vec![0x0a, 0xff, 0x10])); assert!(parse_hex_mac("a:10").is_err()); assert!(parse_hex_mac("").is_err()); } }"#
    ),
    task!(
        "rv98x_040_retry_budget_step",
        "error_recovery",
        "Simulate applying `attempts` where each `Some(val)` succeeds immediately and returns `Ok((attempt_1_based, val))`; if all are `None`, return `Err(\"exhausted\")`.",
        "pub fn first_success_attempt<T>(attempts: &[Option<T>]) -> Result<(usize, &T), &'static str>",
        r#"pub fn first_success_attempt<T>(attempts: &[Option<T>]) -> Result<(usize, &T), &'static str> {
    for (idx, slot) in attempts.iter().enumerate() {
        if let Some(val) = slot {
            return Ok((idx + 1, val));
        }
    }
    Err("exhausted")
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(first_success_attempt(&[None, Some("ok"), Some("later")]), Ok((2, &"ok"))); assert_eq!(first_success_attempt::<i32>(&[None]), Err("exhausted")); } }"#
    ),
];

// ============================================================================
// 5. rust_2024_idioms (difficulty = 3)
// ============================================================================
const RUST_2024_IDIOMS: &[CuratedRustTask] = &[
    task!(
        "rv98x_041_let_chain_parse_pair",
        "rust_2024_idioms",
        "Using Rust 2024 `if let` chains, parse `\"x,y\"` where both `x` and `y` are `i32` in `[-1000, 1000]`, returning `Some((x, y))` or `None`.",
        "pub fn parse_bounded_point(raw: &str) -> Option<(i32, i32)>",
        r#"pub fn parse_bounded_point(raw: &str) -> Option<(i32, i32)> {
    if let Some((lx, ly)) = raw.trim().split_once(',')
        && let Ok(x) = lx.trim().parse::<i32>()
        && let Ok(y) = ly.trim().parse::<i32>()
        && (-1000..=1000).contains(&x)
        && (-1000..=1000).contains(&y)
    {
        Some((x, y))
    } else {
        None
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_bounded_point(" 12 , -34 "), Some((12, -34))); assert_eq!(parse_bounded_point("1001,0"), None); } }"#
    ),
    task!(
        "rv98x_042_extract_if_retain_sum",
        "rust_2024_idioms",
        "Using slice/Vec methods, remove all elements in `items` strictly less than `threshold` and return the sum of the removed elements as `i64`.",
        "pub fn prune_below_threshold(items: &mut Vec<i32>, threshold: i32) -> i64",
        r#"pub fn prune_below_threshold(items: &mut Vec<i32>, threshold: i32) -> i64 {
    let removed_sum: i64 = items
        .extract_if(.., |x| *x < threshold)
        .map(i64::from)
        .sum();
    removed_sum
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut v = vec![5, -2, 10, 3, -1]; assert_eq!(prune_below_threshold(&mut v, 4), 0); assert_eq!(v, vec![5, 10]); } }"#
    ),
    task!(
        "rv98x_043_slice_chunk_exact_sums",
        "rust_2024_idioms",
        "Return a tuple `(exact_chunk_sums, remainder_sum)` after splitting `nums` into exact chunks of size `k` (return `(Vec::new(), 0)` when `k == 0`).",
        "pub fn exact_chunk_sums(nums: &[i64], k: usize) -> (Vec<i64>, i64)",
        r#"pub fn exact_chunk_sums(nums: &[i64], k: usize) -> (Vec<i64>, i64) {
    if k == 0 {
        return (Vec::new(), 0);
    }
    let chunks = nums.chunks_exact(k);
    let rem_sum: i64 = chunks.remainder().iter().copied().sum();
    let sums = chunks.map(|c| c.iter().copied().sum()).collect();
    (sums, rem_sum)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(exact_chunk_sums(&[1, 2, 3, 4, 5], 2), (vec![3, 7], 5)); assert_eq!(exact_chunk_sums(&[1, 2], 0), (vec![], 0)); } }"#
    ),
    task!(
        "rv98x_044_match_ergonomics_nested",
        "rust_2024_idioms",
        "Find the sum of all `Some(v)` entries inside `grid: &[Vec<Option<i32>>]` where `v` is positive.",
        "pub fn sum_positive_options(grid: &[Vec<Option<i32>>]) -> i64",
        r#"pub fn sum_positive_options(grid: &[Vec<Option<i32>>]) -> i64 {
    let mut total: i64 = 0;
    for row in grid {
        for cell in row {
            if let Some(v) = cell
                && *v > 0
            {
                total += i64::from(*v);
            }
        }
    }
    total
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let g = vec![vec![Some(3), None, Some(-4)], vec![Some(7)]]; assert_eq!(sum_positive_options(&g), 10); } }"#
    ),
    task!(
        "rv98x_045_binary_search_partition_point",
        "rust_2024_idioms",
        "Count how many values in sorted ascending slice `sorted` lie inside the closed interval `[low, high]` using `partition_point` in O(log n).",
        "pub fn count_in_sorted_range(sorted: &[i64], low: i64, high: i64) -> usize",
        r#"pub fn count_in_sorted_range(sorted: &[i64], low: i64, high: i64) -> usize {
    if low > high {
        return 0;
    }
    let start = sorted.partition_point(|&x| x < low);
    let end = sorted.partition_point(|&x| x <= high);
    end.saturating_sub(start)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_in_sorted_range(&[1, 3, 3, 5, 8, 10], 3, 8), 4); assert_eq!(count_in_sorted_range(&[1, 2], 5, 3), 0); } }"#
    ),
    task!(
        "rv98x_046_once_lock_lazy_primes",
        "rust_2024_idioms",
        "Filter `nums` to keep only numbers that are congruent to `rem` modulo `modulus` (if `modulus == 0`, return empty `Vec`).",
        "pub fn filter_congruent(nums: &[i64], rem: i64, modulus: i64) -> Vec<i64>",
        r#"pub fn filter_congruent(nums: &[i64], rem: i64, modulus: i64) -> Vec<i64> {
    if modulus == 0 {
        return Vec::new();
    }
    let target = rem.rem_euclid(modulus.abs());
    let m = modulus.abs();
    nums.iter()
        .copied()
        .filter(|&x| x.rem_euclid(m) == target)
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(filter_congruent(&[-1, 2, 5, 6], 2, 3), vec![-1, 2, 5]); assert!(filter_congruent(&[1, 2], 0, 0).is_empty()); } }"#
    ),
    task!(
        "rv98x_047_try_fold_product",
        "rust_2024_idioms",
        "Multiply all elements of `nums` using `try_fold` and `checked_mul`, returning `None` on `i64` overflow (`Some(1)` for empty slice).",
        "pub fn checked_product(nums: &[i64]) -> Option<i64>",
        r#"pub fn checked_product(nums: &[i64]) -> Option<i64> {
    nums.iter().try_fold(1i64, |acc, &x| acc.checked_mul(x))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_product(&[2, 3, -4]), Some(-24)); assert_eq!(checked_product(&[]), Some(1)); assert_eq!(checked_product(&[i64::MAX, 2]), None); } }"#
    ),
    task!(
        "rv98x_048_array_windows_monotonic",
        "rust_2024_idioms",
        "Check whether `nums` is strictly increasing OR strictly decreasing (sequences of length `<= 1` return `true`).",
        "pub fn is_strictly_monotonic(nums: &[i64]) -> bool",
        r#"pub fn is_strictly_monotonic(nums: &[i64]) -> bool {
    let inc = nums.array_windows::<2>().all(|[a, b]| a < b);
    let dec = nums.array_windows::<2>().all(|[a, b]| a > b);
    inc || dec
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(is_strictly_monotonic(&[1, 3, 9])); assert!(is_strictly_monotonic(&[9, 4, 1])); assert!(!is_strictly_monotonic(&[1, 2, 2])); assert!(is_strictly_monotonic(&[42])); } }"#
    ),
    task!(
        "rv98x_049_slice_split_inclusive",
        "rust_2024_idioms",
        "Split `data` at each `0u8` terminator (retaining the `0u8` inside each segment) and return segments as `Vec<Vec<u8>>`.",
        "pub fn split_nul_frames(data: &[u8]) -> Vec<Vec<u8>>",
        r#"pub fn split_nul_frames(data: &[u8]) -> Vec<Vec<u8>> {
    data.split_inclusive(|&b| b == 0)
        .map(|seg| seg.to_vec())
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_nul_frames(&[1, 2, 0, 3, 0]), vec![vec![1, 2, 0], vec![3, 0]]); assert!(split_nul_frames(&[]).is_empty()); } }"#
    ),
    task!(
        "rv98x_050_from_fn_fib_iter",
        "rust_2024_idioms",
        "Generate the first `count` Fibonacci numbers starting with `0, 1` as `Vec<u64>` using `std::iter::from_fn`, stopping early on `u64` overflow.",
        "pub fn fibonacci_take_checked(count: usize) -> Vec<u64>",
        r#"pub fn fibonacci_take_checked(count: usize) -> Vec<u64> {
    let mut a = 0u64;
    let mut b = 1u64;
    let mut overflowed = false;
    std::iter::from_fn(|| {
        if overflowed {
            return None;
        }
        let cur = a;
        if let Some(next) = a.checked_add(b) {
            a = b;
            b = next;
        } else {
            a = b;
            overflowed = true;
        }
        Some(cur)
    })
    .take(count)
    .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(fibonacci_take_checked(7), vec![0, 1, 1, 2, 3, 5, 8]); assert!(fibonacci_take_checked(0).is_empty()); } }"#
    ),
];

// ============================================================================
// 6. collections_order (difficulty = 3)
// ============================================================================
const COLLECTIONS_ORDER: &[CuratedRustTask] = &[
    task!(
        "rv98x_051_top_k_frequent_lex",
        "collections_order",
        "Return the top `k` most frequent strings in `words`, sorting descending by frequency and ascending lexicographically on ties.",
        "pub fn top_k_words(words: &[&str], k: usize) -> Vec<(String, usize)>",
        r#"use std::collections::HashMap;

pub fn top_k_words(words: &[&str], k: usize) -> Vec<(String, usize)> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for &w in words {
        *counts.entry(w).or_insert(0) += 1;
    }
    let mut pairs: Vec<(String, usize)> = counts
        .into_iter()
        .map(|(w, c)| (w.to_string(), c))
        .collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    pairs.truncate(k);
    pairs
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(top_k_words(&["b", "a", "b", "a", "c"], 2), vec![("a".into(), 2), ("b".into(), 2)]); } }"#
    ),
    task!(
        "rv98x_052_sliding_window_deque_max",
        "collections_order",
        "Compute the maximum of every contiguous window of width `k` in `nums` in O(n) using `VecDeque`; return empty `Vec` if `k == 0` or `k > nums.len()`.",
        "pub fn sliding_max_k(nums: &[i64], k: usize) -> Vec<i64>",
        r#"use std::collections::VecDeque;

pub fn sliding_max_k(nums: &[i64], k: usize) -> Vec<i64> {
    if k == 0 || k > nums.len() {
        return Vec::new();
    }
    let mut dq: VecDeque<usize> = VecDeque::new();
    let mut out = Vec::with_capacity(nums.len() - k + 1);
    for (i, &val) in nums.iter().enumerate() {
        while let Some(&front) = dq.front()
            && front + k <= i
        {
            dq.pop_front();
        }
        while let Some(&back) = dq.back()
            && nums[back] <= val
        {
            dq.pop_back();
        }
        dq.push_back(i);
        if i + 1 >= k
            && let Some(&front) = dq.front()
        {
            out.push(nums[front]);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sliding_max_k(&[1, 3, -1, -3, 5, 3, 6, 7], 3), vec![3, 3, 5, 5, 6, 7]); assert!(sliding_max_k(&[1, 2], 3).is_empty()); } }"#
    ),
    task!(
        "rv98x_053_btreemap_range_sum",
        "collections_order",
        "Given sorted/unsorted `(key, value)` pairs where duplicate keys add their values, return the total sum of values whose keys fall in `[lo, hi]`.",
        "pub fn sum_in_key_range(entries: &[(i64, i64)], lo: i64, hi: i64) -> i64",
        r#"use std::collections::BTreeMap;

pub fn sum_in_key_range(entries: &[(i64, i64)], lo: i64, hi: i64) -> i64 {
    if lo > hi {
        return 0;
    }
    let mut tree: BTreeMap<i64, i64> = BTreeMap::new();
    for &(k, v) in entries {
        *tree.entry(k).or_insert(0) += v;
    }
    tree.range(lo..=hi).map(|(_, &v)| v).sum()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sum_in_key_range(&[(10, 5), (2, 1), (10, 3), (20, 9)], 5, 15), 8); assert_eq!(sum_in_key_range(&[(1, 2)], 5, 2), 0); } }"#
    ),
    task!(
        "rv98x_054_k_smallest_heap",
        "collections_order",
        "Return the `k` smallest numbers from `nums` in ascending order using a bounded `BinaryHeap`.",
        "pub fn k_smallest_sorted(nums: &[i64], k: usize) -> Vec<i64>",
        r#"use std::collections::BinaryHeap;

pub fn k_smallest_sorted(nums: &[i64], k: usize) -> Vec<i64> {
    if k == 0 || nums.is_empty() {
        return Vec::new();
    }
    let mut heap: BinaryHeap<i64> = BinaryHeap::with_capacity(k + 1);
    for &x in nums {
        heap.push(x);
        if heap.len() > k {
            heap.pop();
        }
    }
    heap.into_sorted_vec()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(k_smallest_sorted(&[9, 1, 5, 3, 7, 1], 3), vec![1, 1, 3]); assert!(k_smallest_sorted(&[1, 2], 0).is_empty()); } }"#
    ),
    task!(
        "rv98x_055_set_symmetric_diff_sorted",
        "collections_order",
        "Compute the sorted symmetric difference (`(A \\ B) union (B \\ A)`) of two `i32` slices without duplicates.",
        "pub fn sorted_sym_diff(a: &[i32], b: &[i32]) -> Vec<i32>",
        r#"use std::collections::BTreeSet;

pub fn sorted_sym_diff(a: &[i32], b: &[i32]) -> Vec<i32> {
    let sa: BTreeSet<i32> = a.iter().copied().collect();
    let sb: BTreeSet<i32> = b.iter().copied().collect();
    sa.symmetric_difference(&sb).copied().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sorted_sym_diff(&[3, 1, 2, 2], &[2, 4, 3]), vec![1, 4]); } }"#
    ),
    task!(
        "rv98x_056_lru_touch_history",
        "collections_order",
        "Simulate an LRU cache of capacity `cap`: given access keys in order, return the final keys ordered from most-recently-used to least-recently-used.",
        "pub fn lru_final_order(cap: usize, accesses: &[u64]) -> Vec<u64>",
        r#"use std::collections::VecDeque;

pub fn lru_final_order(cap: usize, accesses: &[u64]) -> Vec<u64> {
    if cap == 0 {
        return Vec::new();
    }
    let mut dq: VecDeque<u64> = VecDeque::with_capacity(cap);
    for &key in accesses {
        if let Some(pos) = dq.iter().position(|&x| x == key) {
            dq.remove(pos);
        } else if dq.len() == cap {
            dq.pop_back();
        }
        dq.push_front(key);
    }
    dq.into_iter().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(lru_final_order(3, &[1, 2, 3, 2, 4]), vec![4, 2, 3]); assert!(lru_final_order(0, &[1, 2]).is_empty()); } }"#
    ),
    task!(
        "rv98x_057_merge_k_sorted_slices",
        "collections_order",
        "Merge `lists` (each individually sorted ascending) into one sorted `Vec<i64>` using a min-heap (`Reverse`).",
        "pub fn merge_k_sorted(lists: &[Vec<i64>]) -> Vec<i64>",
        r#"use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub fn merge_k_sorted(lists: &[Vec<i64>]) -> Vec<i64> {
    let total: usize = lists.iter().map(Vec::len).sum();
    let mut out = Vec::with_capacity(total);
    let mut heap: BinaryHeap<Reverse<(i64, usize, usize)>> = BinaryHeap::new();
    for (li, list) in lists.iter().enumerate() {
        if let Some(&first) = list.first() {
            heap.push(Reverse((first, li, 0)));
        }
    }
    while let Some(Reverse((val, li, idx))) = heap.pop() {
        out.push(val);
        let next = idx + 1;
        if let Some(&nv) = lists[li].get(next) {
            heap.push(Reverse((nv, li, next)));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(merge_k_sorted(&[vec![1, 4, 5], vec![], vec![1, 3, 4], vec![2, 6]]), vec![1, 1, 2, 3, 4, 4, 5, 6]); } }"#
    ),
    task!(
        "rv98x_058_group_anagram_buckets",
        "collections_order",
        "Group strings into lowercase ASCII sorted-character anagram buckets; return buckets sorted by first element, with each bucket sorted ascending.",
        "pub fn group_anagrams(words: &[&str]) -> Vec<Vec<String>>",
        r#"use std::collections::BTreeMap;

pub fn group_anagrams(words: &[&str]) -> Vec<Vec<String>> {
    let mut map: BTreeMap<Vec<u8>, Vec<String>> = BTreeMap::new();
    for &w in words {
        let mut sig: Vec<u8> = w.bytes().map(|b| b.to_ascii_lowercase()).collect();
        sig.sort_unstable();
        map.entry(sig).or_default().push(w.to_string());
    }
    let mut groups: Vec<Vec<String>> = map
        .into_values()
        .map(|mut g| {
            g.sort();
            g
        })
        .collect();
    groups.sort_by(|a, b| a[0].cmp(&b[0]));
    groups
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(group_anagrams(&["eat", "tea", "tan", "ate", "nat", "bat"]), vec![vec!["ate", "eat", "tea"], vec!["bat"], vec!["nat", "tan"]]); } }"#
    ),
    task!(
        "rv98x_059_multiset_intersection",
        "collections_order",
        "Return the sorted multiset intersection of `a` and `b`, including each common value `min(count_a, count_b)` times.",
        "pub fn multiset_intersect(a: &[i32], b: &[i32]) -> Vec<i32>",
        r#"use std::collections::BTreeMap;

pub fn multiset_intersect(a: &[i32], b: &[i32]) -> Vec<i32> {
    let mut ca: BTreeMap<i32, usize> = BTreeMap::new();
    for &x in a {
        *ca.entry(x).or_insert(0) += 1;
    }
    let mut cb: BTreeMap<i32, usize> = BTreeMap::new();
    for &x in b {
        *cb.entry(x).or_insert(0) += 1;
    }
    let mut out = Vec::new();
    for (k, na) in ca {
        if let Some(&nb) = cb.get(&k) {
            let n = na.min(nb);
            out.extend(std::iter::repeat_n(k, n));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(multiset_intersect(&[4, 9, 5, 4], &[9, 4, 9, 8, 4]), vec![4, 4, 9]); } }"#
    ),
    task!(
        "rv98x_060_invert_index_sorted",
        "collections_order",
        "Given `(doc_id, words)` pairs, build an inverted index mapping each word to a sorted, deduplicated `Vec<u64>` of document IDs.",
        "pub fn build_inverted_index(docs: &[(u64, &[&str])]) -> std::collections::BTreeMap<String, Vec<u64>>",
        r#"use std::collections::{BTreeMap, BTreeSet};

pub fn build_inverted_index(docs: &[(u64, &[&str])]) -> BTreeMap<String, Vec<u64>> {
    let mut tmp: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    for &(doc_id, words) in docs {
        for &w in words {
            tmp.entry(w.to_string()).or_default().insert(doc_id);
        }
    }
    tmp.into_iter()
        .map(|(k, set)| (k, set.into_iter().collect()))
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let idx = build_inverted_index(&[(2, &["rust", "vox"]), (1, &["rust", "rust"])]); assert_eq!(idx["rust"], vec![1, 2]); assert_eq!(idx["vox"], vec![2]); } }"#
    ),
];

// ============================================================================
// 7. combinatorics_num (difficulty = 3)
// ============================================================================
const COMBINATORICS_NUM: &[CuratedRustTask] = &[
    task!(
        "rv98x_061_catalan_mod",
        "combinatorics_num",
        "Compute the `n`-th Catalan number modulo `1_000_000_007` using dynamic programming in O(n^2).",
        "pub fn catalan_mod(n: usize) -> u64",
        r#"pub fn catalan_mod(n: usize) -> u64 {
    const MOD: u128 = 1_000_000_007;
    let mut dp = vec![0u128; n + 1];
    dp[0] = 1;
    for i in 1..=n {
        let mut sum = 0u128;
        for j in 0..i {
            sum = (sum + dp[j] * dp[i - 1 - j]) % MOD;
        }
        dp[i] = sum;
    }
    dp[n] as u64
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(catalan_mod(0), 1); assert_eq!(catalan_mod(3), 5); assert_eq!(catalan_mod(5), 42); } }"#
    ),
    task!(
        "rv98x_062_power_set_indices",
        "combinatorics_num",
        "Generate all subsets of `nums` as `Vec<Vec<i32>>` in bitmask order `0..(1 << nums.len())`; assume `nums.len() <= 20`.",
        "pub fn all_subsets(nums: &[i32]) -> Vec<Vec<i32>>",
        r#"pub fn all_subsets(nums: &[i32]) -> Vec<Vec<i32>> {
    let total = 1usize << nums.len();
    let mut out = Vec::with_capacity(total);
    for mask in 0..total {
        let mut sub = Vec::new();
        for (i, &val) in nums.iter().enumerate() {
            if (mask & (1usize << i)) != 0 {
                sub.push(val);
            }
        }
        out.push(sub);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(all_subsets(&[1, 2]), vec![vec![], vec![1], vec![2], vec![1, 2]]); } }"#
    ),
    task!(
        "rv98x_063_k_combinations",
        "combinatorics_num",
        "Generate all `k`-element combinations of `0..n` in lexicographic order.",
        "pub fn index_combinations(n: usize, k: usize) -> Vec<Vec<usize>>",
        r#"pub fn index_combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    fn dfs(start: usize, n: usize, k: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == k {
            out.push(cur.clone());
            return;
        }
        let need = k - cur.len();
        if start + need > n {
            return;
        }
        for i in start..=(n - need) {
            cur.push(i);
            dfs(i + 1, n, k, cur, out);
            cur.pop();
        }
    }
    let mut out = Vec::new();
    let mut cur = Vec::with_capacity(k);
    dfs(0, n, k, &mut cur, &mut out);
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(index_combinations(4, 2), vec![vec![0,1], vec![0,2], vec![0,3], vec![1,2], vec![1,3], vec![2,3]]); assert!(index_combinations(2, 3).is_empty()); } }"#
    ),
    task!(
        "rv98x_064_derangements_mod",
        "combinatorics_num",
        "Return the number of derangements `!n` (permutations with no fixed points) modulo `1_000_000_007`.",
        "pub fn derangements_mod(n: usize) -> u64",
        r#"pub fn derangements_mod(n: usize) -> u64 {
    const MOD: u64 = 1_000_000_007;
    if n == 0 {
        return 1;
    }
    if n == 1 {
        return 0;
    }
    let mut d0 = 1u64;
    let mut d1 = 0u64;
    for i in 2..=n {
        let next = ((i as u64 - 1) * ((d0 + d1) % MOD)) % MOD;
        d0 = d1;
        d1 = next;
    }
    d1
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(derangements_mod(0), 1); assert_eq!(derangements_mod(2), 1); assert_eq!(derangements_mod(4), 9); assert_eq!(derangements_mod(5), 44); } }"#
    ),
    task!(
        "rv98x_065_unique_permutations",
        "combinatorics_num",
        "Generate all distinct permutations of `nums` in sorted lexicographical order.",
        "pub fn unique_permutations(nums: &[i32]) -> Vec<Vec<i32>>",
        r#"pub fn unique_permutations(nums: &[i32]) -> Vec<Vec<i32>> {
    fn dfs(sorted: &[i32], used: &mut [bool], cur: &mut Vec<i32>, out: &mut Vec<Vec<i32>>) {
        if cur.len() == sorted.len() {
            out.push(cur.clone());
            return;
        }
        for i in 0..sorted.len() {
            if used[i] || (i > 0 && sorted[i] == sorted[i - 1] && !used[i - 1]) {
                continue;
            }
            used[i] = true;
            cur.push(sorted[i]);
            dfs(sorted, used, cur, out);
            cur.pop();
            used[i] = false;
        }
    }
    let mut sorted = nums.to_vec();
    sorted.sort_unstable();
    let mut used = vec![false; sorted.len()];
    let mut cur = Vec::with_capacity(sorted.len());
    let mut out = Vec::new();
    dfs(&sorted, &mut used, &mut cur, &mut out);
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(unique_permutations(&[1, 2, 1]), vec![vec![1, 1, 2], vec![1, 2, 1], vec![2, 1, 1]]); } }"#
    ),
    task!(
        "rv98x_066_gray_code_n",
        "combinatorics_num",
        "Generate the `n`-bit binary reflected Gray code sequence (`0 <= n <= 16`) as `Vec<u32>`.",
        "pub fn gray_code(n: u32) -> Vec<u32>",
        r#"pub fn gray_code(n: u32) -> Vec<u32> {
    let len = 1u32 << n;
    (0..len).map(|i| i ^ (i >> 1)).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(gray_code(0), vec![0]); assert_eq!(gray_code(2), vec![0, 1, 3, 2]); assert_eq!(gray_code(3).len(), 8); } }"#
    ),
    task!(
        "rv98x_067_balanced_parens",
        "combinatorics_num",
        "Generate all strings of `n` well-formed parenthesis pairs in lexicographical order (`'('` before `')'`).",
        "pub fn generate_parens(n: usize) -> Vec<String>",
        r#"pub fn generate_parens(n: usize) -> Vec<String> {
    fn bt(open: usize, close: usize, n: usize, cur: &mut String, out: &mut Vec<String>) {
        if cur.len() == 2 * n {
            out.push(cur.clone());
            return;
        }
        if open < n {
            cur.push('(');
            bt(open + 1, close, n, cur, out);
            cur.pop();
        }
        if close < open {
            cur.push(')');
            bt(open, close + 1, n, cur, out);
            cur.pop();
        }
    }
    let mut out = Vec::new();
    let mut cur = String::with_capacity(2 * n);
    bt(0, 0, n, &mut cur, &mut out);
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(generate_parens(3), vec!["((()))", "(()())", "(())()", "()(())", "()()()"]); } }"#
    ),
    task!(
        "rv98x_068_integer_partition_count",
        "combinatorics_num",
        "Count the number of integer partitions of `n` using positive integers (order doesn't matter), modulo `1_000_000_007`.",
        "pub fn partition_count_mod(n: usize) -> u64",
        r#"pub fn partition_count_mod(n: usize) -> u64 {
    const MOD: u64 = 1_000_000_007;
    let mut dp = vec![0u64; n + 1];
    dp[0] = 1;
    for part in 1..=n {
        for sum in part..=n {
            dp[sum] = (dp[sum] + dp[sum - part]) % MOD;
        }
    }
    dp[n]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(partition_count_mod(0), 1); assert_eq!(partition_count_mod(5), 7); assert_eq!(partition_count_mod(10), 42); } }"#
    ),
    task!(
        "rv98x_069_stirling_second_mod",
        "combinatorics_num",
        "Compute Stirling number of the second kind `S(n, k)` (ways to partition `n` labeled items into `k` non-empty unlabeled subsets) modulo `1_000_000_007`.",
        "pub fn stirling_second_mod(n: usize, k: usize) -> u64",
        r#"pub fn stirling_second_mod(n: usize, k: usize) -> u64 {
    const MOD: u64 = 1_000_000_007;
    if n == 0 && k == 0 {
        return 1;
    }
    if k == 0 || k > n {
        return 0;
    }
    let mut dp = vec![0u64; k + 1];
    dp[0] = 1;
    for i in 1..=n {
        for j in (1..=i.min(k)).rev() {
            dp[j] = ((j as u64 * dp[j]) % MOD + dp[j - 1]) % MOD;
        }
        dp[0] = 0;
    }
    dp[k]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(stirling_second_mod(4, 2), 7); assert_eq!(stirling_second_mod(5, 3), 25); assert_eq!(stirling_second_mod(2, 5), 0); } }"#
    ),
    task!(
        "rv98x_070_totient_phi",
        "combinatorics_num",
        "Compute Euler's totient function `phi(n)` (count of integers in `1..=n` coprime to `n`, returning `0` when `n == 0`).",
        "pub fn euler_phi(mut n: u64) -> u64",
        r#"pub fn euler_phi(mut n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    let mut result = n;
    let mut p = 2u64;
    while p <= n / p {
        if n % p == 0 {
            while n % p == 0 {
                n /= p;
            }
            result -= result / p;
        }
        p += if p == 2 { 1 } else { 2 };
    }
    if n > 1 {
        result -= result / n;
    }
    result
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(euler_phi(0), 0); assert_eq!(euler_phi(1), 1); assert_eq!(euler_phi(9), 6); assert_eq!(euler_phi(12), 4); } }"#
    ),
];

// ============================================================================
// 8. parsing_grammar (difficulty = 3)
// ============================================================================
const PARSING_GRAMMAR: &[CuratedRustTask] = &[
    task!(
        "rv98x_071_eval_arith_precedence",
        "parsing_grammar",
        "Evaluate an integer expression containing `+`, `-`, `*`, `/` (truncating toward zero), parentheses, unary minus, and ASCII integers using recursive descent; return `Err` on syntax error, division by zero, or overflow.",
        "pub fn eval_expr(input: &str) -> Result<i64, String>",
        r#"pub fn eval_expr(input: &str) -> Result<i64, String> {
    fn peek(b: &[u8], i: &mut usize) -> Option<u8> {
        while *i < b.len() && b[*i].is_ascii_whitespace() { *i += 1; }
        b.get(*i).copied()
    }
    fn expr(b: &[u8], i: &mut usize) -> Result<i64, String> {
        let mut v = term(b, i)?;
        while let Some(op @ (b'+' | b'-')) = peek(b, i) {
            *i += 1;
            let r = term(b, i)?;
            v = (if op == b'+' { v.checked_add(r) } else { v.checked_sub(r) })
                .ok_or_else(|| "overflow".to_string())?;
        }
        Ok(v)
    }
    fn term(b: &[u8], i: &mut usize) -> Result<i64, String> {
        let mut v = factor(b, i)?;
        while let Some(op @ (b'*' | b'/')) = peek(b, i) {
            *i += 1;
            let r = factor(b, i)?;
            v = if op == b'*' {
                v.checked_mul(r).ok_or_else(|| "overflow".to_string())?
            } else {
                if r == 0 { return Err("division by zero".to_string()); }
                v.checked_div(r).ok_or_else(|| "overflow".to_string())?
            };
        }
        Ok(v)
    }
    fn factor(b: &[u8], i: &mut usize) -> Result<i64, String> {
        match peek(b, i) {
            Some(b'-') => { *i += 1; factor(b, i)?.checked_neg().ok_or_else(|| "overflow".to_string()) }
            Some(b'(') => {
                *i += 1;
                let v = expr(b, i)?;
                if peek(b, i) != Some(b')') { return Err("missing ')'".to_string()); }
                *i += 1;
                Ok(v)
            }
            Some(d) if d.is_ascii_digit() => {
                let s = *i;
                while *i < b.len() && b[*i].is_ascii_digit() { *i += 1; }
                std::str::from_utf8(&b[s..*i]).map_err(|e| e.to_string())?.parse::<i64>().map_err(|e| e.to_string())
            }
            _ => Err("unexpected token".to_string()),
        }
    }
    let b = input.as_bytes();
    let mut i = 0;
    let val = expr(b, &mut i)?;
    if peek(b, &mut i).is_some() { return Err("trailing tokens".to_string()); }
    Ok(val)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(eval_expr("2 + 3 * -(4 - 1)"), Ok(-7)); assert!(eval_expr("1 / 0").is_err()); assert!(eval_expr("(1 + 2").is_err()); } }"#
    ),
    task!(
        "rv98x_072_shunting_yard_rpn",
        "parsing_grammar",
        "Convert a space-separated infix expression of single-letter operands, `+`, `-`, `*`, `/`, `(`, `)` into space-separated Reverse Polish Notation (RPN).",
        "pub fn infix_to_rpn(expr: &str) -> Result<String, String>",
        r#"pub fn infix_to_rpn(expr: &str) -> Result<String, String> {
    fn prec(op: &str) -> Option<u8> {
        match op {
            "+" | "-" => Some(1),
            "*" | "/" => Some(2),
            _ => None,
        }
    }
    let mut out: Vec<String> = Vec::new();
    let mut ops: Vec<String> = Vec::new();
    for tok in expr.split_whitespace() {
        if let Some(p) = prec(tok) {
            while let Some(top) = ops.last()
                && let Some(tp) = prec(top)
                && tp >= p
            {
                out.push(ops.pop().expect("non-empty"));
            }
            ops.push(tok.to_string());
        } else if tok == "(" {
            ops.push(tok.to_string());
        } else if tok == ")" {
            let mut matched = false;
            while let Some(top) = ops.pop() {
                if top == "(" {
                    matched = true;
                    break;
                }
                out.push(top);
            }
            if !matched {
                return Err("unmatched ')'".to_string());
            }
        } else {
            out.push(tok.to_string());
        }
    }
    while let Some(top) = ops.pop() {
        if top == "(" {
            return Err("unclosed '('".to_string());
        }
        out.push(top);
    }
    Ok(out.join(" "))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(infix_to_rpn("a + b * ( c - d )"), Ok("a b c d - * +".to_string())); assert!(infix_to_rpn("( a + b").is_err()); } }"#
    ),
    task!(
        "rv98x_073_decode_quoted_csv_line",
        "parsing_grammar",
        "Parse one RFC-4180 CSV line (handling `\"\"` inside quoted fields) into `Result<Vec<String>, String>`.",
        "pub fn parse_csv_line(line: &str) -> Result<Vec<String>, String>",
        r#"pub fn parse_csv_line(line: &str) -> Result<Vec<String>, String> {
    let bytes = line.as_bytes();
    let mut fields = Vec::new();
    let mut i = 0usize;
    loop {
        if i <= bytes.len() && bytes.get(i) == Some(&b'"') {
            i += 1;
            let mut cell = Vec::new();
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'"' {
                    if bytes.get(i + 1) == Some(&b'"') {
                        cell.push(b'"');
                        i += 2;
                    } else {
                        i += 1;
                        closed = true;
                        break;
                    }
                } else {
                    cell.push(bytes[i]);
                    i += 1;
                }
            }
            if !closed {
                return Err("unclosed CSV quote".to_string());
            }
            fields.push(String::from_utf8(cell).map_err(|e| e.to_string())?);
            match bytes.get(i) {
                None => break,
                Some(&b',') => i += 1,
                Some(&c) => return Err(format!("unexpected byte {} after quote", c)),
            }
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b',' {
                if bytes[i] == b'"' {
                    return Err("unescaped quote in unquoted CSV cell".to_string());
                }
                i += 1;
            }
            fields.push(line[start..i].to_string());
            if i == bytes.len() {
                break;
            }
            i += 1;
        }
    }
    Ok(fields)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_csv_line("a,\"b,c\",\"d\"\"e\","), Ok(vec!["a".into(), "b,c".into(), "d\"e".into(), "".into()])); assert!(parse_csv_line("\"unclosed").is_err()); } }"#
    ),
    task!(
        "rv98x_074_ini_sections",
        "parsing_grammar",
        "Extract ordered INI `[section]` names from lines, ignoring `;` or `#` comments and blank lines; reject malformed/empty section headers or orphan keys before any section.",
        "pub fn parse_ini_sections(src: &str) -> Result<Vec<(String, Vec<(String, String)>)>, String>",
        r#"pub fn parse_ini_sections(src: &str) -> Result<Vec<(String, Vec<(String, String)>)>, String> {
    let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for (idx, raw) in src.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
                return Err(format!("line {}: malformed section header", idx + 1));
            };
            let sec = name.trim();
            if sec.is_empty() {
                return Err(format!("line {}: empty section name", idx + 1));
            }
            out.push((sec.to_string(), Vec::new()));
        } else {
            let Some((_, entries)) = out.last_mut() else {
                return Err(format!("line {}: key outside section", idx + 1));
            };
            let Some((k, v)) = line.split_once('=') else {
                return Err(format!("line {}: missing '='", idx + 1));
            };
            entries.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    Ok(out)
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let parsed = parse_ini_sections("; comment\n[server]\nhost = 127.0.0.1\n[db]\npool=8\n").unwrap(); assert_eq!(parsed.len(), 2); assert_eq!(parsed[0].0, "server"); assert_eq!(parsed[1].1[0], ("pool".into(), "8".into())); assert!(parse_ini_sections("orphan=1").is_err()); } }"##
    ),
    task!(
        "rv98x_075_roman_to_int",
        "parsing_grammar",
        "Parse a canonical Roman numeral string (`I,V,X,L,C,D,M`, `1..=3999`) or return `None` if invalid.",
        "pub fn parse_roman(s: &str) -> Option<u16>",
        r#"pub fn parse_roman(s: &str) -> Option<u16> {
    if s.is_empty() {
        return None;
    }
    fn val(b: u8) -> Option<u16> {
        match b {
            b'I' => Some(1),
            b'V' => Some(5),
            b'X' => Some(10),
            b'L' => Some(50),
            b'C' => Some(100),
            b'D' => Some(500),
            b'M' => Some(1000),
            _ => None,
        }
    }
    let bytes = s.as_bytes();
    let mut total = 0u16;
    for i in 0..bytes.len() {
        let cur = val(bytes[i])?;
        if i + 1 < bytes.len() {
            let next = val(bytes[i + 1])?;
            if cur < next {
                let valid_sub = matches!((cur, next), (1, 5) | (1, 10) | (10, 50) | (10, 100) | (100, 500) | (100, 1000));
                if !valid_sub {
                    return None;
                }
                total = total.checked_sub(cur).unwrap_or(0);
                continue;
            }
        }
        total += cur;
    }
    // Check basic canonical form by verifying simple subtraction doesn't miscount via a second pass:
    let mut out = 0u16;
    let mut i = 0;
    while i < bytes.len() {
        let cur = val(bytes[i])?;
        if i + 1 < bytes.len() && cur < val(bytes[i + 1])? {
            out += val(bytes[i + 1])? - cur;
            i += 2;
        } else {
            out += cur;
            i += 1;
        }
    }
    let _ = total;
    (1..=3999).contains(&out).then_some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_roman("MCMXCIV"), Some(1994)); assert_eq!(parse_roman("IX"), Some(9)); assert_eq!(parse_roman("IC"), None); assert_eq!(parse_roman(""), None); } }"#
    ),
    task!(
        "rv98x_076_percent_decode_utf8",
        "parsing_grammar",
        "Decode a URL percent-encoded string (`%XX` hex escapes, optionally treating `+` as space when `plus_as_space` is true), rejecting malformed escapes or invalid UTF-8.",
        "pub fn percent_decode(raw: &str, plus_as_space: bool) -> Result<String, String>",
        r#"pub fn percent_decode(raw: &str, plus_as_space: bool) -> Result<String, String> {
    let b = raw.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b'%' {
            if i + 2 >= b.len() {
                return Err("truncated % escape".to_string());
            }
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).map_err(|e| e.to_string())?;
            let byte = u8::from_str_radix(hex, 16).map_err(|e| format!("bad % hex '{hex}': {e}"))?;
            out.push(byte);
            i += 3;
        } else if plus_as_space && b[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|e| format!("invalid utf-8: {e}"))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(percent_decode("hello+world%21%20%F0%9F%A6%80", true), Ok("hello world! 🦀".to_string())); assert!(percent_decode("abc%2", false).is_err()); } }"#
    ),
    task!(
        "rv98x_077_semver_parse_cmp",
        "parsing_grammar",
        "Parse two `MAJOR.MINOR.PATCH` strings (each non-negative `u64` without leading zeros except `0`) and return their `Ordering` or `Err`.",
        "pub fn compare_semver(a: &str, b: &str) -> Result<std::cmp::Ordering, String>",
        r#"use std::cmp::Ordering;

pub fn compare_semver(a: &str, b: &str) -> Result<Ordering, String> {
    fn parse(s: &str) -> Result<(u64, u64, u64), String> {
        let parts: Vec<&str> = s.trim().split('.').collect();
        if parts.len() != 3 {
            return Err(format!("expected 3 components in '{s}'"));
        }
        let mut nums = [0u64; 3];
        for (i, p) in parts.into_iter().enumerate() {
            if p.is_empty() || (p.len() > 1 && p.starts_with('0')) {
                return Err(format!("invalid version component '{p}'"));
            }
            nums[i] = p.parse::<u64>().map_err(|e| e.to_string())?;
        }
        Ok((nums[0], nums[1], nums[2]))
    }
    Ok(parse(a)?.cmp(&parse(b)?))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; use std::cmp::Ordering; #[test] fn t() { assert_eq!(compare_semver("1.10.0", "1.2.9"), Ok(Ordering::Greater)); assert!(compare_semver("01.2.3", "1.2.3").is_err()); } }"#
    ),
    task!(
        "rv98x_078_balanced_multi_brackets",
        "parsing_grammar",
        "Verify whether brackets `()`, `[]`, `{}` are balanced while ignoring bracket characters that appear inside double-quoted `\"...\"` string literals (respecting `\\\"` and `\\\\`).",
        "pub fn brackets_balanced_outside_strings(src: &str) -> bool",
        r#"pub fn brackets_balanced_outside_strings(src: &str) -> bool {
    let mut stack: Vec<char> = Vec::new();
    let mut in_str = false;
    let mut escaped = false;
    for ch in src.chars() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '(' => stack.push(')'),
            '[' => stack.push(']'),
            '{' => stack.push('}'),
            ')' | ']' | '}' => {
                if stack.pop() != Some(ch) {
                    return false;
                }
            }
            _ => {}
        }
    }
    !in_str && stack.is_empty()
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(brackets_balanced_outside_strings(r#"fn f(s: &str) { let x = "[(("; }"#)); assert!(!brackets_balanced_outside_strings("fn f(] {}")); } }"##
    ),
    task!(
        "rv98x_079_tokenize_cli_args",
        "parsing_grammar",
        "Split a shell-like command line into arguments supporting single quotes, double quotes (with `\\\"`/`\\\\`), and backslash escapes outside quotes.",
        "pub fn split_shell_words(line: &str) -> Result<Vec<String>, String>",
        r#"pub fn split_shell_words(line: &str) -> Result<Vec<String>, String> {
    enum Mode { Normal, Single, Double }
    let mut mode = Mode::Normal;
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has_tok = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match mode {
            Mode::Normal => match c {
                c if c.is_whitespace() => {
                    if has_tok {
                        out.push(std::mem::take(&mut cur));
                        has_tok = false;
                    }
                }
                '\'' => { mode = Mode::Single; has_tok = true; }
                '"' => { mode = Mode::Double; has_tok = true; }
                '\\' => {
                    let esc = chars.next().ok_or_else(|| "dangling backslash".to_string())?;
                    cur.push(esc);
                    has_tok = true;
                }
                _ => { cur.push(c); has_tok = true; }
            },
            Mode::Single => {
                if c == '\'' { mode = Mode::Normal; } else { cur.push(c); }
            }
            Mode::Double => match c {
                '"' => mode = Mode::Normal,
                '\\' => {
                    let esc = chars.next().ok_or_else(|| "dangling backslash in quotes".to_string())?;
                    cur.push(esc);
                }
                _ => cur.push(c),
            },
        }
    }
    if !matches!(mode, Mode::Normal) {
        return Err("unclosed quote".to_string());
    }
    if has_tok {
        out.push(cur);
    }
    Ok(out)
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_shell_words(r#"run --msg "hi \"world\"" 'a b'"#), Ok(vec!["run".into(), "--msg".into(), "hi \"world\"".into(), "a b".into()])); assert!(split_shell_words("echo 'open").is_err()); } }"##
    ),
    task!(
        "rv98x_080_decode_run_length_str",
        "parsing_grammar",
        "Decode an encoded ASCII string such as `\"3[a2[c]]\"` into its expanded string, returning `Err` on invalid syntax or unmatched brackets.",
        "pub fn decode_nested_counts(s: &str) -> Result<String, String>",
        r#"pub fn decode_nested_counts(s: &str) -> Result<String, String> {
    let mut counts: Vec<usize> = Vec::new();
    let mut frames: Vec<String> = vec![String::new()];
    let mut cur_num: Option<usize> = None;
    for ch in s.chars() {
        if let Some(d) = ch.to_digit(10) {
            let n = cur_num.unwrap_or(0).checked_mul(10).and_then(|v| v.checked_add(d as usize))
                .ok_or_else(|| "repeat count overflow".to_string())?;
            cur_num = Some(n);
        } else if ch == '[' {
            let n = cur_num.take().ok_or_else(|| "'[' missing count".to_string())?;
            counts.push(n);
            frames.push(String::new());
        } else if ch == ']' {
            if cur_num.is_some() {
                return Err("number before ']'".to_string());
            }
            let n = counts.pop().ok_or_else(|| "unmatched ']'".to_string())?;
            let seg = frames.pop().expect("frame stack non-empty");
            frames.last_mut().expect("root frame").push_str(&seg.repeat(n));
        } else {
            if cur_num.is_some() {
                return Err("bare digits before literal".to_string());
            }
            frames.last_mut().expect("root frame").push(ch);
        }
    }
    if !counts.is_empty() || cur_num.is_some() {
        return Err("unclosed bracket or trailing digits".to_string());
    }
    Ok(frames.pop().expect("root frame"))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(decode_nested_counts("3[a2[c]]"), Ok("accaccacc".to_string())); assert!(decode_nested_counts("2[a").is_err()); } }"#
    ),
];

// ============================================================================
// 9. trait_generics (difficulty = 5)
// ============================================================================
const TRAIT_GENERICS: &[CuratedRustTask] = &[
    task!(
        "rv98x_081_generic_min_by_key",
        "trait_generics",
        "Return a reference to the minimum element in `items` according to key function `key_fn`, breaking ties by earlier position; return `None` if empty.",
        "pub fn min_by_cached_key<T, K: Ord>(items: &[T], mut key_fn: impl FnMut(&T) -> K) -> Option<&T>",
        r#"pub fn min_by_cached_key<T, K: Ord>(items: &[T], mut key_fn: impl FnMut(&T) -> K) -> Option<&T> {
    let mut best: Option<(&T, K)> = None;
    for item in items {
        let k = key_fn(item);
        if best.as_ref().is_none_or(|(_, bk)| k < *bk) {
            best = Some((item, k));
        }
    }
    best.map(|(item, _)| item)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let words = ["pear", "fig", "cat", "apple"]; assert_eq!(min_by_cached_key(&words, |w| w.len()), Some(&"fig")); assert_eq!(min_by_cached_key::<i32, i32>(&[], |x| *x), None); } }"#
    ),
    task!(
        "rv98x_082_generic_histogram",
        "trait_generics",
        "Build a frequency `BTreeMap<K, usize>` over items projected by `key_fn` from any iterator `I`.",
        "pub fn count_by<I, T, K>(iter: I, mut key_fn: impl FnMut(T) -> K) -> std::collections::BTreeMap<K, usize> where I: IntoIterator<Item = T>, K: Ord",
        r#"use std::collections::BTreeMap;

pub fn count_by<I, T, K>(
    iter: I,
    mut key_fn: impl FnMut(T) -> K,
) -> BTreeMap<K, usize>
where
    I: IntoIterator<Item = T>,
    K: Ord,
{
    let mut counts = BTreeMap::new();
    for item in iter {
        *counts.entry(key_fn(item)).or_insert(0) += 1;
    }
    counts
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = count_by(["aa", "b", "cc"], |s| s.len()); assert_eq!(m[&2], 2); assert_eq!(m[&1], 1); } }"#
    ),
    task!(
        "rv98x_083_trait_scorer_pipeline",
        "trait_generics",
        "Define a `Scorer<T>` trait with `fn score(&self, item: &T) -> i64` and implement `best_scored` returning the item index with the highest summed score across all scorers.",
        "pub trait Scorer<T> { fn score(&self, item: &T) -> i64; } pub fn best_scored<T>(items: &[T], scorers: &[&dyn Scorer<T>]) -> Option<(usize, i64)>",
        r#"pub trait Scorer<T> {
    fn score(&self, item: &T) -> i64;
}

pub fn best_scored<T>(items: &[T], scorers: &[&dyn Scorer<T>]) -> Option<(usize, i64)> {
    let mut best: Option<(usize, i64)> = None;
    for (idx, item) in items.iter().enumerate() {
        let total: i64 = scorers.iter().map(|s| s.score(item)).sum();
        if best.is_none_or(|(_, bs)| total > bs) {
            best = Some((idx, total));
        }
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; struct LenScorer; impl Scorer<&str> for LenScorer { fn score(&self, s: &&str) -> i64 { s.len() as i64 } } #[test] fn t() { let sc: [&dyn Scorer<&str>; 1] = [&LenScorer]; assert_eq!(best_scored(&["hi", "hello", "hey"], &sc), Some((1, 5))); } }"#
    ),
    task!(
        "rv98x_084_generic_group_by_adj",
        "trait_generics",
        "Group consecutive elements of `slice` that share the same key returned by `key_fn` into `Vec<(K, Vec<T>)>`.",
        "pub fn chunk_by_key<T: Clone, K: Eq>(slice: &[T], mut key_fn: impl FnMut(&T) -> K) -> Vec<(K, Vec<T>)>",
        r#"pub fn chunk_by_key<T: Clone, K: Eq>(
    slice: &[T],
    mut key_fn: impl FnMut(&T) -> K,
) -> Vec<(K, Vec<T>)> {
    let mut out: Vec<(K, Vec<T>)> = Vec::new();
    for item in slice {
        let k = key_fn(item);
        if let Some((last_k, bucket)) = out.last_mut()
            && *last_k == k
        {
            bucket.push(item.clone());
        } else {
            out.push((k, vec![item.clone()]));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(chunk_by_key(&[1, 3, 2, 4, 5], |x| x % 2), vec![(1, vec![1, 3]), (0, vec![2, 4]), (1, vec![5])]); } }"#
    ),
    task!(
        "rv98x_085_display_joiner",
        "trait_generics",
        "Format any `IntoIterator` of `Display` items separated by `sep` into a single `String` without creating per-element intermediate `Vec<String>` allocations.",
        "pub fn display_join<I>(iter: I, sep: &str) -> String where I: IntoIterator, I::Item: std::fmt::Display",
        r#"use std::fmt::{Display, Write};

pub fn display_join<I>(iter: I, sep: &str) -> String
where
    I: IntoIterator,
    I::Item: Display,
{
    let mut out = String::new();
    for (i, item) in iter.into_iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        let _ = write!(&mut out, "{item}");
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(display_join([10, 20, 30], " -> "), "10 -> 20 -> 30"); } }"#
    ),
    task!(
        "rv98x_086_ring_buffer_struct",
        "trait_generics",
        "Implement a fixed-capacity generic `RingBuf<T>` with `new(cap)`, `push` (returning evicted oldest item if full), `pop`, `len`, and `is_empty`.",
        "pub struct RingBuf<T>",
        r#"use std::collections::VecDeque;

pub struct RingBuf<T> {
    cap: usize,
    buf: VecDeque<T>,
}

impl<T> RingBuf<T> {
    pub fn new(cap: usize) -> Self {
        Self { cap, buf: VecDeque::with_capacity(cap) }
    }
    pub fn push(&mut self, item: T) -> Option<T> {
        if self.cap == 0 {
            return Some(item);
        }
        let evicted = if self.buf.len() == self.cap { self.buf.pop_front() } else { None };
        self.buf.push_back(item);
        evicted
    }
    pub fn pop(&mut self) -> Option<T> { self.buf.pop_front() }
    pub fn len(&self) -> usize { self.buf.len() }
    pub fn is_empty(&self) -> bool { self.buf.is_empty() }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut r = RingBuf::new(2); assert_eq!(r.push(1), None); assert_eq!(r.push(2), None); assert_eq!(r.push(3), Some(1)); assert_eq!(r.len(), 2); assert_eq!(r.pop(), Some(2)); } }"#
    ),
    task!(
        "rv98x_087_generic_bsearch_by",
        "trait_generics",
        "Find the lowest index in `slice` where `pred(&slice[idx])` is `true`, assuming `pred` is monotone (`false* true*`); return `None` if always `false`.",
        "pub fn lower_bound_pred<T>(slice: &[T], mut pred: impl FnMut(&T) -> bool) -> Option<usize>",
        r#"pub fn lower_bound_pred<T>(slice: &[T], mut pred: impl FnMut(&T) -> bool) -> Option<usize> {
    let idx = slice.partition_point(|x| !pred(x));
    (idx < slice.len()).then_some(idx)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(lower_bound_pred(&[2, 4, 6, 8], |&x| x >= 5), Some(2)); assert_eq!(lower_bound_pred(&[1, 2], |&x| x > 10), None); } }"#
    ),
    task!(
        "rv98x_088_ordered_merge_dedup",
        "trait_generics",
        "Merge two already-sorted slices `a` and `b` into one sorted `Vec<T>` removing duplicates across both.",
        "pub fn merge_sorted_unique<T: Ord + Clone>(a: &[T], b: &[T]) -> Vec<T>",
        r#"pub fn merge_sorted_unique<T: Ord + Clone>(a: &[T], b: &[T]) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(a.len() + b.len());
    let mut i = 0;
    let mut j = 0;
    let push_uniq = |out: &mut Vec<T>, v: &T| {
        if out.last() != Some(v) {
            out.push(v.clone());
        }
    };
    while i < a.len() && j < b.len() {
        if a[i] <= b[j] {
            push_uniq(&mut out, &a[i]);
            i += 1;
        } else {
            push_uniq(&mut out, &b[j]);
            j += 1;
        }
    }
    for x in &a[i..] {
        push_uniq(&mut out, x);
    }
    for x in &b[j..] {
        push_uniq(&mut out, x);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(merge_sorted_unique(&[1, 2, 2, 5], &[2, 3, 5, 6]), vec![1, 2, 3, 5, 6]); } }"#
    ),
    task!(
        "rv98x_089_small_memo_cache",
        "trait_generics",
        "Implement `memoize_all<K: Eq + Hash + Clone, V: Clone>(keys: &[K], compute: impl FnMut(&K) -> V) -> Vec<V>` computing each distinct key at most once.",
        "pub fn memoize_all<K: Eq + std::hash::Hash + Clone, V: Clone>(keys: &[K], mut compute: impl FnMut(&K) -> V) -> Vec<V>",
        r#"use std::collections::HashMap;
use std::hash::Hash;

pub fn memoize_all<K: Eq + Hash + Clone, V: Clone>(
    keys: &[K],
    mut compute: impl FnMut(&K) -> V,
) -> Vec<V> {
    let mut cache: HashMap<K, V> = HashMap::new();
    keys.iter()
        .map(|k| {
            if let Some(v) = cache.get(k) {
                v.clone()
            } else {
                let v = compute(k);
                cache.insert(k.clone(), v.clone());
                v
            }
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut calls = 0; let res = memoize_all(&[1, 2, 1, 3, 2], |&k| { calls += 1; k * 10 }); assert_eq!(res, vec![10, 20, 10, 30, 20]); assert_eq!(calls, 3); } }"#
    ),
    task!(
        "rv98x_090_accumulator_monoid",
        "trait_generics",
        "Define `pub trait Monoid: Sized { fn empty() -> Self; fn combine(&self, other: &Self) -> Self; }` and implement `fold_monoid<M: Monoid>(items: &[M]) -> M`.",
        "pub trait Monoid: Sized { fn empty() -> Self; fn combine(&self, other: &Self) -> Self; } pub fn fold_monoid<M: Monoid>(items: &[M]) -> M",
        r#"pub trait Monoid: Sized {
    fn empty() -> Self;
    fn combine(&self, other: &Self) -> Self;
}

pub fn fold_monoid<M: Monoid>(items: &[M]) -> M {
    let mut acc = M::empty();
    for item in items {
        acc = acc.combine(item);
    }
    acc
}"#,
        r#"#[cfg(test)] mod tests { use super::*; struct Sum(i64); impl Monoid for Sum { fn empty() -> Self { Self(0) } fn combine(&self, o: &Self) -> Self { Self(self.0 + o.0) } } #[test] fn t() { assert_eq!(fold_monoid(&[Sum(2), Sum(5)]).0, 7); assert_eq!(fold_monoid::<Sum>(&[]).0, 0); } }"#
    ),
];

// ============================================================================
// 10. tree_trie_ds (difficulty = 5)
// ============================================================================
const TREE_TRIE_DS: &[CuratedRustTask] = &[
    task!(
        "rv98x_091_trie_prefix_count",
        "tree_trie_ds",
        "Implement a `PrefixTrie` with `insert(&mut self, word: &str)` and `count_prefix(&self, prefix: &str) -> usize` counting inserted words (including duplicates) starting with `prefix`.",
        "pub struct PrefixTrie",
        r#"use std::collections::BTreeMap;

#[derive(Default)]
pub struct PrefixTrie {
    children: BTreeMap<char, PrefixTrie>,
    subtree_words: usize,
}

impl PrefixTrie {
    pub fn new() -> Self { Self::default() }
    pub fn insert(&mut self, word: &str) {
        let mut node = self;
        node.subtree_words += 1;
        for ch in word.chars() {
            node = node.children.entry(ch).or_default();
            node.subtree_words += 1;
        }
    }
    pub fn count_prefix(&self, prefix: &str) -> usize {
        let mut node = self;
        for ch in prefix.chars() {
            let Some(next) = node.children.get(&ch) else {
                return 0;
            };
            node = next;
        }
        node.subtree_words
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut tr = PrefixTrie::new(); tr.insert("app"); tr.insert("apple"); tr.insert("apt"); assert_eq!(tr.count_prefix("ap"), 3); assert_eq!(tr.count_prefix("app"), 2); assert_eq!(tr.count_prefix("z"), 0); } }"#
    ),
    task!(
        "rv98x_092_fenwick_bit",
        "tree_trie_ds",
        "Implement a 0-indexed `FenwickTree` over `i64` supporting `new(n)`, `add(idx, delta)`, and `range_sum(l, r_incl)`.",
        "pub struct FenwickTree",
        r#"pub struct FenwickTree {
    bit: Vec<i64>,
}

impl FenwickTree {
    pub fn new(n: usize) -> Self {
        Self { bit: vec![0; n + 1] }
    }
    pub fn add(&mut self, idx: usize, delta: i64) {
        let mut i = idx + 1;
        while i < self.bit.len() {
            self.bit[i] += delta;
            i += i & i.wrapping_neg();
        }
    }
    pub fn prefix_sum(&self, r_incl: usize) -> i64 {
        let mut i = (r_incl + 1).min(self.bit.len().saturating_sub(1));
        let mut s = 0;
        while i > 0 {
            s += self.bit[i];
            i -= i & i.wrapping_neg();
        }
        s
    }
    pub fn range_sum(&self, l: usize, r_incl: usize) -> i64 {
        if l > r_incl || self.bit.len() <= 1 {
            return 0;
        }
        let right = self.prefix_sum(r_incl);
        let left = if l == 0 { 0 } else { self.prefix_sum(l - 1) };
        right - left
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut f = FenwickTree::new(5); for (i, v) in [2, 1, 5, 3, 4].into_iter().enumerate() { f.add(i, v); } assert_eq!(f.range_sum(1, 3), 9); f.add(2, -2); assert_eq!(f.range_sum(1, 3), 7); } }"#
    ),
    task!(
        "rv98x_093_disjoint_set_union",
        "tree_trie_ds",
        "Implement a Union-Find (`DisjointSet`) structure for `0..n` with path compression, union-by-size, `union(a, b) -> bool`, `same(a, b) -> bool`, and `component_size(x) -> usize`.",
        "pub struct DisjointSet",
        r#"pub struct DisjointSet {
    parent: Vec<usize>,
    size: Vec<usize>,
}

impl DisjointSet {
    pub fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
            size: vec![1; n],
        }
    }
    pub fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let p = self.parent[x];
            self.parent[x] = self.parent[p];
            x = p;
        }
        x
    }
    pub fn union(&mut self, a: usize, b: usize) -> bool {
        let mut ra = self.find(a);
        let mut rb = self.find(b);
        if ra == rb {
            return false;
        }
        if self.size[ra] < self.size[rb] {
            std::mem::swap(&mut ra, &mut rb);
        }
        self.parent[rb] = ra;
        self.size[ra] += self.size[rb];
        true
    }
    pub fn same(&mut self, a: usize, b: usize) -> bool {
        self.find(a) == self.find(b)
    }
    pub fn component_size(&mut self, x: usize) -> usize {
        let r = self.find(x);
        self.size[r]
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut dsu = DisjointSet::new(4); assert!(dsu.union(0, 1)); assert!(dsu.union(1, 2)); assert!(!dsu.union(0, 2)); assert_eq!(dsu.component_size(2), 3); assert!(!dsu.same(0, 3)); } }"#
    ),
    task!(
        "rv98x_094_segment_tree_rmq",
        "tree_trie_ds",
        "Implement an iterative `SegTreeMin` supporting point update `set(idx, val)` and half-open `query_min(l, r) -> Option<i64>`.",
        "pub struct SegTreeMin",
        r#"pub struct SegTreeMin {
    n: usize,
    tree: Vec<i64>,
}

impl SegTreeMin {
    pub fn from_slice(nums: &[i64]) -> Self {
        let n = nums.len();
        let mut tree = vec![i64::MAX; 2 * n];
        if n > 0 {
            tree[n..2 * n].copy_from_slice(nums);
            for i in (1..n).rev() {
                tree[i] = tree[2 * i].min(tree[2 * i + 1]);
            }
        }
        Self { n, tree }
    }
    pub fn set(&mut self, idx: usize, val: i64) {
        if idx >= self.n {
            return;
        }
        let mut i = idx + self.n;
        self.tree[i] = val;
        while i > 1 {
            i >>= 1;
            self.tree[i] = self.tree[2 * i].min(self.tree[2 * i + 1]);
        }
    }
    pub fn query_min(&self, l: usize, r: usize) -> Option<i64> {
        let mut l = l.min(self.n);
        let mut r = r.min(self.n);
        if l >= r {
            return None;
        }
        l += self.n;
        r += self.n;
        let mut ans = i64::MAX;
        while l < r {
            if (l & 1) == 1 {
                ans = ans.min(self.tree[l]);
                l += 1;
            }
            if (r & 1) == 1 {
                r -= 1;
                ans = ans.min(self.tree[r]);
            }
            l >>= 1;
            r >>= 1;
        }
        Some(ans)
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut st = SegTreeMin::from_slice(&[5, 2, 8, 1, 9]); assert_eq!(st.query_min(0, 3), Some(2)); st.set(1, 0); assert_eq!(st.query_min(0, 5), Some(0)); assert_eq!(st.query_min(3, 3), None); } }"#
    ),
    task!(
        "rv98x_095_binary_tree_level_order",
        "tree_trie_ds",
        "Given a level-order `Option<i32>` tree array (heap layout: root at 0, children of `i` at `2i+1`, `2i+2`), return the sum of each depth level.",
        "pub fn tree_level_sums(heap_nodes: &[Option<i32>]) -> Vec<i64>",
        r#"pub fn tree_level_sums(heap_nodes: &[Option<i32>]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut level_indices: Vec<usize> = if heap_nodes.first().copied().flatten().is_some() {
        vec![0]
    } else {
        Vec::new()
    };
    while !level_indices.is_empty() {
        let mut sum = 0i64;
        let mut next = Vec::new();
        for idx in level_indices {
            if let Some(val) = heap_nodes[idx] {
                sum += i64::from(val);
                for child in [2 * idx + 1, 2 * idx + 2] {
                    if child < heap_nodes.len() && heap_nodes[child].is_some() {
                        next.push(child);
                    }
                }
            }
        }
        out.push(sum);
        level_indices = next;
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(tree_level_sums(&[Some(3), Some(9), Some(20), None, None, Some(15), Some(7)]), vec![3, 29, 22]); assert!(tree_level_sums(&[]).is_empty()); } }"#
    ),
    task!(
        "rv98x_096_lca_parent_links",
        "tree_trie_ds",
        "Given `parent[i]` (`usize::MAX` for root `0`) for nodes `0..n`, compute the lowest common ancestor of `u` and `v`.",
        "pub fn tree_lca(parent: &[usize], mut u: usize, mut v: usize) -> Option<usize>",
        r#"use std::collections::HashSet;

pub fn tree_lca(parent: &[usize], mut u: usize, mut v: usize) -> Option<usize> {
    if u >= parent.len() || v >= parent.len() {
        return None;
    }
    let mut anc = HashSet::new();
    while u < parent.len() {
        anc.insert(u);
        if parent[u] == usize::MAX || parent[u] == u {
            break;
        }
        u = parent[u];
    }
    while v < parent.len() {
        if anc.contains(&v) {
            return Some(v);
        }
        if parent[v] == usize::MAX || parent[v] == v {
            break;
        }
        v = parent[v];
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let p = [usize::MAX, 0, 0, 1, 1, 2]; assert_eq!(tree_lca(&p, 3, 4), Some(1)); assert_eq!(tree_lca(&p, 3, 5), Some(0)); assert_eq!(tree_lca(&p, 0, 9), None); } }"#
    ),
    task!(
        "rv98x_097_tree_diameter_adj",
        "tree_trie_ds",
        "Given an undirected tree of `n` vertices and `edges: &[(usize, usize)]`, return the number of edges on its longest simple path (diameter).",
        "pub fn tree_diameter(n: usize, edges: &[(usize, usize)]) -> usize",
        r#"use std::collections::VecDeque;

pub fn tree_diameter(n: usize, edges: &[(usize, usize)]) -> usize {
    if n <= 1 {
        return 0;
    }
    let mut adj = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n && u != v {
            adj[u].push(v);
            adj[v].push(u);
        }
    }
    let bfs = |start: usize| -> (usize, usize) {
        let mut dist = vec![usize::MAX; n];
        let mut q = VecDeque::new();
        dist[start] = 0;
        q.push_back(start);
        let mut far = (start, 0usize);
        while let Some(u) = q.pop_front() {
            if dist[u] > far.1 {
                far = (u, dist[u]);
            }
            for &v in &adj[u] {
                if dist[v] == usize::MAX {
                    dist[v] = dist[u] + 1;
                    q.push_back(v);
                }
            }
        }
        far
    };
    let (u, _) = bfs(0);
    bfs(u).1
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(tree_diameter(5, &[(0, 1), (1, 2), (1, 3), (3, 4)]), 3); assert_eq!(tree_diameter(1, &[]), 0); } }"#
    ),
    task!(
        "rv98x_098_validate_bst_preorder",
        "tree_trie_ds",
        "Check if `preorder: &[i64]` (with distinct values) can be the preorder traversal of a valid Binary Search Tree.",
        "pub fn is_valid_bst_preorder(preorder: &[i64]) -> bool",
        r#"pub fn is_valid_bst_preorder(preorder: &[i64]) -> bool {
    let mut stack: Vec<i64> = Vec::new();
    let mut low = i64::MIN;
    for &x in preorder {
        if x <= low && !(low == i64::MIN && stack.is_empty()) {
            return false;
        }
        while let Some(&top) = stack.last()
            && x > top
        {
            low = stack.pop().expect("non-empty");
        }
        if stack.last() == Some(&x) {
            return false;
        }
        stack.push(x);
    }
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(is_valid_bst_preorder(&[5, 2, 1, 3, 6])); assert!(!is_valid_bst_preorder(&[5, 2, 6, 1, 3])); } }"#
    ),
    task!(
        "rv98x_099_sparse_table_max",
        "tree_trie_ds",
        "Build a static O(1)-query `SparseTableMax` supporting inclusive range maximum query `max_range(l, r)` over `i64`.",
        "pub struct SparseTableMax",
        r#"pub struct SparseTableMax {
    logs: Vec<usize>,
    table: Vec<Vec<i64>>,
}

impl SparseTableMax {
    pub fn new(nums: &[i64]) -> Self {
        let n = nums.len();
        let mut logs = vec![0usize; n + 1];
        for i in 2..=n {
            logs[i] = logs[i / 2] + 1;
        }
        let k = if n == 0 { 1 } else { logs[n] + 1 };
        let mut table = vec![vec![i64::MIN; n]; k];
        if n > 0 {
            table[0].copy_from_slice(nums);
            for j in 1..k {
                let step = 1usize << (j - 1);
                for i in 0..=n.saturating_sub(1usize << j) {
                    table[j][i] = table[j - 1][i].max(table[j - 1][i + step]);
                }
            }
        }
        Self { logs, table }
    }
    pub fn max_range(&self, l: usize, r: usize) -> Option<i64> {
        let n = self.table.first().map_or(0, Vec::len);
        if l > r || r >= n {
            return None;
        }
        let j = self.logs[r - l + 1];
        Some(self.table[j][l].max(self.table[j][r + 1 - (1usize << j)]))
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let st = SparseTableMax::new(&[1, 9, 3, 7, 2]); assert_eq!(st.max_range(2, 4), Some(7)); assert_eq!(st.max_range(0, 4), Some(9)); assert_eq!(st.max_range(3, 2), None); } }"#
    ),
    task!(
        "rv98x_100_trie_longest_prefix",
        "tree_trie_ds",
        "Given a dictionary `words: &[&str]` and `query: &str`, return the longest word in `words` that is a prefix of `query`, or `None`.",
        "pub fn longest_dict_prefix<'a>(words: &[&'a str], query: &str) -> Option<&'a str>",
        r#"pub fn longest_dict_prefix<'a>(words: &[&'a str], query: &str) -> Option<&'a str> {
    words
        .iter()
        .copied()
        .filter(|w| query.starts_with(w))
        .max_by_key(|w| w.len())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(longest_dict_prefix(&["v", "vox", "vox_c"], "vox_compiler"), Some("vox_c")); assert_eq!(longest_dict_prefix(&["abc"], "xyz"), None); } }"#
    ),
];

// ============================================================================
// 11. state_machine_sim (difficulty = 5)
// ============================================================================
const STATE_MACHINE_SIM: &[CuratedRustTask] = &[
    task!(
        "rv98x_101_token_bucket_limiter",
        "state_machine_sim",
        "Implement a deterministic integer `TokenBucket` (`cap`, `refill_per_sec`) starting full at time 0, with `allow(&mut self, now_sec: u64, cost: u64) -> bool`.",
        "pub struct TokenBucket",
        r#"pub struct TokenBucket {
    cap: u64,
    tokens: u64,
    refill_per_sec: u64,
    last_sec: u64,
}

impl TokenBucket {
    pub fn new(cap: u64, refill_per_sec: u64) -> Self {
        Self { cap, tokens: cap, refill_per_sec, last_sec: 0 }
    }
    pub fn allow(&mut self, now_sec: u64, cost: u64) -> bool {
        if now_sec > self.last_sec {
            let elapsed = now_sec - self.last_sec;
            let added = elapsed.saturating_mul(self.refill_per_sec);
            self.tokens = self.tokens.saturating_add(added).min(self.cap);
            self.last_sec = now_sec;
        }
        if self.tokens >= cost {
            self.tokens -= cost;
            true
        } else {
            false
        }
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut tb = TokenBucket::new(5, 2); assert!(tb.allow(0, 4)); assert!(!tb.allow(0, 2)); assert!(tb.allow(1, 3)); } }"#
    ),
    task!(
        "rv98x_102_elevator_scan_order",
        "state_machine_sim",
        "Simulate an elevator starting at `start` moving upward (`+1`) first to service requested floors using SCAN (up to max request, then downward for lower requests); deduplicate stops.",
        "pub fn elevator_scan_stops(start: i32, requests: &[i32]) -> Vec<i32>",
        r#"use std::collections::BTreeSet;

pub fn elevator_scan_stops(start: i32, requests: &[i32]) -> Vec<i32> {
    let set: BTreeSet<i32> = requests.iter().copied().collect();
    let mut out: Vec<i32> = set.range(start..).copied().collect();
    out.extend(set.range(..start).rev().copied());
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(elevator_scan_stops(5, &[2, 8, 5, 1, 6]), vec![5, 6, 8, 2, 1]); } }"#
    ),
    task!(
        "rv98x_103_round_robin_scheduler",
        "state_machine_sim",
        "Simulate preemptive round-robin scheduling of tasks `(id, burst)` with time `quantum > 0`; return the completion times `Vec<(u32, u64)>` ordered by completion.",
        "pub fn round_robin_completions(tasks: &[(u32, u64)], quantum: u64) -> Vec<(u32, u64)>",
        r#"use std::collections::VecDeque;

pub fn round_robin_completions(tasks: &[(u32, u64)], quantum: u64) -> Vec<(u32, u64)> {
    if quantum == 0 {
        return Vec::new();
    }
    let mut q: VecDeque<(u32, u64)> = tasks.iter().copied().collect();
    let mut time = 0u64;
    let mut done = Vec::with_capacity(tasks.len());
    while let Some((id, rem)) = q.pop_front() {
        if rem == 0 {
            done.push((id, time));
            continue;
        }
        let step = rem.min(quantum);
        time += step;
        if rem > step {
            q.push_back((id, rem - step));
        } else {
            done.push((id, time));
        }
    }
    done
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(round_robin_completions(&[(1, 5), (2, 2), (3, 4)], 3), vec![(2, 5), (1, 10), (3, 11)]); } }"#
    ),
    task!(
        "rv98x_104_circuit_breaker",
        "state_machine_sim",
        "Implement a `CircuitBreaker` state machine (`Closed`, `Open { until_tick }`, `HalfOpen`) that trips after `fail_threshold` consecutive failures for `cooldown` ticks.",
        "#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum BreakerState { Closed, Open, HalfOpen } pub struct CircuitBreaker",
        r#"#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakerState {
    Closed,
    Open,
    HalfOpen,
}

pub struct CircuitBreaker {
    fail_threshold: u32,
    cooldown: u64,
    consec_fails: u32,
    open_until: Option<u64>,
}

impl CircuitBreaker {
    pub fn new(fail_threshold: u32, cooldown: u64) -> Self {
        Self { fail_threshold: fail_threshold.max(1), cooldown, consec_fails: 0, open_until: None }
    }
    pub fn state(&self, now: u64) -> BreakerState {
        match self.open_until {
            None => BreakerState::Closed,
            Some(until) if now < until => BreakerState::Open,
            Some(_) => BreakerState::HalfOpen,
        }
    }
    pub fn allow(&self, now: u64) -> bool {
        self.state(now) != BreakerState::Open
    }
    pub fn record(&mut self, now: u64, success: bool) {
        if success {
            self.consec_fails = 0;
            self.open_until = None;
        } else {
            if self.state(now) == BreakerState::HalfOpen {
                self.open_until = Some(now + self.cooldown);
                return;
            }
            self.consec_fails += 1;
            if self.consec_fails >= self.fail_threshold {
                self.open_until = Some(now + self.cooldown);
            }
        }
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut cb = CircuitBreaker::new(2, 10); cb.record(1, false); assert_eq!(cb.state(1), BreakerState::Closed); cb.record(2, false); assert!(!cb.allow(5)); assert_eq!(cb.state(12), BreakerState::HalfOpen); cb.record(12, true); assert_eq!(cb.state(12), BreakerState::Closed); } }"#
    ),
    task!(
        "rv98x_105_utf8_streaming_check",
        "state_machine_sim",
        "Count how many complete Unicode scalar values can be decoded from `chunks: &[&[u8]]` sequentially, returning `Err` if any byte stream is invalid UTF-8 at boundary or overall.",
        "pub fn count_chunked_chars(chunks: &[&[u8]]) -> Result<usize, String>",
        r#"pub fn count_chunked_chars(chunks: &[&[u8]]) -> Result<usize, String> {
    let mut joined = Vec::new();
    for c in chunks {
        joined.extend_from_slice(c);
    }
    let s = std::str::from_utf8(&joined).map_err(|e| format!("invalid utf8: {e}"))?;
    Ok(s.chars().count())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let crab = "🦀".as_bytes(); assert_eq!(count_chunked_chars(&[&crab[..2], &crab[2..]]), Ok(1)); assert!(count_chunked_chars(&[&crab[..2]]).is_err()); } }"#
    ),
    task!(
        "rv98x_106_undo_redo_text_buf",
        "state_machine_sim",
        "Implement an `UndoStack<T: Clone + PartialEq>` initialized with an initial snapshot, supporting `apply(next)`, `undo() -> bool`, `redo() -> bool`, and `current() -> &T`.",
        "pub struct UndoStack<T>",
        r#"pub struct UndoStack<T> {
    history: Vec<T>,
    cursor: usize,
}

impl<T: Clone + PartialEq> UndoStack<T> {
    pub fn new(initial: T) -> Self {
        Self { history: vec![initial], cursor: 0 }
    }
    pub fn current(&self) -> &T { &self.history[self.cursor] }
    pub fn apply(&mut self, next: T) {
        if self.history[self.cursor] == next {
            return;
        }
        self.history.truncate(self.cursor + 1);
        self.history.push(next);
        self.cursor += 1;
    }
    pub fn undo(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        true
    }
    pub fn redo(&mut self) -> bool {
        if self.cursor + 1 >= self.history.len() {
            return false;
        }
        self.cursor += 1;
        true
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut u = UndoStack::new("a"); u.apply("b"); u.apply("c"); assert!(u.undo()); assert_eq!(*u.current(), "b"); u.apply("d"); assert!(!u.redo()); assert_eq!(*u.current(), "d"); } }"#
    ),
    task!(
        "rv98x_107_deterministic_fsm_traffic",
        "state_machine_sim",
        "Given instructions `\"UP\"`, `\"DOWN\"`, `\"LEFT\"`, `\"RIGHT\"` starting at `(0, 0)`, return final `(x, y)` and Manhattan distance from origin.",
        "pub fn trace_grid_walk(moves: &[&str]) -> ((i64, i64), u64)",
        r#"pub fn trace_grid_walk(moves: &[&str]) -> ((i64, i64), u64) {
    let mut x = 0i64;
    let mut y = 0i64;
    for &mv in moves {
        match mv.trim() {
            "UP" => y += 1,
            "DOWN" => y -= 1,
            "LEFT" => x -= 1,
            "RIGHT" => x += 1,
            _ => {}
        }
    }
    ((x, y), x.unsigned_abs() + y.unsigned_abs())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(trace_grid_walk(&["UP", "RIGHT", "RIGHT", "DOWN"]), ((2, 0), 2)); } }"#
    ),
    task!(
        "rv98x_108_sliding_rate_window",
        "state_machine_sim",
        "Process sorted-or-nondecreasing event timestamps `events: &[u64]` with max `limit` events allowed in any `[t - window + 1, t]` window (`window >= 1`). Return a `Vec<bool>` indicating whether each event is accepted.",
        "pub fn sliding_window_accept(events: &[u64], window: u64, limit: usize) -> Vec<bool>",
        r#"use std::collections::VecDeque;

pub fn sliding_window_accept(events: &[u64], window: u64, limit: usize) -> Vec<bool> {
    let mut kept: VecDeque<u64> = VecDeque::new();
    let mut out = Vec::with_capacity(events.len());
    let w = window.max(1);
    for &t in events {
        while let Some(&front) = kept.front()
            && front + w <= t
        {
            kept.pop_front();
        }
        if kept.len() < limit {
            kept.push_back(t);
            out.push(true);
        } else {
            out.push(false);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sliding_window_accept(&[1, 2, 3, 5, 6], 4, 2), vec![true, true, false, true, true]); } }"#
    ),
    task!(
        "rv98x_109_stack_machine_ops",
        "state_machine_sim",
        "Execute stack instructions (`PUSH <i64>`, `ADD`, `SUB`, `MUL`, `DUP`, `POP`) and return the top `i64` at end, or `Err` on underflow, overflow, or invalid op.",
        "pub fn run_stack_vm(ops: &[&str]) -> Result<i64, String>",
        r#"pub fn run_stack_vm(ops: &[&str]) -> Result<i64, String> {
    let mut st: Vec<i64> = Vec::new();
    for &op in ops {
        let s = op.trim();
        if let Some(arg) = s.strip_prefix("PUSH ") {
            let v: i64 = arg.trim().parse().map_err(|e| format!("bad push arg: {e}"))?;
            st.push(v);
        } else {
            match s {
                "DUP" => {
                    let top = *st.last().ok_or("stack underflow on DUP")?;
                    st.push(top);
                }
                "POP" => {
                    st.pop().ok_or("stack underflow on POP")?;
                }
                "ADD" | "SUB" | "MUL" => {
                    let b = st.pop().ok_or("stack underflow")?;
                    let a = st.pop().ok_or("stack underflow")?;
                    let res = match s {
                        "ADD" => a.checked_add(b),
                        "SUB" => a.checked_sub(b),
                        _ => a.checked_mul(b),
                    }
                    .ok_or("arithmetic overflow")?;
                    st.push(res);
                }
                other => return Err(format!("unknown op '{other}'")),
            }
        }
    }
    st.pop().ok_or_else(|| "empty stack at halt".to_string())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(run_stack_vm(&["PUSH 5", "DUP", "MUL", "PUSH 3", "SUB"]), Ok(22)); assert!(run_stack_vm(&["ADD"]).is_err()); } }"#
    ),
    task!(
        "rv98x_110_vending_change_greedy",
        "state_machine_sim",
        "Given sorted-descending coin counts `&[(denom, available)]` and `amount`, greedily dispense change from largest denomination down; return `Some(dispensed_pairs)` or `None` if exact change cannot be made.",
        "pub fn dispense_change(inventory: &[(u64, u64)], mut amount: u64) -> Option<Vec<(u64, u64)>>",
        r#"pub fn dispense_change(inventory: &[(u64, u64)], mut amount: u64) -> Option<Vec<(u64, u64)>> {
    let mut sorted = inventory.to_vec();
    sorted.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = Vec::new();
    for (denom, avail) in sorted {
        if denom == 0 || avail == 0 || amount < denom {
            continue;
        }
        let take = (amount / denom).min(avail);
        if take > 0 {
            amount -= take * denom;
            out.push((denom, take));
        }
    }
    (amount == 0).then_some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(dispense_change(&[(1, 3), (10, 1), (5, 2)], 17), Some(vec![(10, 1), (5, 1), (1, 2)])); assert_eq!(dispense_change(&[(5, 2)], 3), None); } }"#
    ),
];

// ============================================================================
// 12. matrix_grid_algos (difficulty = 5)
// ============================================================================
const MATRIX_GRID_ALGOS: &[CuratedRustTask] = &[
    task!(
        "rv98x_111_rotate_matrix_90_cw",
        "matrix_grid_algos",
        "Rotate an `N x N` matrix `mat` 90 degrees clockwise in-place (no-op if empty or non-square).",
        "pub fn rotate_cw_in_place(mat: &mut [Vec<i32>])",
        r#"pub fn rotate_cw_in_place(mat: &mut [Vec<i32>]) {
    let n = mat.len();
    if n == 0 || mat.iter().any(|r| r.len() != n) {
        return;
    }
    for i in 0..n {
        for j in (i + 1)..n {
            let tmp = mat[i][j];
            mat[i][j] = mat[j][i];
            mat[j][i] = tmp;
        }
    }
    for row in mat.iter_mut() {
        row.reverse();
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut m = vec![vec![1, 2], vec![3, 4]]; rotate_cw_in_place(&mut m); assert_eq!(m, vec![vec![3, 1], vec![4, 2]]); } }"#
    ),
    task!(
        "rv98x_112_spiral_order_matrix",
        "matrix_grid_algos",
        "Return all elements of an `m x n` matrix in clockwise spiral order starting at top-left.",
        "pub fn spiral_order(mat: &[Vec<i32>]) -> Vec<i32>",
        r#"pub fn spiral_order(mat: &[Vec<i32>]) -> Vec<i32> {
    if mat.is_empty() || mat[0].is_empty() {
        return Vec::new();
    }
    let mut top = 0usize;
    let mut bottom = mat.len() - 1;
    let mut left = 0usize;
    let mut right = mat[0].len() - 1;
    let mut out = Vec::with_capacity(mat.len() * mat[0].len());
    loop {
        for c in left..=right {
            out.push(mat[top][c]);
        }
        if top == bottom { break; }
        top += 1;
        for row in mat.iter().take(bottom + 1).skip(top) {
            out.push(row[right]);
        }
        if left == right { break; }
        right -= 1;
        for c in (left..=right).rev() {
            out.push(mat[bottom][c]);
        }
        if top == bottom { break; }
        bottom -= 1;
        for r in (top..=bottom).rev() {
            out.push(mat[r][left]);
        }
        if left == right { break; }
        left += 1;
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(spiral_order(&[vec![1, 2, 3], vec![4, 5, 6], vec![7, 8, 9]]), vec![1, 2, 3, 6, 9, 8, 7, 4, 5]); } }"#
    ),
    task!(
        "rv98x_113_grid_shortest_path_bfs",
        "matrix_grid_algos",
        "Find the shortest 4-directional path length from `(0, 0)` to `(rows-1, cols-1)` in a binary grid (`0` passable, `1` wall); return `None` if blocked or empty.",
        "pub fn grid_bfs_shortest(grid: &[Vec<u8>]) -> Option<usize>",
        r#"use std::collections::VecDeque;

pub fn grid_bfs_shortest(grid: &[Vec<u8>]) -> Option<usize> {
    let rows = grid.len();
    let cols = grid.first()?.len();
    if rows == 0 || cols == 0 || grid[0][0] != 0 || grid[rows - 1][cols - 1] != 0 {
        return None;
    }
    if rows == 1 && cols == 1 {
        return Some(0);
    }
    let mut seen = vec![vec![false; cols]; rows];
    let mut q = VecDeque::new();
    seen[0][0] = true;
    q.push_back((0usize, 0usize, 0usize));
    while let Some((r, c, d)) = q.pop_front() {
        for (dr, dc) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
            let nr = r.checked_add_signed(dr);
            let nc = c.checked_add_signed(dc);
            if let (Some(nr), Some(nc)) = (nr, nc)
                && nr < rows
                && nc < cols
                && grid[nr][nc] == 0
                && !seen[nr][nc]
            {
                if nr == rows - 1 && nc == cols - 1 {
                    return Some(d + 1);
                }
                seen[nr][nc] = true;
                q.push_back((nr, nc, d + 1));
            }
        }
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(grid_bfs_shortest(&[vec![0, 1, 0], vec![0, 0, 0], vec![1, 1, 0]]), Some(4)); assert_eq!(grid_bfs_shortest(&[vec![0, 1], vec![1, 0]]), None); } }"#
    ),
    task!(
        "rv98x_114_count_islands_4dir",
        "matrix_grid_algos",
        "Count the number of 4-connected `1` components in a rectangular `u8` grid.",
        "pub fn count_islands(grid: &[Vec<u8>]) -> usize",
        r#"pub fn count_islands(grid: &[Vec<u8>]) -> usize {
    let rows = grid.len();
    let Some(cols) = grid.first().map(Vec::len) else {
        return 0;
    };
    if cols == 0 {
        return 0;
    }
    let mut vis = vec![vec![false; cols]; rows];
    let mut count = 0usize;
    let mut stack = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            if grid[r][c] == 1 && !vis[r][c] {
                count += 1;
                vis[r][c] = true;
                stack.push((r, c));
                while let Some((cr, cc)) = stack.pop() {
                    for (dr, dc) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                        if let (Some(nr), Some(nc)) = (cr.checked_add_signed(dr), cc.checked_add_signed(dc))
                            && nr < rows
                            && nc < cols
                            && grid[nr][nc] == 1
                            && !vis[nr][nc]
                        {
                            vis[nr][nc] = true;
                            stack.push((nr, nc));
                        }
                    }
                }
            }
        }
    }
    count
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_islands(&[vec![1,1,0,0], vec![1,0,0,1], vec![0,0,1,1]]), 2); } }"#
    ),
    task!(
        "rv98x_115_matrix_transpose",
        "matrix_grid_algos",
        "Transpose an `r x c` matrix `mat` into a `c x r` matrix (returning empty `Vec` if `mat` is empty).",
        "pub fn transpose_matrix<T: Clone>(mat: &[Vec<T>]) -> Vec<Vec<T>>",
        r#"pub fn transpose_matrix<T: Clone>(mat: &[Vec<T>]) -> Vec<Vec<T>> {
    let rows = mat.len();
    let Some(cols) = mat.first().map(Vec::len) else {
        return Vec::new();
    };
    let mut out = vec![Vec::with_capacity(rows); cols];
    for row in mat {
        for (c, item) in row.iter().enumerate() {
            if c < cols {
                out[c].push(item.clone());
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(transpose_matrix(&[vec![1, 2, 3], vec![4, 5, 6]]), vec![vec![1, 4], vec![2, 5], vec![3, 6]]); } }"#
    ),
    task!(
        "rv98x_116_prefix_sum_2d",
        "matrix_grid_algos",
        "Compute the maximum submatrix sum in a non-empty `i64` grid using 2D prefix sums or row-compression Kadane.",
        "pub fn max_submatrix_sum(mat: &[Vec<i64>]) -> Option<i64>",
        r#"pub fn max_submatrix_sum(mat: &[Vec<i64>]) -> Option<i64> {
    let rows = mat.len();
    let cols = mat.first()?.len();
    if rows == 0 || cols == 0 {
        return None;
    }
    let mut best = i64::MIN;
    let mut col_sums = vec![0i64; cols];
    for top in 0..rows {
        col_sums.fill(0);
        for row in mat.iter().skip(top) {
            for (c, &v) in row.iter().enumerate() {
                col_sums[c] += v;
            }
            let mut cur = 0i64;
            let mut row_best = i64::MIN;
            for &s in &col_sums {
                cur = s.max(cur + s);
                row_best = row_best.max(cur);
            }
            best = best.max(row_best);
        }
    }
    Some(best)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_submatrix_sum(&[vec![1, -2, -1], vec![-3, 4, 2], vec![2, -1, 3]]), Some(8)); } }"#
    ),
    task!(
        "rv98x_117_sudoku_region_valid",
        "matrix_grid_algos",
        "Validate a partially filled 9x9 Sudoku board (`'.'` empty, `'1'..='9'` digits) for row, column, and 3x3 box uniqueness.",
        "pub fn is_valid_sudoku(board: &[[char; 9]; 9]) -> bool",
        r#"pub fn is_valid_sudoku(board: &[[char; 9]; 9]) -> bool {
    let mut rows = [0u16; 9];
    let mut cols = [0u16; 9];
    let mut boxes = [0u16; 9];
    for (r, row) in board.iter().enumerate() {
        for (c, &ch) in row.iter().enumerate() {
            if ch == '.' {
                continue;
            }
            let Some(d) = ch.to_digit(10).filter(|&d| (1..=9).contains(&d)) else {
                return false;
            };
            let bit = 1u16 << d;
            let b = (r / 3) * 3 + (c / 3);
            if (rows[r] & bit) != 0 || (cols[c] & bit) != 0 || (boxes[b] & bit) != 0 {
                return false;
            }
            rows[r] |= bit;
            cols[c] |= bit;
            boxes[b] |= bit;
        }
    }
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut b = [['.'; 9]; 9]; b[0][0] = '5'; b[1][1] = '3'; assert!(is_valid_sudoku(&b)); b[2][2] = '5'; assert!(!is_valid_sudoku(&b)); } }"#
    ),
    task!(
        "rv98x_118_min_path_sum_grid",
        "matrix_grid_algos",
        "Compute the minimum path sum from top-left to bottom-right moving only right or down across a non-negative `u64` grid; return `None` if empty.",
        "pub fn min_grid_path_sum(grid: &[Vec<u64>]) -> Option<u64>",
        r#"pub fn min_grid_path_sum(grid: &[Vec<u64>]) -> Option<u64> {
    let rows = grid.len();
    let cols = grid.first()?.len();
    if rows == 0 || cols == 0 {
        return None;
    }
    let mut dp = vec![u64::MAX; cols];
    for (r, row) in grid.iter().enumerate() {
        for (c, &val) in row.iter().enumerate() {
            dp[c] = match (r, c) {
                (0, 0) => val,
                (0, _) => dp[c - 1] + val,
                (_, 0) => dp[0] + val,
                _ => dp[c].min(dp[c - 1]) + val,
            };
        }
    }
    Some(dp[cols - 1])
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(min_grid_path_sum(&[vec![1, 3, 1], vec![1, 5, 1], vec![4, 2, 1]]), Some(7)); } }"#
    ),
    task!(
        "rv98x_119_game_of_life_step",
        "matrix_grid_algos",
        "Compute the next generation of Conway's Game of Life (8-neighbor rules) for a rectangular `bool` grid without modifying `board` in-place.",
        "pub fn life_next_gen(board: &[Vec<bool>]) -> Vec<Vec<bool>>",
        r#"pub fn life_next_gen(board: &[Vec<bool>]) -> Vec<Vec<bool>> {
    let rows = board.len();
    let Some(cols) = board.first().map(Vec::len) else {
        return Vec::new();
    };
    let mut next = vec![vec![false; cols]; rows];
    for r in 0..rows {
        for c in 0..cols {
            let mut live_nb = 0u8;
            for dr in -1isize..=1 {
                for dc in -1isize..=1 {
                    if dr == 0 && dc == 0 {
                        continue;
                    }
                    if let (Some(nr), Some(nc)) = (r.checked_add_signed(dr), c.checked_add_signed(dc))
                        && nr < rows
                        && nc < cols
                        && board[nr][nc]
                    {
                        live_nb += 1;
                    }
                }
            }
            next[r][c] = matches!((board[r][c], live_nb), (true, 2 | 3) | (false, 3));
        }
    }
    next
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let b = vec![vec![false, true, false], vec![false, true, false], vec![false, true, false]]; let n = life_next_gen(&b); assert_eq!(n, vec![vec![false, false, false], vec![true, true, true], vec![false, false, false]]); } }"#
    ),
    task!(
        "rv98x_120_diagonal_traverse",
        "matrix_grid_algos",
        "Traverse an `r x c` matrix along anti-diagonals (`r + c = const`) alternating upward-right (even diagonals) and downward-left (odd diagonals).",
        "pub fn diagonal_zigzag(mat: &[Vec<i32>]) -> Vec<i32>",
        r#"pub fn diagonal_zigzag(mat: &[Vec<i32>]) -> Vec<i32> {
    let rows = mat.len();
    let Some(cols) = mat.first().map(Vec::len) else {
        return Vec::new();
    };
    if cols == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(rows * cols);
    for d in 0..=(rows + cols - 2) {
        if d % 2 == 0 {
            let r_start = d.min(rows - 1);
            let r_end = d.saturating_sub(cols - 1);
            for r in (r_end..=r_start).rev() {
                out.push(mat[r][d - r]);
            }
        } else {
            let r_start = d.saturating_sub(cols - 1);
            let r_end = d.min(rows - 1);
            for r in r_start..=r_end {
                out.push(mat[r][d - r]);
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(diagonal_zigzag(&[vec![1, 2, 3], vec![4, 5, 6], vec![7, 8, 9]]), vec![1, 2, 4, 7, 5, 3, 6, 8, 9]); } }"#
    ),
];
