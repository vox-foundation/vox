//! Milestone v9.9 Rust 2024 bank part 2: collections, trait bounds, heaps, graphs & intervals (66 tasks).

use crate::corpus::rust_v98_exec::bank::CuratedRustTask;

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

pub fn tasks() -> Vec<CuratedRustTask> {
    let mut v = Vec::with_capacity(70);
    v.extend_from_slice(COLLECTIONS_AND_TRAITS);
    v.extend_from_slice(GRAPH_AND_INTERVALS);
    v
}

const COLLECTIONS_AND_TRAITS: &[CuratedRustTask] = &[
    task!(
        "rv99_067_invert_btree_sets",
        "collections_order",
        "Group keys of `input` by their `u32` value into a `BTreeMap<u32, Vec<String>>` with keys sorted ascending.",
        "pub fn group_keys_by_value(input: &std::collections::HashMap<String, u32>) -> std::collections::BTreeMap<u32, Vec<String>>",
        r#"use std::collections::{BTreeMap, HashMap};

pub fn group_keys_by_value(input: &HashMap<String, u32>) -> BTreeMap<u32, Vec<String>> {
    let mut out: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (k, &v) in input {
        out.entry(v).or_default().push(k.clone());
    }
    for keys in out.values_mut() {
        keys.sort_unstable();
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = HashMap::from([("b".into(), 2), ("a".into(), 2), ("c".into(), 1)]); let g = group_keys_by_value(&m); assert_eq!(g.get(&1), Some(&vec!["c".into()])); assert_eq!(g.get(&2), Some(&vec!["a".into(), "b".into()])); } }"#
    ),
    task!(
        "rv99_068_generic_set_intersection_sorted",
        "trait_generics",
        "Return sorted unique elements present in both slices `a` and `b` for any `T: Ord + Clone`.",
        "pub fn sorted_intersection<T: Ord + Clone>(a: &[T], b: &[T]) -> Vec<T>",
        r#"use std::collections::BTreeSet;

pub fn sorted_intersection<T: Ord + Clone>(a: &[T], b: &[T]) -> Vec<T> {
    let sa: BTreeSet<&T> = a.iter().collect();
    let sb: BTreeSet<&T> = b.iter().collect();
    sa.intersection(&sb).map(|&x| x.clone()).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sorted_intersection(&[3, 1, 2, 2], &[2, 4, 3]), vec![2, 3]); } }"#
    ),
    task!(
        "rv99_069_generic_set_difference_sorted",
        "trait_generics",
        "Return sorted unique elements present in `a` and absent from `b` for any `T: Ord + Clone`.",
        "pub fn sorted_difference<T: Ord + Clone>(a: &[T], b: &[T]) -> Vec<T>",
        r#"use std::collections::BTreeSet;

pub fn sorted_difference<T: Ord + Clone>(a: &[T], b: &[T]) -> Vec<T> {
    let sa: BTreeSet<&T> = a.iter().collect();
    let sb: BTreeSet<&T> = b.iter().collect();
    sa.difference(&sb).map(|&x| x.clone()).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sorted_difference(&[5, 2, 3, 2], &[3]), vec![2, 5]); } }"#
    ),
    task!(
        "rv99_070_k_smallest_unique",
        "collections_order",
        "Return the `k` smallest distinct items from `items` in ascending order.",
        "pub fn k_smallest_distinct<T: Ord + Clone>(items: &[T], k: usize) -> Vec<T>",
        r#"use std::collections::BTreeSet;

pub fn k_smallest_distinct<T: Ord + Clone>(items: &[T], k: usize) -> Vec<T> {
    let set: BTreeSet<&T> = items.iter().collect();
    set.into_iter().take(k).cloned().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(k_smallest_distinct(&[5, 1, 3, 1, 2], 3), vec![1, 2, 3]); assert!(k_smallest_distinct(&[1, 2], 0).is_empty()); } }"#
    ),
    task!(
        "rv99_071_frequency_map_generic",
        "trait_generics",
        "Count occurrences of each item in `items` for `T: Eq + std::hash::Hash + Clone`.",
        "pub fn count_frequencies<T: Eq + std::hash::Hash + Clone>(items: &[T]) -> std::collections::HashMap<T, usize>",
        r#"use std::collections::HashMap;
use std::hash::Hash;

pub fn count_frequencies<T: Eq + Hash + Clone>(items: &[T]) -> HashMap<T, usize> {
    let mut map = HashMap::new();
    for item in items {
        *map.entry(item.clone()).or_insert(0) += 1;
    }
    map
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = count_frequencies(&["a", "b", "a"]); assert_eq!(m.get("a"), Some(&2)); assert_eq!(m.get("b"), Some(&1)); } }"#
    ),
    task!(
        "rv99_072_min_heap_drain_pairs",
        "collections_order",
        "Return `(cost, label)` pairs sorted by ascending `cost`, breaking ties lexicographically ascending by `label`, using a min-heap (`Reverse`).",
        "pub fn sort_pairs_min_heap(items: &[(u64, &str)]) -> Vec<(u64, String)>",
        r#"use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub fn sort_pairs_min_heap(items: &[(u64, &str)]) -> Vec<(u64, String)> {
    let mut heap: BinaryHeap<Reverse<(u64, &str)>> = items.iter().map(|&(c, s)| Reverse((c, s))).collect();
    let mut out = Vec::with_capacity(items.len());
    while let Some(Reverse((c, s))) = heap.pop() {
        out.push((c, s.to_string()));
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let d = [(5, "b"), (2, "z"), (2, "a")]; assert_eq!(sort_pairs_min_heap(&d), vec![(2, "a".into()), (2, "z".into()), (5, "b".into())]); } }"#
    ),
    task!(
        "rv99_073_bounded_median_two_heaps",
        "collections_order",
        "Compute the running floor median after each insertion in `stream` (lower middle when count is even).",
        "pub fn running_floor_medians(stream: &[i64]) -> Vec<i64>",
        r#"use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub fn running_floor_medians(stream: &[i64]) -> Vec<i64> {
    let mut low: BinaryHeap<i64> = BinaryHeap::new();
    let mut high: BinaryHeap<Reverse<i64>> = BinaryHeap::new();
    let mut out = Vec::with_capacity(stream.len());
    for &x in stream {
        if low.peek().is_none_or(|&top| x <= top) {
            low.push(x);
        } else {
            high.push(Reverse(x));
        }
        if low.len() > high.len() + 1 {
            if let Some(v) = low.pop() {
                high.push(Reverse(v));
            }
        } else if high.len() > low.len() {
            if let Some(Reverse(v)) = high.pop() {
                low.push(v);
            }
        }
        if let Some(&med) = low.peek() {
            out.push(med);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(running_floor_medians(&[5, 15, 1, 3]), vec![5, 5, 5, 3]); } }"#
    ),
    task!(
        "rv99_074_stable_sort_tuples_by_score",
        "collections_order",
        "Given `&[(&str, i64)]`, return owned names sorted by descending score and ascending original index on tie.",
        "pub fn rank_names_stable(entries: &[(&str, i64)]) -> Vec<String>",
        r#"pub fn rank_names_stable(entries: &[(&str, i64)]) -> Vec<String> {
    let mut idxs: Vec<usize> = (0..entries.len()).collect();
    idxs.sort_by(|&a, &b| entries[b].1.cmp(&entries[a].1).then_with(|| a.cmp(&b)));
    idxs.into_iter().map(|i| entries[i].0.to_string()).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let e = [("bob", 10), ("ada", 20), ("cal", 20)]; assert_eq!(rank_names_stable(&e), vec!["ada", "cal", "bob"]); } }"#
    ),
    task!(
        "rv99_075_partition_by_predicate_cloned",
        "trait_generics",
        "Split `items` into `(matching, non_matching)` vectors preserving order using `Clone`.",
        "pub fn partition_clone<T: Clone, F>(items: &[T], mut pred: F) -> (Vec<T>, Vec<T>) where F: FnMut(&T) -> bool",
        r#"pub fn partition_clone<T: Clone, F>(items: &[T], mut pred: F) -> (Vec<T>, Vec<T>)
where
    F: FnMut(&T) -> bool,
{
    let mut yes = Vec::new();
    let mut no = Vec::new();
    for x in items {
        if pred(x) {
            yes.push(x.clone());
        } else {
            no.push(x.clone());
        }
    }
    (yes, no)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(partition_clone(&[1, 4, 2, 5], |&x| x > 2), (vec![4, 5], vec![1, 2])); } }"#
    ),
    task!(
        "rv99_076_index_by_id_map",
        "collections_order",
        "Build a `HashMap` indexing items by `key_fn`, keeping the first item if duplicate keys occur.",
        "pub fn index_first_by_key<T: Clone, K: Eq + std::hash::Hash, F>(items: &[T], mut key_fn: F) -> std::collections::HashMap<K, T> where F: FnMut(&T) -> K",
        r#"use std::collections::HashMap;
use std::hash::Hash;

pub fn index_first_by_key<T: Clone, K: Eq + Hash, F>(items: &[T], mut key_fn: F) -> HashMap<K, T>
where
    F: FnMut(&T) -> K,
{
    let mut map = HashMap::new();
    for item in items {
        let key = key_fn(item);
        map.entry(key).or_insert_with(|| item.clone());
    }
    map
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = index_first_by_key(&[(1, "first"), (1, "second"), (2, "two")], |r| r.0); assert_eq!(m.get(&1), Some(&(1, "first"))); } }"#
    ),
    task!(
        "rv99_077_merge_sorted_dedup_arrays",
        "collections_order",
        "Merge two ascending sorted slices `a` and `b` into one ascending sorted `Vec<i64>` deduplicating equal elements.",
        "pub fn union_sorted_i64(a: &[i64], b: &[i64]) -> Vec<i64>",
        r#"pub fn union_sorted_i64(a: &[i64], b: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0usize, 0usize);
    let mut push_unique = |val: i64| {
        if out.last().copied() != Some(val) {
            out.push(val);
        }
    };
    while i < a.len() && j < b.len() {
        if a[i] <= b[j] {
            push_unique(a[i]);
            i += 1;
        } else {
            push_unique(b[j]);
            j += 1;
        }
    }
    while i < a.len() {
        push_unique(a[i]);
        i += 1;
    }
    while j < b.len() {
        push_unique(b[j]);
        j += 1;
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(union_sorted_i64(&[1, 2, 2, 5], &[2, 3, 5, 6]), vec![1, 2, 3, 5, 6]); } }"#
    ),
    task!(
        "rv99_078_dequeue_sliding_sum",
        "collections_order",
        "Compute the sum of each contiguous window of length `k` across `nums` (`vec![]` if `k == 0` or `k > nums.len()`).",
        "pub fn sliding_window_sums(nums: &[i64], k: usize) -> Vec<i64>",
        r#"pub fn sliding_window_sums(nums: &[i64], k: usize) -> Vec<i64> {
    if k == 0 || k > nums.len() {
        return Vec::new();
    }
    let mut sum: i64 = nums[..k].iter().sum();
    let mut out = Vec::with_capacity(nums.len() - k + 1);
    out.push(sum);
    for i in k..nums.len() {
        sum += nums[i] - nums[i - k];
        out.push(sum);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sliding_window_sums(&[1, 3, 5, 7], 2), vec![4, 8, 12]); assert!(sliding_window_sums(&[1], 0).is_empty()); } }"#
    ),
    task!(
        "rv99_079_tree_map_range_sum",
        "collections_order",
        "Sum all values in `map` whose keys lie in closed range `[lo, hi]` (`0` if `lo > hi`).",
        "pub fn btree_range_sum(map: &std::collections::BTreeMap<i64, i64>, lo: i64, hi: i64) -> i64",
        r#"use std::collections::BTreeMap;

pub fn btree_range_sum(map: &BTreeMap<i64, i64>, lo: i64, hi: i64) -> i64 {
    if lo > hi {
        return 0;
    }
    map.range(lo..=hi).map(|(_, &v)| v).sum()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = BTreeMap::from([(1, 10), (3, 20), (5, 30), (9, 40)]); assert_eq!(btree_range_sum(&m, 2, 6), 50); assert_eq!(btree_range_sum(&m, 6, 2), 0); } }"#
    ),
    task!(
        "rv99_080_group_sum_generic_key",
        "trait_generics",
        "Aggregate `(K, i64)` items by summing weights per `K` into a sorted `BTreeMap<K, i64>` (`K: Ord + Clone`).",
        "pub fn aggregate_weights_by_key<K: Ord + Clone>(items: &[(K, i64)]) -> std::collections::BTreeMap<K, i64>",
        r#"use std::collections::BTreeMap;

pub fn aggregate_weights_by_key<K: Ord + Clone>(items: &[(K, i64)]) -> BTreeMap<K, i64> {
    let mut totals = BTreeMap::new();
    for (k, w) in items {
        *totals.entry(k.clone()).or_insert(0) += *w;
    }
    totals
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = aggregate_weights_by_key(&[("b", 3), ("a", 2), ("b", -1)]); assert_eq!(m.get("a"), Some(&2)); assert_eq!(m.get("b"), Some(&2)); } }"#
    ),
    task!(
        "rv99_081_ring_recent_items",
        "collections_order",
        "Maintain the last `cap` pushed values from `inputs` using `VecDeque` (`vec![]` if `cap == 0`).",
        "pub fn keep_last_n(cap: usize, inputs: &[i64]) -> Vec<i64>",
        r#"use std::collections::VecDeque;

pub fn keep_last_n(cap: usize, inputs: &[i64]) -> Vec<i64> {
    if cap == 0 {
        return Vec::new();
    }
    let mut dq = VecDeque::with_capacity(cap);
    for &x in inputs {
        if dq.len() == cap {
            dq.pop_front();
        }
        dq.push_back(x);
    }
    dq.into_iter().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(keep_last_n(3, &[1, 2, 3, 4, 5]), vec![3, 4, 5]); assert!(keep_last_n(0, &[1, 2]).is_empty()); } }"#
    ),
    task!(
        "rv99_082_mode_tiebreak_smallest",
        "collections_order",
        "Find the most frequent value in `items`, breaking ties in favor of the smallest `T`; return `None` if `items` is empty.",
        "pub fn mode_smallest<T: Ord + Clone>(items: &[T]) -> Option<T>",
        r#"use std::collections::BTreeMap;

pub fn mode_smallest<T: Ord + Clone>(items: &[T]) -> Option<T> {
    let mut counts: BTreeMap<&T, usize> = BTreeMap::new();
    for item in items {
        *counts.entry(item).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .max_by(|(ka, ca), (kb, cb)| ca.cmp(cb).then_with(|| kb.cmp(ka)))
        .map(|(k, _)| k.clone())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(mode_smallest(&[3, 1, 2, 2, 1]), Some(1)); assert_eq!(mode_smallest::<i32>(&[]), None); } }"#
    ),
    task!(
        "rv99_083_chunk_by_key_changes",
        "trait_generics",
        "Split `items` into contiguous groups whenever `key_fn(&item)` changes (`Vec<Vec<T>>`).",
        "pub fn split_groups_on_change<T: Clone, K: PartialEq, F>(items: &[T], mut key_fn: F) -> Vec<Vec<T>> where F: FnMut(&T) -> K",
        r#"pub fn split_groups_on_change<T: Clone, K: PartialEq, F>(items: &[T], mut key_fn: F) -> Vec<Vec<T>>
where
    F: FnMut(&T) -> K,
{
    let mut groups: Vec<Vec<T>> = Vec::new();
    let mut prev_key: Option<K> = None;
    for item in items {
        let k = key_fn(item);
        if prev_key.as_ref().is_some_and(|pk| *pk == k) {
            if let Some(last) = groups.last_mut() {
                last.push(item.clone());
            }
        } else {
            groups.push(vec![item.clone()]);
            prev_key = Some(k);
        }
    }
    groups
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_groups_on_change(&[1, 3, 2, 4, 5], |&x| x % 2), vec![vec![1, 3], vec![2, 4], vec![5]]); } }"#
    ),
    task!(
        "rv99_084_bsearch_closest_value",
        "collections_order",
        "Return the element in non-empty ascending sorted slice `sorted` closest to `target` (smaller value on tie); `None` if empty.",
        "pub fn closest_in_sorted(sorted: &[i64], target: i64) -> Option<i64>",
        r#"pub fn closest_in_sorted(sorted: &[i64], target: i64) -> Option<i64> {
    if sorted.is_empty() {
        return None;
    }
    let idx = sorted.partition_point(|&x| x < target);
    if idx == 0 {
        return Some(sorted[0]);
    }
    if idx == sorted.len() {
        return Some(sorted[sorted.len() - 1]);
    }
    let lo = sorted[idx - 1];
    let hi = sorted[idx];
    if target.abs_diff(lo) <= target.abs_diff(hi) {
        Some(lo)
    } else {
        Some(hi)
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(closest_in_sorted(&[2, 6, 10], 4), Some(2)); assert_eq!(closest_in_sorted(&[2, 6, 10], 9), Some(10)); assert_eq!(closest_in_sorted(&[], 0), None); } }"#
    ),
    task!(
        "rv99_085_histogram_buckets",
        "collections_order",
        "Count how many `values` fall into each bucket `value / width` (for non-negative `u64` values, `None` if `width == 0`).",
        "pub fn bucket_counts(values: &[u64], width: u64) -> Option<std::collections::BTreeMap<u64, usize>>",
        r#"use std::collections::BTreeMap;

pub fn bucket_counts(values: &[u64], width: u64) -> Option<BTreeMap<u64, usize>> {
    if width == 0 {
        return None;
    }
    let mut map = BTreeMap::new();
    for &v in values {
        *map.entry(v / width).or_insert(0) += 1;
    }
    Some(map)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let b = bucket_counts(&[0, 9, 10, 25], 10).unwrap(); assert_eq!(b.get(&0), Some(&2)); assert_eq!(b.get(&1), Some(&1)); assert_eq!(b.get(&2), Some(&1)); assert_eq!(bucket_counts(&[1], 0), None); } }"#
    ),
    task!(
        "rv99_086_flatten_btree_ranges",
        "collections_order",
        "Flatten a `BTreeMap<String, Vec<i32>>` into sorted `(key, value)` pairs preserving order inside each key's slice.",
        "pub fn flatten_map_lists(map: &std::collections::BTreeMap<String, Vec<i32>>) -> Vec<(String, i32)>",
        r#"use std::collections::BTreeMap;

pub fn flatten_map_lists(map: &BTreeMap<String, Vec<i32>>) -> Vec<(String, i32)> {
    let mut out = Vec::new();
    for (k, vals) in map {
        for &v in vals {
            out.push((k.clone(), v));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = BTreeMap::from([("b".into(), vec![2]), ("a".into(), vec![1, 3])]); assert_eq!(flatten_map_lists(&m), vec![("a".into(), 1), ("a".into(), 3), ("b".into(), 2)]); } }"#
    ),
    task!(
        "rv99_087_two_sum_unsorted_values",
        "collections_order",
        "Return `Some((a, b))` with `a <= b` if two distinct indices in `nums` sum to `target`, else `None` (prefer any pair found first).",
        "pub fn find_pair_summing_to(nums: &[i64], target: i64) -> Option<(i64, i64)>",
        r#"use std::collections::HashSet;

pub fn find_pair_summing_to(nums: &[i64], target: i64) -> Option<(i64, i64)> {
    let mut seen = HashSet::new();
    for &x in nums {
        if let Some(need) = target.checked_sub(x) && seen.contains(&need) {
            return Some(if need <= x { (need, x) } else { (x, need) });
        }
        seen.insert(x);
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(find_pair_summing_to(&[4, 1, 7, 2], 9), Some((2, 7))); assert_eq!(find_pair_summing_to(&[4, 4], 8), Some((4, 4))); assert_eq!(find_pair_summing_to(&[4], 8), None); } }"#
    ),
    task!(
        "rv99_088_sort_by_key_descending",
        "trait_generics",
        "Return a cloned vector of `items` sorted descending by `key_fn(&item)` preserving relative order on tie.",
        "pub fn sorted_desc_by<T: Clone, K: Ord, F>(items: &[T], mut key_fn: F) -> Vec<T> where F: FnMut(&T) -> K",
        r#"pub fn sorted_desc_by<T: Clone, K: Ord, F>(items: &[T], mut key_fn: F) -> Vec<T>
where
    F: FnMut(&T) -> K,
{
    let mut indexed: Vec<(K, usize)> = items.iter().enumerate().map(|(i, x)| (key_fn(x), i)).collect();
    indexed.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    indexed.into_iter().map(|(_, i)| items[i].clone()).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sorted_desc_by(&["a", "bb", "cc", "ddd"], |s| s.len()), vec!["ddd", "bb", "cc", "a"]); } }"#
    ),
    task!(
        "rv99_089_trie_longest_match",
        "collections_order",
        "Given dictionary words `dict` and query `text`, return the longest word in `dict` that is a prefix of `text` (`None` if none matches).",
        "pub fn longest_dict_prefix<'a>(dict: &'a [&'a str], text: &str) -> Option<&'a str>",
        r#"pub fn longest_dict_prefix<'a>(dict: &'a [&'a str], text: &str) -> Option<&'a str> {
    let mut best: Option<&'a str> = None;
    for &w in dict {
        if text.starts_with(w) && best.is_none_or(|b| w.len() > b.len()) {
            best = Some(w);
        }
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(longest_dict_prefix(&["v", "vox", "vo"], "vox_cli"), Some("vox")); assert_eq!(longest_dict_prefix(&["abc"], "xyz"), None); } }"#
    ),
    task!(
        "rv99_090_map_default_lookup_chain",
        "collections_order",
        "Look up `key` across `layers` in priority order (`layers[0]` highest), returning the first cloned value or `default.clone()`.",
        "pub fn lookup_layered_value<T: Clone>(layers: &[std::collections::HashMap<String, T>], key: &str, default: &T) -> T",
        r#"use std::collections::HashMap;

pub fn lookup_layered_value<T: Clone>(layers: &[HashMap<String, T>], key: &str, default: &T) -> T {
    for layer in layers {
        if let Some(v) = layer.get(key) {
            return v.clone();
        }
    }
    default.clone()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let l1 = HashMap::from([("k".into(), 10)]); let l2 = HashMap::from([("k".into(), 20), ("m".into(), 30)]); assert_eq!(lookup_layered_value(&[l1, l2], "m", &99), 30); } }"#
    ),
    task!(
        "rv99_091_multi_key_count_table",
        "collections_order",
        "Count occurrences of `(domain, code)` pairs and return them sorted ascending by `(domain, code)` alongside their counts.",
        "pub fn tally_domain_codes(events: &[(&str, u16)]) -> Vec<(String, u16, usize)>",
        r#"use std::collections::BTreeMap;

pub fn tally_domain_codes(events: &[(&str, u16)]) -> Vec<(String, u16, usize)> {
    let mut counts: BTreeMap<(&str, u16), usize> = BTreeMap::new();
    for &(dom, code) in events {
        *counts.entry((dom, code)).or_insert(0) += 1;
    }
    counts.into_iter().map(|((d, c), n)| (d.to_string(), c, n)).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(tally_domain_codes(&[("http", 500), ("http", 200), ("http", 500)]), vec![("http".into(), 200, 1), ("http".into(), 500, 2)]); } }"#
    ),
    task!(
        "rv99_092_rank_frequency_pairs",
        "collections_order",
        "Count occurrences of each element in `items` and return `(item, count)` pairs sorted descending by count, breaking ties ascending by item.",
        "pub fn ranked_frequencies<T: Ord + std::hash::Hash + Clone>(items: &[T]) -> Vec<(T, usize)>",
        r#"use std::collections::HashMap;
use std::hash::Hash;

pub fn ranked_frequencies<T: Ord + Hash + Clone>(items: &[T]) -> Vec<(T, usize)> {
    let mut counts: HashMap<&T, usize> = HashMap::new();
    for item in items {
        *counts.entry(item).or_insert(0) += 1;
    }
    let mut pairs: Vec<(T, usize)> = counts
        .into_iter()
        .map(|(k, c)| (k.clone(), c))
        .collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    pairs
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(ranked_frequencies(&["b", "a", "b", "c", "a", "b"]), vec![("b", 3), ("a", 2), ("c", 1)]); } }"#
    ),
    task!(
        "rv99_093_disjoint_slices_check",
        "trait_generics",
        "Return `true` iff `a` and `b` share no common elements (`T: Eq + Hash`).",
        "pub fn are_slices_disjoint<T: Eq + std::hash::Hash>(a: &[T], b: &[T]) -> bool",
        r#"use std::collections::HashSet;
use std::hash::Hash;

pub fn are_slices_disjoint<T: Eq + Hash>(a: &[T], b: &[T]) -> bool {
    let set: HashSet<&T> = a.iter().collect();
    b.iter().all(|x| !set.contains(x))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(are_slices_disjoint(&[1, 2], &[3, 4])); assert!(!are_slices_disjoint(&[1, 2], &[2, 3])); } }"#
    ),
    task!(
        "rv99_094_top_k_min_items",
        "collections_order",
        "Return the `k` smallest elements (with duplicates preserved) from `items` in ascending order using `clone()`.",
        "pub fn smallest_k_elements<T: Ord + Clone>(items: &[T], k: usize) -> Vec<T>",
        r#"pub fn smallest_k_elements<T: Ord + Clone>(items: &[T], k: usize) -> Vec<T> {
    let mut out = items.to_vec();
    out.sort();
    out.truncate(k);
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(smallest_k_elements(&[9, 2, 5, 2, 7], 3), vec![2, 2, 5]); } }"#
    ),
    task!(
        "rv99_095_symmetric_diff_strings",
        "collections_order",
        "Return sorted unique strings occurring in exactly one of `a` or `b`.",
        "pub fn symmetric_diff_strs(a: &[&str], b: &[&str]) -> Vec<String>",
        r#"use std::collections::BTreeSet;

pub fn symmetric_diff_strs(a: &[&str], b: &[&str]) -> Vec<String> {
    let sa: BTreeSet<&str> = a.iter().copied().collect();
    let sb: BTreeSet<&str> = b.iter().copied().collect();
    sa.symmetric_difference(&sb).map(|s| (*s).to_string()).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(symmetric_diff_strs(&["x", "y"], &["y", "z"]), vec!["x", "z"]); } }"#
    ),
    task!(
        "rv99_096_coalesce_weighted_buckets",
        "collections_order",
        "Given `(timestamp_sec, value)` pairs and `bucket_secs > 0`, sum values per bucket `timestamp_sec / bucket_secs` in ascending bucket order (`None` if `bucket_secs == 0`).",
        "pub fn aggregate_time_buckets(points: &[(u64, i64)], bucket_secs: u64) -> Option<Vec<(u64, i64)>>",
        r#"use std::collections::BTreeMap;

pub fn aggregate_time_buckets(points: &[(u64, i64)], bucket_secs: u64) -> Option<Vec<(u64, i64)>> {
    if bucket_secs == 0 {
        return None;
    }
    let mut map: BTreeMap<u64, i64> = BTreeMap::new();
    for &(ts, v) in points {
        *map.entry(ts / bucket_secs).or_insert(0) += v;
    }
    Some(map.into_iter().collect())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(aggregate_time_buckets(&[(65, 3), (5, 2), (61, 4)], 60), Some(vec![(0, 2), (1, 7)])); assert_eq!(aggregate_time_buckets(&[], 0), None); } }"#
    ),
    task!(
        "rv99_097_priority_scheduler_order",
        "collections_order",
        "Given tasks `(id, weight, cost)`, pick task ids in descending order of `weight`, breaking ties by ascending `cost`, then ascending `id`.",
        "pub fn schedule_task_order(tasks: &[(u32, i32, u32)]) -> Vec<u32>",
        r#"pub fn schedule_task_order(tasks: &[(u32, i32, u32)]) -> Vec<u32> {
    let mut copy = tasks.to_vec();
    copy.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.cmp(&b.2)).then_with(|| a.0.cmp(&b.0)));
    copy.into_iter().map(|t| t.0).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(schedule_task_order(&[(3, 10, 5), (1, 10, 5), (2, 10, 2), (4, 20, 9)]), vec![4, 2, 1, 3]); } }"#
    ),
    task!(
        "rv99_098_map_invert_unique",
        "collections_order",
        "Invert a `&HashMap<String, String>` assuming unique values; return `Err(dup_value)` if two keys share the same value.",
        "pub fn invert_bijection(map: &std::collections::HashMap<String, String>) -> Result<std::collections::BTreeMap<String, String>, String>",
        r#"use std::collections::{BTreeMap, HashMap};

pub fn invert_bijection(map: &HashMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for (k, v) in map {
        if out.insert(v.clone(), k.clone()).is_some() {
            return Err(v.clone());
        }
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let ok_m = HashMap::from([("a".into(), "1".into()), ("b".into(), "2".into())]); assert_eq!(invert_bijection(&ok_m).unwrap().get("1"), Some(&"a".into())); let dup_m = HashMap::from([("a".into(), "x".into()), ("b".into(), "x".into())]); assert_eq!(invert_bijection(&dup_m), Err("x".into())); } }"#
    ),
];

const GRAPH_AND_INTERVALS: &[CuratedRustTask] = &[
    task!(
        "rv99_099_graph_out_in_degrees",
        "graph_algos",
        "Compute `(in_degree, out_degree)` for each node `0..n` from directed edges `(u, v)`, ignoring out-of-range edges.",
        "pub fn compute_degrees(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)>",
        r#"pub fn compute_degrees(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut deg = vec![(0usize, 0usize); n];
    for &(u, v) in edges {
        if u < n && v < n {
            deg[u].1 += 1;
            deg[v].0 += 1;
        }
    }
    deg
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(compute_degrees(3, &[(0, 1), (0, 2), (9, 1)]), vec![(0, 2), (1, 0), (1, 0)]); } }"#
    ),
    task!(
        "rv99_100_bfs_distance_table",
        "graph_algos",
        "Return `Vec<Option<usize>>` giving shortest unweighted directed edge distance from `src` to each node `0..n` (`None` if unreachable or `src >= n`), ignoring out-of-range edges.",
        "pub fn bfs_all_distances(n: usize, edges: &[(usize, usize)], src: usize) -> Vec<Option<usize>>",
        r#"use std::collections::VecDeque;

pub fn bfs_all_distances(n: usize, edges: &[(usize, usize)], src: usize) -> Vec<Option<usize>> {
    let mut dist = vec![None; n];
    if src >= n {
        return dist;
    }
    let mut adj = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n {
            adj[u].push(v);
        }
    }
    let mut q = VecDeque::new();
    dist[src] = Some(0);
    q.push_back(src);
    while let Some(u) = q.pop_front() {
        let d = dist[u].unwrap_or(0);
        for &v in &adj[u] {
            if dist[v].is_none() {
                dist[v] = Some(d + 1);
                q.push_back(v);
            }
        }
    }
    dist
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(bfs_all_distances(4, &[(0, 1), (1, 2)], 0), vec![Some(0), Some(1), Some(2), None]); } }"#
    ),
    task!(
        "rv99_101_is_dag_tree_rooted",
        "graph_algos",
        "Return `true` iff directed graph `(n, edges)` has `n > 0` nodes, exactly one root (`in_degree == 0`), every other node has `in_degree == 1`, and all nodes are reachable from the root.",
        "pub fn is_rooted_arborescence(n: usize, edges: &[(usize, usize)]) -> bool",
        r#"use std::collections::VecDeque;

pub fn is_rooted_arborescence(n: usize, edges: &[(usize, usize)]) -> bool {
    if n == 0 || edges.len() != n - 1 {
        return false;
    }
    let mut adj = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for &(u, v) in edges {
        if u >= n || v >= n {
            return false;
        }
        adj[u].push(v);
        indeg[v] += 1;
    }
    let roots: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    if roots.len() != 1 || (0..n).any(|i| i != roots[0] && indeg[i] != 1) {
        return false;
    }
    let mut seen = vec![false; n];
    let mut q = VecDeque::new();
    seen[roots[0]] = true;
    q.push_back(roots[0]);
    let mut count = 0usize;
    while let Some(u) = q.pop_front() {
        count += 1;
        for &v in &adj[u] {
            if !seen[v] {
                seen[v] = true;
                q.push_back(v);
            }
        }
    }
    count == n
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(is_rooted_arborescence(3, &[(0, 1), (0, 2)])); assert!(!is_rooted_arborescence(3, &[(0, 1), (1, 0)])); assert!(!is_rooted_arborescence(4, &[(0, 1), (2, 3), (3, 2)])); } }"#
    ),
    task!(
        "rv99_102_count_graph_sources_sinks",
        "graph_algos",
        "Count `(num_sources, num_sinks)` in directed graph `0..n` (`source` has `in_degree == 0`, `sink` has `out_degree == 0`, deduplicating parallel edges and ignoring out-of-range edges).",
        "pub fn count_sources_and_sinks(n: usize, edges: &[(usize, usize)]) -> (usize, usize)",
        r#"use std::collections::HashSet;

pub fn count_sources_and_sinks(n: usize, edges: &[(usize, usize)]) -> (usize, usize) {
    let mut indeg = vec![0usize; n];
    let mut outdeg = vec![0usize; n];
    let mut seen = HashSet::new();
    for &(u, v) in edges {
        if u < n && v < n && seen.insert((u, v)) {
            outdeg[u] += 1;
            indeg[v] += 1;
        }
    }
    let sources = indeg.iter().filter(|&&d| d == 0).count();
    let sinks = outdeg.iter().filter(|&&d| d == 0).count();
    (sources, sinks)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_sources_and_sinks(3, &[(0, 1), (1, 2)]), (1, 1)); } }"#
    ),
    task!(
        "rv99_103_dsu_same_component_queries",
        "graph_algos",
        "Build an undirected Union-Find structure from `edges` over `0..n`, then answer each `(a, b)` in `queries` (`false` if `a >= n || b >= n`).",
        "pub fn query_connectivity(n: usize, edges: &[(usize, usize)], queries: &[(usize, usize)]) -> Vec<bool>",
        r#"pub fn query_connectivity(n: usize, edges: &[(usize, usize)], queries: &[(usize, usize)]) -> Vec<bool> {
    let mut parent: Vec<usize> = (0..n).collect();
    let find = |p: &mut [usize], mut x: usize| -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    };
    for &(u, v) in edges {
        if u < n && v < n {
            let ru = find(&mut parent, u);
            let rv = find(&mut parent, v);
            if ru != rv {
                parent[rv] = ru;
            }
        }
    }
    queries
        .iter()
        .map(|&(a, b)| a < n && b < n && find(&mut parent, a) == find(&mut parent, b))
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(query_connectivity(4, &[(0, 1), (1, 2)], &[(0, 2), (0, 3), (0, 9)]), vec![true, false, false]); } }"#
    ),
    task!(
        "rv99_104_cycle_in_undirected_graph",
        "graph_algos",
        "Return `true` iff an undirected graph over `0..n` contains any cycle (including self-loops or parallel edges; ignore out-of-range edges).",
        "pub fn has_undirected_cycle(n: usize, edges: &[(usize, usize)]) -> bool",
        r#"pub fn has_undirected_cycle(n: usize, edges: &[(usize, usize)]) -> bool {
    let mut parent: Vec<usize> = (0..n).collect();
    let find = |p: &mut [usize], mut x: usize| -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    };
    for &(u, v) in edges {
        if u >= n || v >= n {
            continue;
        }
        let ru = find(&mut parent, u);
        let rv = find(&mut parent, v);
        if ru == rv {
            return true;
        }
        parent[rv] = ru;
    }
    false
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(has_undirected_cycle(3, &[(0, 1), (1, 2), (2, 0)])); assert!(!has_undirected_cycle(4, &[(0, 1), (2, 3)])); } }"#
    ),
    task!(
        "rv99_105_reverse_directed_graph_adj",
        "graph_algos",
        "Return sorted unique reverse adjacency lists (`adj[v]` contains `u` for every valid edge `(u, v)`) over `0..n`.",
        "pub fn reverse_adjacency(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>>",
        r#"pub fn reverse_adjacency(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut rev = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n {
            rev[v].push(u);
        }
    }
    for list in &mut rev {
        list.sort_unstable();
        list.dedup();
    }
    rev
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(reverse_adjacency(3, &[(2, 0), (1, 0), (1, 0)]), vec![vec![1, 2], vec![], vec![]]); } }"#
    ),
    task!(
        "rv99_106_dag_transitive_reach_count",
        "graph_algos",
        "Return how many distinct nodes (including `start`) are reachable from `start` in directed graph `0..n` (`0` if `start >= n`).",
        "pub fn count_reachable_nodes(n: usize, edges: &[(usize, usize)], start: usize) -> usize",
        r#"pub fn count_reachable_nodes(n: usize, edges: &[(usize, usize)], start: usize) -> usize {
    if start >= n {
        return 0;
    }
    let mut adj = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n {
            adj[u].push(v);
        }
    }
    let mut seen = vec![false; n];
    let mut stack = vec![start];
    seen[start] = true;
    let mut count = 0usize;
    while let Some(u) = stack.pop() {
        count += 1;
        for &v in &adj[u] {
            if !seen[v] {
                seen[v] = true;
                stack.push(v);
            }
        }
    }
    count
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_reachable_nodes(5, &[(0, 1), (1, 2), (2, 0), (3, 4)], 0), 3); } }"#
    ),
    task!(
        "rv99_107_interval_overlaps_count",
        "intervals",
        "Given valid half-open intervals `[start, end)` (`start < end`), return how many intervals overlap a point `q` (`start <= q < end`).",
        "pub fn count_half_open_hits(intervals: &[(i64, i64)], q: i64) -> usize",
        r#"pub fn count_half_open_hits(intervals: &[(i64, i64)], q: i64) -> usize {
    intervals.iter().filter(|&&(s, e)| s < e && s <= q && q < e).count()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_half_open_hits(&[(0, 5), (5, 10), (2, 8)], 5), 2); } }"#
    ),
    task!(
        "rv99_108_interval_gaps_covered",
        "intervals",
        "Given closed intervals and target `[lo, hi]` (`lo <= hi`), return all uncovered sub-intervals inside `[lo, hi]` as disjoint sorted closed pairs? Wait: return uncovered gaps using integer half-open `[start, end)` intervals inside `[lo, hi)` (valid when `lo < hi`).",
        "pub fn uncovered_half_open_gaps(covered: &[(i64, i64)], lo: i64, hi: i64) -> Vec<(i64, i64)>",
        r#"pub fn uncovered_half_open_gaps(covered: &[(i64, i64)], lo: i64, hi: i64) -> Vec<(i64, i64)> {
    if lo >= hi {
        return Vec::new();
    }
    let mut spans: Vec<(i64, i64)> = covered
        .iter()
        .filter_map(|&(s, e)| {
            let cs = s.max(lo);
            let ce = e.min(hi);
            (cs < ce).then_some((cs, ce))
        })
        .collect();
    spans.sort_unstable();
    let mut gaps = Vec::new();
    let mut cur = lo;
    for (s, e) in spans {
        if s > cur {
            gaps.push((cur, s));
        }
        cur = cur.max(e);
    }
    if cur < hi {
        gaps.push((cur, hi));
    }
    gaps
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(uncovered_half_open_gaps(&[(2, 5), (4, 7), (9, 12)], 0, 10), vec![(0, 2), (7, 9)]); } }"#
    ),
    task!(
        "rv99_109_merge_half_open_intervals",
        "intervals",
        "Sort and merge overlapping or adjacent half-open intervals `[start, end)` (ignoring intervals where `start >= end`).",
        "pub fn merge_half_open(intervals: &[(i64, i64)]) -> Vec<(i64, i64)>",
        r#"pub fn merge_half_open(intervals: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut valid: Vec<(i64, i64)> = intervals.iter().copied().filter(|&(s, e)| s < e).collect();
    valid.sort_unstable();
    let mut out: Vec<(i64, i64)> = Vec::new();
    for (s, e) in valid {
        if let Some(last) = out.last_mut() && s <= last.1 {
            last.1 = last.1.max(e);
        } else {
            out.push((s, e));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(merge_half_open(&[(1, 3), (3, 5), (7, 7), (6, 8)]), vec![(1, 5), (6, 8)]); } }"#
    ),
    task!(
        "rv99_110_max_disjoint_weight_1d",
        "intervals",
        "Weighted interval scheduling: given `(start, end, weight)` (`start < end`, `weight >= 0`), return the maximum total weight of mutually non-overlapping intervals (`end1 <= start2`).",
        "pub fn max_weighted_intervals(items: &[(i64, i64, u64)]) -> u64",
        r#"pub fn max_weighted_intervals(items: &[(i64, i64, u64)]) -> u64 {
    let mut valid: Vec<(i64, i64, u64)> = items.iter().copied().filter(|&(s, e, _)| s < e).collect();
    if valid.is_empty() {
        return 0;
    }
    valid.sort_by_key(|&(_, e, _)| e);
    let ends: Vec<i64> = valid.iter().map(|x| x.1).collect();
    let mut dp = vec![0u64; valid.len() + 1];
    for i in 0..valid.len() {
        let (s, _, w) = valid[i];
        let prev = ends[..i].partition_point(|&e| e <= s);
        dp[i + 1] = dp[i].max(dp[prev] + w);
    }
    dp[valid.len()]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_weighted_intervals(&[(0, 4, 5), (3, 6, 8), (4, 8, 6)]), 11); } }"#
    ),
    task!(
        "rv99_111_grid_min_cost_dijkstra",
        "graph_algos",
        "Find minimum cost path from `(0, 0)` to `(rows-1, cols-1)` moving 4-directionally in a non-negative `grid` where entering cell `(r, c)` costs `grid[r][c]` (including `(0,0)`); return `None` if empty.",
        "pub fn grid_min_cost_path(grid: &[Vec<u32>]) -> Option<u64>",
        r#"use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub fn grid_min_cost_path(grid: &[Vec<u32>]) -> Option<u64> {
    let rows = grid.len();
    let cols = grid.first()?.len();
    if cols == 0 || grid.iter().any(|r| r.len() != cols) {
        return None;
    }
    let mut dist = vec![vec![u64::MAX; cols]; rows];
    let mut heap = BinaryHeap::new();
    dist[0][0] = u64::from(grid[0][0]);
    heap.push(Reverse((dist[0][0], 0usize, 0usize)));
    while let Some(Reverse((d, r, c))) = heap.pop() {
        if r == rows - 1 && c == cols - 1 {
            return Some(d);
        }
        if d > dist[r][c] {
            continue;
        }
        let dirs = [
            (r.wrapping_sub(1), c),
            (r + 1, c),
            (r, c.wrapping_sub(1)),
            (r, c + 1),
        ];
        for (nr, nc) in dirs {
            if nr < rows && nc < cols {
                let nd = d + u64::from(grid[nr][nc]);
                if nd < dist[nr][nc] {
                    dist[nr][nc] = nd;
                    heap.push(Reverse((nd, nr, nc)));
                }
            }
        }
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let g = vec![vec![1, 3, 1], vec![1, 5, 1], vec![4, 2, 1]]; assert_eq!(grid_min_cost_path(&g), Some(7)); } }"#
    ),
    task!(
        "rv99_112_count_triangles_undirected",
        "graph_algos",
        "Count simple 3-cliques (triangles `{u, v, w}`) in an undirected graph `0..n` (ignoring self-loops, duplicates, and out-of-range edges).",
        "pub fn count_triangles(n: usize, edges: &[(usize, usize)]) -> usize",
        r#"use std::collections::HashSet;

pub fn count_triangles(n: usize, edges: &[(usize, usize)]) -> usize {
    let mut adj: Vec<HashSet<usize>> = vec![HashSet::new(); n];
    for &(u, v) in edges {
        if u < n && v < n && u != v {
            let (a, b) = if u < v { (u, v) } else { (v, u) };
            adj[a].insert(b);
        }
    }
    let mut count = 0usize;
    for u in 0..n {
        for &v in &adj[u] {
            for &w in &adj[v] {
                if adj[u].contains(&w) {
                    count += 1;
                }
            }
        }
    }
    count
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_triangles(4, &[(0, 1), (1, 2), (2, 0), (2, 3), (3, 0)]), 2); } }"#
    ),
    task!(
        "rv99_113_interval_point_max_concurrency",
        "intervals",
        "Given `[start, end)` half-open spans (`start < end`), return the smallest coordinate `t` achieving maximum overlap concurrency, or `None` if no valid spans exist.",
        "pub fn earliest_peak_concurrency(spans: &[(i64, i64)]) -> Option<i64>",
        r#"pub fn earliest_peak_concurrency(spans: &[(i64, i64)]) -> Option<i64> {
    let mut events = Vec::new();
    for &(s, e) in spans {
        if s < e {
            events.push((s, 1i64));
            events.push((e, -1i64));
        }
    }
    if events.is_empty() {
        return None;
    }
    events.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut cur = 0i64;
    let mut best = 0i64;
    let mut best_t = 0i64;
    for (t, d) in events {
        cur += d;
        if cur > best {
            best = cur;
            best_t = t;
        }
    }
    Some(best_t)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(earliest_peak_concurrency(&[(1, 5), (3, 8), (5, 9), (4, 6)]), Some(4)); assert_eq!(earliest_peak_concurrency(&[(5, 5)]), None); } }"#
    ),
    task!(
        "rv99_114_min_spanning_edges_count",
        "graph_algos",
        "Return the weight of an MST over connected components (sum of edges chosen by Kruskal's algorithm across `0..n`) and the number of edges selected (`(total_weight, edges_taken)`).",
        "pub fn kruskal_forest_summary(n: usize, edges: &[(usize, usize, u64)]) -> (u64, usize)",
        r#"pub fn kruskal_forest_summary(n: usize, edges: &[(usize, usize, u64)]) -> (u64, usize) {
    let mut sorted: Vec<(u64, usize, usize)> = edges
        .iter()
        .filter(|&&(u, v, _)| u < n && v < n && u != v)
        .map(|&(u, v, w)| (w, u, v))
        .collect();
    sorted.sort_unstable();
    let mut parent: Vec<usize> = (0..n).collect();
    let find = |p: &mut [usize], mut x: usize| -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    };
    let mut total = 0u64;
    let mut taken = 0usize;
    for (w, u, v) in sorted {
        let ru = find(&mut parent, u);
        let rv = find(&mut parent, v);
        if ru != rv {
            parent[rv] = ru;
            total += w;
            taken += 1;
        }
    }
    (total, taken)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(kruskal_forest_summary(4, &[(0, 1, 5), (0, 1, 2), (2, 3, 4)]), (6, 2)); } }"#
    ),
    task!(
        "rv99_115_topological_levels",
        "graph_algos",
        "Partition nodes `0..n` of a DAG into topological waves (each wave contains nodes whose dependencies appeared in earlier waves, sorted ascending within each wave); `None` if a cycle exists.",
        "pub fn topo_waves(n: usize, edges: &[(usize, usize)]) -> Option<Vec<Vec<usize>>>",
        r#"use std::collections::HashSet;

pub fn topo_waves(n: usize, edges: &[(usize, usize)]) -> Option<Vec<Vec<usize>>> {
    let mut adj = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    let mut seen = HashSet::new();
    for &(u, v) in edges {
        if u < n && v < n && seen.insert((u, v)) {
            adj[u].push(v);
            indeg[v] += 1;
        }
    }
    let mut frontier: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut waves = Vec::new();
    let mut visited = 0usize;
    while !frontier.is_empty() {
        frontier.sort_unstable();
        visited += frontier.len();
        let mut next = Vec::new();
        for &u in &frontier {
            for &v in &adj[u] {
                indeg[v] -= 1;
                if indeg[v] == 0 {
                    next.push(v);
                }
            }
        }
        waves.push(frontier);
        frontier = next;
    }
    (visited == n).then_some(waves)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(topo_waves(4, &[(0, 2), (1, 2), (2, 3)]), Some(vec![vec![0, 1], vec![2], vec![3]])); assert_eq!(topo_waves(2, &[(0, 1), (1, 0)]), None); } }"#
    ),
    task!(
        "rv99_116_tree_depth_from_root",
        "graph_algos",
        "Given `parent` where `parent[i] == Some(p)` means `p -> i` and `None` marks the single root, compute the depth of every node (`root = 0`, `None` if invalid/cyclic).",
        "pub fn compute_tree_depths(parents: &[Option<usize>]) -> Option<Vec<usize>>",
        r#"pub fn compute_tree_depths(parents: &[Option<usize>]) -> Option<Vec<usize>> {
    let n = parents.len();
    if n == 0 {
        return Some(Vec::new());
    }
    let mut depths = vec![None; n];
    let mut root_count = 0usize;
    for (i, &p) in parents.iter().enumerate() {
        if p.is_none() {
            root_count += 1;
            depths[i] = Some(0);
        } else if let Some(pi) = p && pi >= n {
            return None;
        }
    }
    if root_count != 1 {
        return None;
    }
    for i in 0..n {
        if depths[i].is_some() {
            continue;
        }
        let mut chain = Vec::new();
        let mut cur = i;
        while depths[cur].is_none() {
            if chain.contains(&cur) {
                return None;
            }
            chain.push(cur);
            cur = parents[cur]?;
        }
        let mut d = depths[cur]?;
        for &node in chain.iter().rev() {
            d += 1;
            depths[node] = Some(d);
        }
    }
    depths.into_iter().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(compute_tree_depths(&[Some(2), Some(0), None]), Some(vec![1, 2, 0])); assert_eq!(compute_tree_depths(&[Some(1), Some(0)]), None); } }"#
    ),
    task!(
        "rv99_117_interval_covered_span_minus",
        "intervals",
        "Given sorted disjoint half-open intervals `base` and `cut`, return `base \\ cut` as sorted disjoint half-open intervals.",
        "pub fn subtract_half_open_sets(base: &[(i64, i64)], cut: &[(i64, i64)]) -> Vec<(i64, i64)>",
        r#"pub fn subtract_half_open_sets(base: &[(i64, i64)], cut: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    let mut j = 0usize;
    for &(bs, be) in base {
        if bs >= be {
            continue;
        }
        let mut cur = bs;
        while j < cut.len() && cut[j].1 <= cur {
            j += 1;
        }
        let mut k = j;
        while k < cut.len() && cut[k].0 < be {
            let (cs, ce) = cut[k];
            if cs < ce {
                if cs > cur {
                    out.push((cur, cs));
                }
                cur = cur.max(ce);
                if cur >= be {
                    break;
                }
            }
            k += 1;
        }
        if cur < be {
            out.push((cur, be));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(subtract_half_open_sets(&[(0, 10), (15, 20)], &[(2, 4), (8, 17)]), vec![(0, 2), (4, 8), (17, 20)]); } }"#
    ),
    task!(
        "rv99_118_graph_transpose_reachable",
        "graph_algos",
        "Return sorted node IDs `0..n` that CAN reach `target` along directed edges (`target` included; empty if `target >= n`).",
        "pub fn nodes_reaching_target(n: usize, edges: &[(usize, usize)], target: usize) -> Vec<usize>",
        r#"pub fn nodes_reaching_target(n: usize, edges: &[(usize, usize)], target: usize) -> Vec<usize> {
    if target >= n {
        return Vec::new();
    }
    let mut rev = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n {
            rev[v].push(u);
        }
    }
    let mut seen = vec![false; n];
    let mut stack = vec![target];
    seen[target] = true;
    while let Some(u) = stack.pop() {
        for &prev in &rev[u] {
            if !seen[prev] {
                seen[prev] = true;
                stack.push(prev);
            }
        }
    }
    (0..n).filter(|&i| seen[i]).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(nodes_reaching_target(5, &[(0, 2), (1, 2), (2, 4), (3, 1)], 2), vec![0, 1, 2, 3]); } }"#
    ),
    task!(
        "rv99_119_grid_shortest_path_eight_dir",
        "graph_algos",
        "Shortest Chebyshev (8-directional) path in a binary matrix (`0` passable, `1` blocked) from `(0, 0)` to `(n-1, n-1)` counted in visited cells (`None` if blocked/empty).",
        "pub fn shortest_8dir_cells(grid: &[Vec<u8>]) -> Option<usize>",
        r#"use std::collections::VecDeque;

pub fn shortest_8dir_cells(grid: &[Vec<u8>]) -> Option<usize> {
    let rows = grid.len();
    let cols = grid.first()?.len();
    if cols == 0 || grid[0][0] != 0 || grid[rows - 1][cols - 1] != 0 || grid.iter().any(|r| r.len() != cols) {
        return None;
    }
    let mut dist = vec![vec![usize::MAX; cols]; rows];
    let mut q = VecDeque::new();
    dist[0][0] = 1;
    q.push_back((0usize, 0usize));
    while let Some((r, c)) = q.pop_front() {
        let d = dist[r][c];
        if r == rows - 1 && c == cols - 1 {
            return Some(d);
        }
        for dr in [-1isize, 0, 1] {
            for dc in [-1isize, 0, 1] {
                if dr == 0 && dc == 0 {
                    continue;
                }
                let nr = r as isize + dr;
                let nc = c as isize + dc;
                if nr >= 0 && nc >= 0 && (nr as usize) < rows && (nc as usize) < cols {
                    let (ur, uc) = (nr as usize, nc as usize);
                    if grid[ur][uc] == 0 && dist[ur][uc] == usize::MAX {
                        dist[ur][uc] = d + 1;
                        q.push_back((ur, uc));
                    }
                }
            }
        }
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let g = vec![vec![0, 1, 0], vec![1, 0, 1], vec![1, 0, 0]]; assert_eq!(shortest_8dir_cells(&g), Some(3)); } }"#
    ),
    task!(
        "rv99_120_trie_word_search",
        "collections_order",
        "Build a word set from `words` and check for each query `(word, as_prefix)` whether an exact word (`as_prefix=false`) or prefix (`as_prefix=true`) exists.",
        "pub fn batch_word_prefix_check(words: &[&str], queries: &[(&str, bool)]) -> Vec<bool>",
        r#"use std::collections::BTreeMap;

pub fn batch_word_prefix_check(words: &[&str], queries: &[(&str, bool)]) -> Vec<bool> {
    #[derive(Default)]
    struct Node {
        end: bool,
        next: BTreeMap<char, Node>,
    }
    let mut root = Node::default();
    for &w in words {
        let mut cur = &mut root;
        for c in w.chars() {
            cur = cur.next.entry(c).or_default();
        }
        cur.end = true;
    }
    queries
        .iter()
        .map(|&(q, is_prefix)| {
            let mut cur = &root;
            for c in q.chars() {
                let Some(n) = cur.next.get(&c) else {
                    return false;
                };
                cur = n;
            }
            is_prefix || cur.end
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(batch_word_prefix_check(&["apple"], &[("app", false), ("app", true), ("apple", false)]), vec![false, true, true]); } }"#
    ),
    task!(
        "rv99_121_schedule_intervals_min_lateness",
        "intervals",
        "Given jobs `(duration, deadline)` executed sequentially starting at `t = 0` in earliest-deadline-first order (tie-break shorter duration), return the maximum lateness `max(0, completion_time - deadline)`.",
        "pub fn min_max_lateness(jobs: &[(u64, u64)]) -> u64",
        r#"pub fn min_max_lateness(jobs: &[(u64, u64)]) -> u64 {
    let mut order = jobs.to_vec();
    order.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    let mut t = 0u64;
    let mut max_late = 0u64;
    for (dur, dl) in order {
        t = t.saturating_add(dur);
        max_late = max_late.max(t.saturating_sub(dl));
    }
    max_late
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(min_max_lateness(&[(3, 6), (2, 8), (1, 9), (4, 9), (3, 14)]), 1); } }"#
    ),
    task!(
        "rv99_122_matrix_row_col_sums",
        "graph_algos",
        "Return `Some((row_sums, col_sums))` for rectangular `&[Vec<i64>]`, or `None` if ragged (`rows` empty gives `Some((vec![], vec![]))`).",
        "pub fn rect_row_col_sums(matrix: &[Vec<i64>]) -> Option<(Vec<i64>, Vec<i64>)>",
        r#"pub fn rect_row_col_sums(matrix: &[Vec<i64>]) -> Option<(Vec<i64>, Vec<i64>)> {
    if matrix.is_empty() {
        return Some((Vec::new(), Vec::new()));
    }
    let cols = matrix[0].len();
    if matrix.iter().any(|r| r.len() != cols) {
        return None;
    }
    let mut r_sums = Vec::with_capacity(matrix.len());
    let mut c_sums = vec![0i64; cols];
    for row in matrix {
        let mut rs = 0i64;
        for (c, &v) in row.iter().enumerate() {
            rs += v;
            c_sums[c] += v;
        }
        r_sums.push(rs);
    }
    Some((r_sums, c_sums))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(rect_row_col_sums(&[vec![1, 2], vec![3, 4]]), Some((vec![3, 7], vec![4, 6]))); assert_eq!(rect_row_col_sums(&[vec![1], vec![1, 2]]), None); } }"#
    ),
    task!(
        "rv99_123_dag_critical_cost",
        "graph_algos",
        "Compute the longest weighted path finish time across a DAG where node `i` has duration `durations[i]` (`edges` `(u, v)` require `u` finishes before `v`); `None` if cycle or `edges` reference `>= durations.len()`.",
        "pub fn dag_makespan(durations: &[u64], edges: &[(usize, usize)]) -> Option<u64>",
        r#"use std::collections::VecDeque;

pub fn dag_makespan(durations: &[u64], edges: &[(usize, usize)]) -> Option<u64> {
    let n = durations.len();
    let mut adj = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for &(u, v) in edges {
        if u >= n || v >= n {
            return None;
        }
        adj[u].push(v);
        indeg[v] += 1;
    }
    let mut finish = durations.to_vec();
    let mut q = VecDeque::new();
    for (i, &d) in indeg.iter().enumerate() {
        if d == 0 {
            q.push_back(i);
        }
    }
    let mut visited = 0usize;
    let mut best = 0u64;
    while let Some(u) = q.pop_front() {
        visited += 1;
        best = best.max(finish[u]);
        for &v in &adj[u] {
            finish[v] = finish[v].max(finish[u] + durations[v]);
            indeg[v] -= 1;
            if indeg[v] == 0 {
                q.push_back(v);
            }
        }
    }
    (visited == n).then_some(best)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(dag_makespan(&[3, 5, 2, 4], &[(0, 2), (1, 2), (2, 3)]), Some(11)); assert_eq!(dag_makespan(&[1, 1], &[(0, 1), (1, 0)]), None); } }"#
    ),
    task!(
        "rv99_124_lru_hit_count",
        "collections_order",
        "Simulate an LRU cache of `capacity` on a sequence of `keys` (put on miss, refresh on hit) and return `(hits, misses)`.",
        "pub fn count_lru_hits_misses(capacity: usize, keys: &[i32]) -> (usize, usize)",
        r#"use std::collections::VecDeque;

pub fn count_lru_hits_misses(capacity: usize, keys: &[i32]) -> (usize, usize) {
    if capacity == 0 {
        return (0, keys.len());
    }
    let mut order: VecDeque<i32> = VecDeque::with_capacity(capacity);
    let (mut hits, mut misses) = (0usize, 0usize);
    for &k in keys {
        if let Some(pos) = order.iter().position(|&x| x == k) {
            hits += 1;
            order.remove(pos);
            order.push_back(k);
        } else {
            misses += 1;
            if order.len() == capacity {
                order.pop_front();
            }
            order.push_back(k);
        }
    }
    (hits, misses)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_lru_hits_misses(2, &[1, 2, 1, 3, 2]), (1, 4)); assert_eq!(count_lru_hits_misses(0, &[1, 1]), (0, 2)); } }"#
    ),
    task!(
        "rv99_125_adjacency_sorted_neighbors",
        "graph_algos",
        "Build sorted deduplicated undirected neighbor lists for `0..n` from `edges` (ignoring self-loops and out-of-range nodes).",
        "pub fn build_undirected_adj(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>>",
        r#"pub fn build_undirected_adj(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut adj = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n && u != v {
            adj[u].push(v);
            adj[v].push(u);
        }
    }
    for nbrs in &mut adj {
        nbrs.sort_unstable();
        nbrs.dedup();
    }
    adj
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(build_undirected_adj(3, &[(0, 2), (2, 0), (1, 1), (0, 9)]), vec![vec![2], vec![], vec![0]]); } }"#
    ),
    task!(
        "rv99_126_sliding_window_unique_counts",
        "collections_order",
        "For every contiguous window of size `k` across `items`, return the count of distinct elements (`vec![]` if `k == 0 || k > items.len()`).",
        "pub fn window_distinct_counts(items: &[i32], k: usize) -> Vec<usize>",
        r#"use std::collections::HashMap;

pub fn window_distinct_counts(items: &[i32], k: usize) -> Vec<usize> {
    if k == 0 || k > items.len() {
        return Vec::new();
    }
    let mut freq: HashMap<i32, usize> = HashMap::new();
    for &x in &items[..k] {
        *freq.entry(x).or_insert(0) += 1;
    }
    let mut out = Vec::with_capacity(items.len() - k + 1);
    out.push(freq.len());
    for i in k..items.len() {
        let old = items[i - k];
        if let Some(c) = freq.get_mut(&old) {
            *c -= 1;
            if *c == 0 {
                freq.remove(&old);
            }
        }
        *freq.entry(items[i]).or_insert(0) += 1;
        out.push(freq.len());
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(window_distinct_counts(&[1, 2, 1, 3, 2], 3), vec![2, 3, 3]); } }"#
    ),
    task!(
        "rv99_127_grid_transpose_square_in_place",
        "graph_algos",
        "Rotate an `n x n` square matrix 90 degrees clockwise in-place; return `false` if empty or non-square.",
        "pub fn rotate_matrix_cw_in_place(mat: &mut [Vec<i32>]) -> bool",
        r#"pub fn rotate_matrix_cw_in_place(mat: &mut [Vec<i32>]) -> bool {
    let n = mat.len();
    if n == 0 || mat.iter().any(|r| r.len() != n) {
        return false;
    }
    for r in 0..n {
        for c in (r + 1)..n {
            let tmp = mat[r][c];
            mat[r][c] = mat[c][r];
            mat[c][r] = tmp;
        }
    }
    for row in mat.iter_mut() {
        row.reverse();
    }
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut m = vec![vec![1, 2], vec![3, 4]]; assert!(rotate_matrix_cw_in_place(&mut m)); assert_eq!(m, vec![vec![3, 1], vec![4, 2]]); } }"#
    ),
    task!(
        "rv99_128_top_k_min_heap_generic",
        "collections_order",
        "Return the `k` largest values from `nums` sorted descending using a bounded min-heap.",
        "pub fn largest_k_descending(nums: &[i64], k: usize) -> Vec<i64>",
        r#"use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub fn largest_k_descending(nums: &[i64], k: usize) -> Vec<i64> {
    if k == 0 || nums.is_empty() {
        return Vec::new();
    }
    let mut heap: BinaryHeap<Reverse<i64>> = BinaryHeap::with_capacity(k + 1);
    for &x in nums {
        heap.push(Reverse(x));
        if heap.len() > k {
            heap.pop();
        }
    }
    let mut out: Vec<i64> = heap.into_iter().map(|Reverse(v)| v).collect();
    out.sort_by(|a, b| b.cmp(a));
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(largest_k_descending(&[3, 10, 4, 10, 7], 3), vec![10, 10, 7]); assert!(largest_k_descending(&[1, 2], 0).is_empty()); } }"#
    ),
    task!(
        "rv99_129_bipartite_2color_sizes",
        "graph_algos",
        "If undirected graph `0..n` is bipartite, return `Some((side_a, side_b))` where each connected component picks the larger/smaller split? Specifically, return `Some(max_possible_set_a_size)` by summing the larger partition of each connected component; `None` if odd cycle exists.",
        "pub fn max_bipartite_independent_upper(n: usize, edges: &[(usize, usize)]) -> Option<usize>",
        r#"use std::collections::VecDeque;

pub fn max_bipartite_independent_upper(n: usize, edges: &[(usize, usize)]) -> Option<usize> {
    let mut adj = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n {
            if u == v {
                return None;
            }
            adj[u].push(v);
            adj[v].push(u);
        }
    }
    let mut color = vec![0i8; n];
    let mut q = VecDeque::new();
    let mut total = 0usize;
    for s in 0..n {
        if color[s] != 0 {
            continue;
        }
        color[s] = 1;
        q.push_back(s);
        let (mut c1, mut c2) = (0usize, 0usize);
        while let Some(u) = q.pop_front() {
            if color[u] == 1 { c1 += 1; } else { c2 += 1; }
            for &v in &adj[u] {
                if color[v] == 0 {
                    color[v] = -color[u];
                    q.push_back(v);
                } else if color[v] == color[u] {
                    return None;
                }
            }
        }
        total += c1.max(c2);
    }
    Some(total)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_bipartite_independent_upper(4, &[(0, 1), (0, 2), (0, 3)]), Some(3)); assert_eq!(max_bipartite_independent_upper(3, &[(0, 1), (1, 2), (2, 0)]), None); } }"#
    ),
    task!(
        "rv99_130_range_sum_prefix_queries",
        "collections_order",
        "Build prefix sums once on `nums` and answer inclusive `[lo, hi]` queries (`0` if `lo > hi` or out of bounds, clamping `hi` to `nums.len()-1` when `lo <= nums.len()-1`).",
        "pub fn batch_range_sums(nums: &[i64], queries: &[(usize, usize)]) -> Vec<i64>",
        r#"pub fn batch_range_sums(nums: &[i64], queries: &[(usize, usize)]) -> Vec<i64> {
    let mut pref = Vec::with_capacity(nums.len() + 1);
    pref.push(0i64);
    for &x in nums {
        pref.push(pref[pref.len() - 1] + x);
    }
    queries
        .iter()
        .map(|&(lo, hi)| {
            if lo >= nums.len() || lo > hi {
                0
            } else {
                let end = hi.min(nums.len() - 1);
                pref[end + 1] - pref[lo]
            }
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(batch_range_sums(&[10, 20, 30, 40], &[(1, 2), (2, 9), (3, 1)]), vec![50, 70, 0]); } }"#
    ),
    task!(
        "rv99_131_interval_merge_count",
        "intervals",
        "Return the total integer length covered by the union of half-open intervals `[start, end)` (`start < end`).",
        "pub fn half_open_union_length(intervals: &[(i64, i64)]) -> u64",
        r#"pub fn half_open_union_length(intervals: &[(i64, i64)]) -> u64 {
    let mut valid: Vec<(i64, i64)> = intervals.iter().copied().filter(|&(s, e)| s < e).collect();
    if valid.is_empty() {
        return 0;
    }
    valid.sort_unstable();
    let mut total = 0u64;
    let mut cur_s = valid[0].0;
    let mut cur_e = valid[0].1;
    for (s, e) in valid.into_iter().skip(1) {
        if s <= cur_e {
            cur_e = cur_e.max(e);
        } else {
            total += cur_e.abs_diff(cur_s);
            cur_s = s;
            cur_e = e;
        }
    }
    total + cur_e.abs_diff(cur_s)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(half_open_union_length(&[(1, 5), (3, 8), (10, 12), (9, 9)]), 9); } }"#
    ),
    task!(
        "rv99_132_matrix_saddle_points",
        "graph_algos",
        "Return `(row, col)` coordinates of all saddle points in `mat` (strict or non-strict minimum in their row AND maximum in their column) sorted row-major.",
        "pub fn find_saddle_points(mat: &[Vec<i64>]) -> Vec<(usize, usize)>",
        r#"pub fn find_saddle_points(mat: &[Vec<i64>]) -> Vec<(usize, usize)> {
    let rows = mat.len();
    if rows == 0 || mat[0].is_empty() || mat.iter().any(|r| r.len() != mat[0].len()) {
        return Vec::new();
    }
    let cols = mat[0].len();
    let row_mins: Vec<i64> = mat.iter().map(|r| *r.iter().min().unwrap()).collect();
    let col_maxs: Vec<i64> = (0..cols)
        .map(|c| (0..rows).map(|r| mat[r][c]).max().unwrap())
        .collect();
    let mut out = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            if mat[r][c] == row_mins[r] && mat[r][c] == col_maxs[c] {
                out.push((r, c));
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let m = vec![vec![3, 7, 8], vec![9, 11, 13], vec![15, 16, 17]]; assert_eq!(find_saddle_points(&m), vec![(2, 0)]); } }"#
    ),
];
