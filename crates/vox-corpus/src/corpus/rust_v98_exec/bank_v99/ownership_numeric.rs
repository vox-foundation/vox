//! Milestone v9.9 Rust 2024 bank part 1: ownership, borrowing, match-ergonomics, numeric precision & checked math (66 tasks).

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
    v.extend_from_slice(OWNERSHIP_AND_MATCH_2024);
    v.extend_from_slice(NUMERIC_AND_CHECKED);
    v
}

const OWNERSHIP_AND_MATCH_2024: &[CuratedRustTask] = &[
    task!(
        "rv99_001_trim_prefix_slice",
        "ownership_borrowing",
        "Return a borrowed slice of `text` stripped of all repeated leading occurrences of `ch`.",
        "pub fn strip_leading_char(text: &str, ch: char) -> &str",
        r#"pub fn strip_leading_char(text: &str, ch: char) -> &str {
    text.trim_start_matches(ch)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(strip_leading_char("///a/b", '/'), "a/b"); assert_eq!(strip_leading_char("abc", '/'), "abc"); } }"#
    ),
    task!(
        "rv99_002_take_prefix_mut",
        "ownership_borrowing",
        "Take up to `n` chars from `buf`, mutating `buf` to keep only the remainder, and return the removed prefix.",
        "pub fn drain_prefix_chars(buf: &mut String, n: usize) -> String",
        r#"pub fn drain_prefix_chars(buf: &mut String, n: usize) -> String {
    let split = buf.char_indices().nth(n).map_or(buf.len(), |(i, _)| i);
    let prefix = buf[..split].to_string();
    buf.drain(..split);
    prefix
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut s = "héllo".to_string(); assert_eq!(drain_prefix_chars(&mut s, 2), "hé"); assert_eq!(s, "llo"); assert_eq!(drain_prefix_chars(&mut s, 10), "llo"); assert!(s.is_empty()); } }"#
    ),
    task!(
        "rv99_003_replace_in_place_once",
        "ownership_borrowing",
        "Replace the first occurrence of `from` in `target` with `to` in-place; return `true` iff a replacement occurred.",
        "pub fn replace_first_in_place(target: &mut String, from: &str, to: &str) -> bool",
        r#"pub fn replace_first_in_place(target: &mut String, from: &str, to: &str) -> bool {
    if from.is_empty() {
        return false;
    }
    let Some(pos) = target.find(from) else {
        return false;
    };
    target.replace_range(pos..pos + from.len(), to);
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut s = "foo bar foo".to_string(); assert!(replace_first_in_place(&mut s, "foo", "baz")); assert_eq!(s, "baz bar foo"); assert!(!replace_first_in_place(&mut s, "qux", "x")); } }"#
    ),
    task!(
        "rv99_004_borrow_either_str",
        "ownership_borrowing",
        "Return a borrowed slice to whichever of `a` or `b` has more UTF-8 chars (`a` on tie).",
        "pub fn pick_more_chars<'a>(a: &'a str, b: &'a str) -> &'a str",
        r#"pub fn pick_more_chars<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.chars().count() >= b.chars().count() { a } else { b }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(pick_more_chars("éé", "aaa"), "aaa"); assert_eq!(pick_more_chars("ab", "cd"), "ab"); } }"#
    ),
    task!(
        "rv99_005_dedup_owned_vec_keep_first",
        "ownership_borrowing",
        "Filter owned strings in `items` keeping only the first occurrence of each string while preserving order.",
        "pub fn unique_owned_strings(items: Vec<String>) -> Vec<String>",
        r#"use std::collections::HashSet;

pub fn unique_owned_strings(items: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for s in items {
        if seen.insert(s.clone()) {
            out.push(s);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(unique_owned_strings(vec!["a".into(), "b".into(), "a".into()]), vec!["a", "b"]); } }"#
    ),
    task!(
        "rv99_006_swap_remove_matching",
        "ownership_borrowing",
        "Remove and return all elements from `items` for which `pred(&x)` is `true`, keeping retained order.",
        "pub fn extract_matching<T, F>(items: &mut Vec<T>, mut pred: F) -> Vec<T> where F: FnMut(&T) -> bool",
        r#"pub fn extract_matching<T, F>(items: &mut Vec<T>, mut pred: F) -> Vec<T>
where
    F: FnMut(&T) -> bool,
{
    let old = std::mem::take(items);
    let mut matched = Vec::new();
    for item in old {
        if pred(&item) {
            matched.push(item);
        } else {
            items.push(item);
        }
    }
    matched
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut v = vec![1, 2, 3, 4, 5]; let evens = extract_matching(&mut v, |x| x % 2 == 0); assert_eq!(evens, vec![2, 4]); assert_eq!(v, vec![1, 3, 5]); } }"#
    ),
    task!(
        "rv99_007_cow_ascii_uppercase",
        "ownership_borrowing",
        "Return a borrowed `Cow::Borrowed` if `s` contains no ASCII lowercase letters; otherwise return an owned ASCII-uppercased `Cow::Owned`.",
        "pub fn to_ascii_upper_cow(s: &str) -> std::borrow::Cow<'_, str>",
        r#"use std::borrow::Cow;

pub fn to_ascii_upper_cow(s: &str) -> Cow<'_, str> {
    if s.bytes().any(|b| b.is_ascii_lowercase()) {
        Cow::Owned(s.to_ascii_uppercase())
    } else {
        Cow::Borrowed(s)
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(matches!(to_ascii_upper_cow("ABC123"), Cow::Borrowed("ABC123"))); assert!(matches!(to_ascii_upper_cow("Abc"), Cow::Owned(ref o) if o == "ABC")); } }"#
    ),
    task!(
        "rv99_008_split_once_owned_default",
        "ownership_borrowing",
        "Split `entry` on `'='`; return `(trimmed_key, Some(trimmed_val))` if `'='` exists, else `(entry.trim().to_string(), None)`.",
        "pub fn split_opt_kv(entry: &str) -> (String, Option<String>)",
        r#"pub fn split_opt_kv(entry: &str) -> (String, Option<String>) {
    match entry.split_once('=') {
        Some((k, v)) => (k.trim().to_string(), Some(v.trim().to_string())),
        None => (entry.trim().to_string(), None),
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_opt_kv(" k = v "), ("k".into(), Some("v".into()))); assert_eq!(split_opt_kv(" flag "), ("flag".into(), None)); } }"#
    ),
    task!(
        "rv99_009_rust2024_match_slice_refs",
        "ownership_borrowing",
        "In a slice of optional integers `&[Option<i64>]`, sum only values strictly between `lo` and `hi` inclusive using clean Rust 2024 pattern matching.",
        "pub fn sum_some_in_bounds(items: &[Option<i64>], lo: i64, hi: i64) -> i64",
        r#"pub fn sum_some_in_bounds(items: &[Option<i64>], lo: i64, hi: i64) -> i64 {
    if lo > hi {
        return 0;
    }
    let mut acc = 0i64;
    for opt in items {
        if let Some(v) = opt {
            if *v >= lo && *v <= hi {
                acc = acc.saturating_add(*v);
            }
        }
    }
    acc
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sum_some_in_bounds(&[Some(1), None, Some(5), Some(10)], 2, 8), 5); assert_eq!(sum_some_in_bounds(&[Some(3)], 5, 1), 0); } }"#
    ),
    task!(
        "rv99_010_mut_map_accumulate",
        "ownership_borrowing",
        "Merge `(key, delta)` updates into an existing `&mut HashMap<String, i64>`, deleting keys whose new count is `<= 0`.",
        "pub fn apply_count_deltas(counts: &mut std::collections::HashMap<String, i64>, deltas: &[(&str, i64)])",
        r#"use std::collections::HashMap;

pub fn apply_count_deltas(counts: &mut HashMap<String, i64>, deltas: &[(&str, i64)]) {
    for &(k, d) in deltas {
        let next = counts.get(k).copied().unwrap_or(0) + d;
        if next <= 0 {
            counts.remove(k);
        } else {
            counts.insert(k.to_string(), next);
        }
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut m = HashMap::from([("a".into(), 5)]); apply_count_deltas(&mut m, &[("a", -5), ("b", 3), ("c", -1)]); assert!(!m.contains_key("a")); assert_eq!(m.get("b"), Some(&3)); assert!(!m.contains_key("c")); } }"#
    ),
    task!(
        "rv99_011_windows_diff_slices",
        "ownership_borrowing",
        "Return a `Vec<i64>` of adjacent differences `nums[i + 1] - nums[i]` for `nums`; return empty if `nums.len() < 2`.",
        "pub fn adjacent_differences(nums: &[i64]) -> Vec<i64>",
        r#"pub fn adjacent_differences(nums: &[i64]) -> Vec<i64> {
    nums.windows(2).map(|w| w[1] - w[0]).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(adjacent_differences(&[10, 7, 12]), vec![-3, 5]); assert!(adjacent_differences(&[4]).is_empty()); } }"#
    ),
    task!(
        "rv99_012_borrow_slice_chunks",
        "ownership_borrowing",
        "Split `line` on `delim` and borrow all non-empty trimmed segments without allocating inner `String`s.",
        "pub fn split_nonempty_trimmed(line: &str, delim: char) -> Vec<&str>",
        r#"pub fn split_nonempty_trimmed(line: &str, delim: char) -> Vec<&str> {
    line.split(delim)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_nonempty_trimmed(" a , , b , c ", ','), vec!["a", "b", "c"]); } }"#
    ),
    task!(
        "rv99_013_option_take_or_insert",
        "ownership_borrowing",
        "Given `&mut Option<Vec<i32>>`, push `val` into the vector (initializing one if `None`) and return the new length.",
        "pub fn push_into_opt_vec(slot: &mut Option<Vec<i32>>, val: i32) -> usize",
        r#"pub fn push_into_opt_vec(slot: &mut Option<Vec<i32>>, val: i32) -> usize {
    let vec = slot.get_or_insert_with(Vec::new);
    vec.push(val);
    vec.len()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut s = None; assert_eq!(push_into_opt_vec(&mut s, 9), 1); assert_eq!(push_into_opt_vec(&mut s, 4), 2); assert_eq!(s, Some(vec![9, 4])); } }"#
    ),
    task!(
        "rv99_014_longest_borrowed_line",
        "ownership_borrowing",
        "Find the non-blank line in `text` (split by lines, trimmed) with the greatest byte length (`None` if all blank); return the trimmed borrowed slice, breaking ties toward the first.",
        "pub fn longest_trimmed_line(text: &str) -> Option<&str>",
        r#"pub fn longest_trimmed_line(text: &str) -> Option<&str> {
    let mut best: Option<&str> = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if best.is_none_or(|b| line.len() > b.len()) {
            best = Some(line);
        }
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(longest_trimmed_line("  hi  \n  hello \n  world "), Some("hello")); assert_eq!(longest_trimmed_line("  \n\t "), None); } }"#
    ),
    task!(
        "rv99_015_slice_binary_partition_count",
        "ownership_borrowing",
        "Count elements strictly less than `pivot` in an ascending sorted slice `sorted` in `O(log n)` time.",
        "pub fn count_less_than(sorted: &[i64], pivot: i64) -> usize",
        r#"pub fn count_less_than(sorted: &[i64], pivot: i64) -> usize {
    sorted.partition_point(|&x| x < pivot)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_less_than(&[1, 3, 3, 5, 9], 3), 1); assert_eq!(count_less_than(&[1, 3], 9), 2); } }"#
    ),
    task!(
        "rv99_016_zip_shortest_pairs",
        "ownership_borrowing",
        "Pair corresponding elements of `a` and `b` up to `a.len().min(b.len())` by cloning.",
        "pub fn zip_cloned<A: Clone, B: Clone>(a: &[A], b: &[B]) -> Vec<(A, B)>",
        r#"pub fn zip_cloned<A: Clone, B: Clone>(a: &[A], b: &[B]) -> Vec<(A, B)> {
    a.iter().zip(b.iter()).map(|(x, y)| (x.clone(), y.clone())).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(zip_cloned(&[1, 2, 3], &["a", "b"]), vec![(1, "a"), (2, "b")]); } }"#
    ),
    task!(
        "rv99_017_filter_map_borrowed_entries",
        "ownership_borrowing",
        "Given `&[(String, Option<i32>)]`, return `(name, val)` pairs where `val` is `Some` and non-negative, cloning `name` only for kept entries.",
        "pub fn collect_nonneg_entries(entries: &[(String, Option<i32>)]) -> Vec<(String, i32)>",
        r#"pub fn collect_nonneg_entries(entries: &[(String, Option<i32>)]) -> Vec<(String, i32)> {
    entries
        .iter()
        .filter_map(|(k, v)| match v {
            Some(n) if *n >= 0 => Some((k.clone(), *n)),
            _ => None,
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let e = vec![("a".into(), Some(-1)), ("b".into(), None), ("c".into(), Some(4))]; assert_eq!(collect_nonneg_entries(&e), vec![("c".into(), 4)]); } }"#
    ),
    task!(
        "rv99_018_split_at_safe_char",
        "ownership_borrowing",
        "Split `s` safely at or before `max_bytes` along a UTF-8 char boundary, returning `(head, tail)`.",
        "pub fn split_utf8_at_max_bytes(s: &str, max_bytes: usize) -> (&str, &str)",
        r#"pub fn split_utf8_at_max_bytes(s: &str, max_bytes: usize) -> (&str, &str) {
    let mut end = max_bytes.min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s.split_at(end)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_utf8_at_max_bytes("aé", 2), ("a", "é")); assert_eq!(split_utf8_at_max_bytes("aé", 3), ("aé", "")); } }"#
    ),
    task!(
        "rv99_019_reverse_words_slice",
        "ownership_borrowing",
        "Reverse the order of ASCII-whitespace-separated words in `s`, joining them with a single space.",
        "pub fn reverse_word_order(s: &str) -> String",
        r#"pub fn reverse_word_order(s: &str) -> String {
    let words: Vec<&str> = s.split_whitespace().rev().collect();
    words.join(" ")
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(reverse_word_order("  hello   rust  world "), "world rust hello"); } }"#
    ),
    task!(
        "rv99_020_in_place_dedup_sorted",
        "ownership_borrowing",
        "Deduplicate consecutive equal items in-place on `vec` (`vec` need not be globally sorted) and return the new length.",
        "pub fn dedup_adjacent_in_place<T: PartialEq>(vec: &mut Vec<T>) -> usize",
        r#"pub fn dedup_adjacent_in_place<T: PartialEq>(vec: &mut Vec<T>) -> usize {
    vec.dedup();
    vec.len()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut v = vec![1, 1, 2, 1, 1]; assert_eq!(dedup_adjacent_in_place(&mut v), 3); assert_eq!(v, vec![1, 2, 1]); } }"#
    ),
    task!(
        "rv99_021_retain_prefix_while",
        "ownership_borrowing",
        "Truncate `items` to its longest leading prefix satisfying `pred`, returning the truncated count.",
        "pub fn truncate_after_first_false<T, F>(items: &mut Vec<T>, mut pred: F) -> usize where F: FnMut(&T) -> bool",
        r#"pub fn truncate_after_first_false<T, F>(items: &mut Vec<T>, mut pred: F) -> usize
where
    F: FnMut(&T) -> bool,
{
    let keep = items.iter().take_while(|x| pred(x)).count();
    let dropped = items.len() - keep;
    items.truncate(keep);
    dropped
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut v = vec![2, 4, 5, 6]; assert_eq!(truncate_after_first_false(&mut v, |x| x % 2 == 0), 2); assert_eq!(v, vec![2, 4]); } }"#
    ),
    task!(
        "rv99_022_borrowed_env_pairs",
        "ownership_borrowing",
        "Parse `&[&str]` lines of `KEY=VAL` using a map lookup helper (`None` if key starts empty or line lacks `'='`); later lines override earlier ones without cloning keys unnecessarily when absent.",
        "pub fn collect_kv_borrowed<'a>(lines: &'a [&'a str]) -> std::collections::BTreeMap<&'a str, &'a str>",
        r#"use std::collections::BTreeMap;

pub fn collect_kv_borrowed<'a>(lines: &'a [&'a str]) -> BTreeMap<&'a str, &'a str> {
    let mut map = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once('=') {
            let kt = k.trim();
            if !kt.is_empty() {
                map.insert(kt, v.trim());
            }
        }
    }
    map
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let l = ["A=1", "=2", "bad", "A=3"]; let m = collect_kv_borrowed(&l); assert_eq!(m.get("A"), Some(&"3")); assert_eq!(m.len(), 1); } }"#
    ),
    task!(
        "rv99_023_slice_chunks_exact_sum",
        "ownership_borrowing",
        "Partition `nums` into contiguous chunks of size `k` (`k > 0`; `None` if `k == 0`) and sum each chunk (including any trailing partial chunk).",
        "pub fn chunk_sums(nums: &[i64], k: usize) -> Option<Vec<i64>>",
        r#"pub fn chunk_sums(nums: &[i64], k: usize) -> Option<Vec<i64>> {
    if k == 0 {
        return None;
    }
    Some(nums.chunks(k).map(|c| c.iter().sum()).collect())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(chunk_sums(&[1, 2, 3, 4, 5], 2), Some(vec![3, 7, 5])); assert_eq!(chunk_sums(&[1], 0), None); } }"#
    ),
    task!(
        "rv99_024_closure_accumulator_map",
        "ownership_borrowing",
        "Apply a state-updating transformation across `nums` keeping running sum and emitting `(elem, prefix_sum_including_elem)` via closure capture.",
        "pub fn running_pairs(nums: &[i64]) -> Vec<(i64, i64)>",
        r#"pub fn running_pairs(nums: &[i64]) -> Vec<(i64, i64)> {
    let mut acc = 0i64;
    nums.iter()
        .map(|&x| {
            acc += x;
            (x, acc)
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(running_pairs(&[3, -1, 4]), vec![(3, 3), (-1, 2), (4, 6)]); } }"#
    ),
    task!(
        "rv99_025_transpose_opt_vec",
        "ownership_borrowing",
        "Convert `Vec<Option<T>>` into `Option<Vec<T>>`, returning `None` immediately on the first `None` element.",
        "pub fn sequence_options<T>(items: Vec<Option<T>>) -> Option<Vec<T>>",
        r#"pub fn sequence_options<T>(items: Vec<Option<T>>) -> Option<Vec<T>> {
    items.into_iter().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sequence_options(vec![Some(1), Some(2)]), Some(vec![1, 2])); assert_eq!(sequence_options(vec![Some(1), None]), None); } }"#
    ),
    task!(
        "rv99_026_split_slice_on_pred",
        "ownership_borrowing",
        "Split `&[i32]` on elements equal to `sep` into a vector of sub-slices (omitting empty slices).",
        "pub fn split_nonempty_by_val<'a>(items: &'a [i32], sep: i32) -> Vec<&'a [i32]>",
        r#"pub fn split_nonempty_by_val<'a>(items: &'a [i32], sep: i32) -> Vec<&'a [i32]> {
    items.split(|&x| x == sep).filter(|s| !s.is_empty()).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(split_nonempty_by_val(&[0, 1, 2, 0, 0, 3, 0], 0), vec![&[1, 2][..], &[3][..]]); } }"#
    ),
    task!(
        "rv99_027_rotate_slice_left_mut",
        "ownership_borrowing",
        "Rotate `items` left in-place by `k` positions (handling `k >= items.len()` and empty slices safely).",
        "pub fn rotate_slice_left<T>(items: &mut [T], k: usize)",
        r#"pub fn rotate_slice_left<T>(items: &mut [T], k: usize) {
    if !items.is_empty() {
        let shift = k % items.len();
        items.rotate_left(shift);
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut v = [1, 2, 3, 4]; rotate_slice_left(&mut v, 6); assert_eq!(v, [3, 4, 1, 2]); rotate_slice_left::<i32>(&mut [], 3); } }"#
    ),
    task!(
        "rv99_028_nested_ref_deref_eq",
        "ownership_borrowing",
        "Count how many elements in `items` equal `target` without triggering Rust 2024 pattern-deref errors.",
        "pub fn count_matching_refs<T: PartialEq>(items: &[T], target: &T) -> usize",
        r#"pub fn count_matching_refs<T: PartialEq>(items: &[T], target: &T) -> usize {
    items.iter().filter(|x| *x == target).count()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_matching_refs(&["a", "b", "a"], &"a"), 2); } }"#
    ),
    task!(
        "rv99_029_find_last_index_matching",
        "ownership_borrowing",
        "Return the index of the last element in `items` matching `pred`, or `None`.",
        "pub fn rfind_index<T, F>(items: &[T], mut pred: F) -> Option<usize> where F: FnMut(&T) -> bool",
        r#"pub fn rfind_index<T, F>(items: &[T], mut pred: F) -> Option<usize>
where
    F: FnMut(&T) -> bool,
{
    items.iter().rposition(|x| pred(x))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(rfind_index(&[10, 20, 10, 30], |&x| x == 10), Some(2)); assert_eq!(rfind_index(&[1], |&x| x > 9), None); } }"#
    ),
    task!(
        "rv99_030_join_nonempty_strs",
        "ownership_borrowing",
        "Join trimmed non-empty `&str` items using `sep`, skipping blank items cleanly.",
        "pub fn join_nonblank(items: &[&str], sep: &str) -> String",
        r#"pub fn join_nonblank(items: &[&str], sep: &str) -> String {
    let mut out = String::new();
    for s in items.iter().map(|x| x.trim()).filter(|x| !x.is_empty()) {
        if !out.is_empty() {
            out.push_str(sep);
        }
        out.push_str(s);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(join_nonblank(&[" ", "foo", "", " bar "], ","), "foo,bar"); } }"#
    ),
];

const NUMERIC_AND_CHECKED: &[CuratedRustTask] = &[
    task!(
        "rv99_031_f64_sort_min_max",
        "numeric_precision",
        "Return `Some((min, max))` over `samples` using IEEE-754 `f64::total_cmp` ordering, or `None` if `samples` is empty or contains any `NaN`.",
        "pub fn safe_f64_min_max(samples: &[f64]) -> Option<(f64, f64)>",
        r#"pub fn safe_f64_min_max(samples: &[f64]) -> Option<(f64, f64)> {
    if samples.is_empty() || samples.iter().any(|x| x.is_nan()) {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    Some((sorted[0], sorted[sorted.len() - 1]))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(safe_f64_min_max(&[3.5, -1.0, 2.0]), Some((-1.0, 3.5))); assert_eq!(safe_f64_min_max(&[1.0, f64::NAN]), None); assert_eq!(safe_f64_min_max(&[]), None); } }"#
    ),
    task!(
        "rv99_032_f64_quantile_nearest_rank",
        "numeric_precision",
        "Compute the `p`-quantile (`0.0 <= p <= 1.0`) using nearest-rank sorted by `f64::total_cmp`; return `None` if `samples` is empty, has `NaN`, or `p` is outside `[0.0, 1.0]` / `NaN`.",
        "pub fn f64_quantile(samples: &[f64], p: f64) -> Option<f64>",
        r#"pub fn f64_quantile(samples: &[f64], p: f64) -> Option<f64> {
    if samples.is_empty() || p.is_nan() || !(0.0..=1.0).contains(&p) || samples.iter().any(|x| x.is_nan()) {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let idx = ((p * (sorted.len() - 1) as f64).round() as usize).min(sorted.len() - 1);
    Some(sorted[idx])
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(f64_quantile(&[10.0, 40.0, 20.0, 30.0], 0.0), Some(10.0)); assert_eq!(f64_quantile(&[10.0, 40.0, 20.0, 30.0], 1.0), Some(40.0)); assert_eq!(f64_quantile(&[1.0], 1.5), None); } }"#
    ),
    task!(
        "rv99_033_checked_sum_i64",
        "numeric_precision",
        "Sum `vals` using checked `i64` arithmetic, returning `None` on overflow.",
        "pub fn checked_sum_i64(vals: &[i64]) -> Option<i64>",
        r#"pub fn checked_sum_i64(vals: &[i64]) -> Option<i64> {
    let mut acc = 0i64;
    for &v in vals {
        acc = acc.checked_add(v)?;
    }
    Some(acc)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_sum_i64(&[1, 2, -3]), Some(0)); assert_eq!(checked_sum_i64(&[i64::MAX, 1]), None); } }"#
    ),
    task!(
        "rv99_034_checked_product_u64",
        "numeric_precision",
        "Multiply all elements in `vals` using checked `u64` arithmetic (`Some(1)` for empty slice, `None` on overflow).",
        "pub fn checked_product_u64(vals: &[u64]) -> Option<u64>",
        r#"pub fn checked_product_u64(vals: &[u64]) -> Option<u64> {
    let mut acc = 1u64;
    for &v in vals {
        acc = acc.checked_mul(v)?;
    }
    Some(acc)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_product_u64(&[2, 3, 4]), Some(24)); assert_eq!(checked_product_u64(&[u64::MAX, 2]), None); assert_eq!(checked_product_u64(&[]), Some(1)); } }"#
    ),
    task!(
        "rv99_035_checked_pow_i64",
        "numeric_precision",
        "Compute `base^exp` in checked `i64` arithmetic without `overflow` panics.",
        "pub fn checked_pow_i64(base: i64, exp: u32) -> Option<i64>",
        r#"pub fn checked_pow_i64(base: i64, exp: u32) -> Option<i64> {
    base.checked_pow(exp)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_pow_i64(-3, 3), Some(-27)); assert_eq!(checked_pow_i64(2, 63), None); } }"#
    ),
    task!(
        "rv99_036_safe_checked_neg_i8",
        "numeric_precision",
        "Safely negate every `i8` element in `vals`, returning `None` if any element is `i8::MIN` (`checked_neg`).",
        "pub fn negate_all_i8(vals: &[i8]) -> Option<Vec<i8>>",
        r#"pub fn negate_all_i8(vals: &[i8]) -> Option<Vec<i8>> {
    vals.iter().map(|&x| x.checked_neg()).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(negate_all_i8(&[1, -5, 0]), Some(vec![-1, 5, 0])); assert_eq!(negate_all_i8(&[i8::MIN]), None); } }"#
    ),
    task!(
        "rv99_037_saturating_scale_clamp",
        "numeric_precision",
        "Compute `(val * num + den / 2) / den` rounded half-up in `u128` to avoid overflow and return `None` if `den == 0` or the final quotient exceeds `u64::MAX`.",
        "pub fn rounded_ratio_u64(val: u64, num: u64, den: u64) -> Option<u64>",
        r#"pub fn rounded_ratio_u64(val: u64, num: u64, den: u64) -> Option<u64> {
    if den == 0 {
        return None;
    }
    let prod = u128::from(val) * u128::from(num) + (u128::from(den) / 2);
    u64::try_from(prod / u128::from(den)).ok()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(rounded_ratio_u64(10, 1, 3), Some(3)); assert_eq!(rounded_ratio_u64(10, 2, 3), Some(7)); assert_eq!(rounded_ratio_u64(u64::MAX, 2, 1), None); assert_eq!(rounded_ratio_u64(1, 1, 0), None); } }"#
    ),
    task!(
        "rv99_038_weighted_mean_f64",
        "numeric_precision",
        "Compute the weighted mean `sum(v*w) / sum(w)` of `(value, weight)` pairs; return `None` on empty input, negative/`NaN` weight, `NaN` value, or zero total weight.",
        "pub fn safe_weighted_mean(pairs: &[(f64, f64)]) -> Option<f64>",
        r#"pub fn safe_weighted_mean(pairs: &[(f64, f64)]) -> Option<f64> {
    if pairs.is_empty() {
        return None;
    }
    let mut num = 0.0f64;
    let mut den = 0.0f64;
    for &(v, w) in pairs {
        if !v.is_finite() || !w.is_finite() || w < 0.0 {
            return None;
        }
        num += v * w;
        den += w;
    }
    if den <= 0.0 { None } else { Some(num / den) }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(safe_weighted_mean(&[(10.0, 1.0), (20.0, 3.0)]), Some(17.5)); assert_eq!(safe_weighted_mean(&[(1.0, 0.0)]), None); assert_eq!(safe_weighted_mean(&[(1.0, -1.0)]), None); } }"#
    ),
    task!(
        "rv99_039_midpoint_no_overflow",
        "numeric_precision",
        "Compute the exact floor midpoint of two `u64` numbers `(a + b) / 2` without overflow.",
        "pub fn floor_midpoint_u64(a: u64, b: u64) -> u64",
        r#"pub fn floor_midpoint_u64(a: u64, b: u64) -> u64 {
    a.midpoint(b)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(floor_midpoint_u64(u64::MAX, u64::MAX - 2), u64::MAX - 1); assert_eq!(floor_midpoint_u64(2, 5), 3); } }"#
    ),
    task!(
        "rv99_040_u64_div_ceil_checked",
        "numeric_precision",
        "Return `Some(num.div_ceil(den))` or `None` if `den == 0`.",
        "pub fn checked_div_ceil(num: u64, den: u64) -> Option<u64>",
        r#"pub fn checked_div_ceil(num: u64, den: u64) -> Option<u64> {
    (den != 0).then(|| num.div_ceil(den))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_div_ceil(10, 3), Some(4)); assert_eq!(checked_div_ceil(0, 3), Some(0)); assert_eq!(checked_div_ceil(5, 0), None); } }"#
    ),
    task!(
        "rv99_041_euclid_rem_wrap",
        "numeric_precision",
        "Wrap `idx` (`isize`) into `0..len` using Euclidean remainder (`None` if `len == 0`).",
        "pub fn wrap_index_euclid(idx: isize, len: usize) -> Option<usize>",
        r#"pub fn wrap_index_euclid(idx: isize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let m = i128::from(idx as i64).rem_euclid(len as i128);
    Some(m as usize)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(wrap_index_euclid(-1, 5), Some(4)); assert_eq!(wrap_index_euclid(7, 5), Some(2)); assert_eq!(wrap_index_euclid(0, 0), None); } }"#
    ),
    task!(
        "rv99_042_clamp_f64_finite",
        "numeric_precision",
        "Clamp `x` to `[lo, hi]`, returning `None` if `lo > hi` or any argument is non-finite (`NaN`/infinity).",
        "pub fn safe_clamp_f64(x: f64, lo: f64, hi: f64) -> Option<f64>",
        r#"pub fn safe_clamp_f64(x: f64, lo: f64, hi: f64) -> Option<f64> {
    if !x.is_finite() || !lo.is_finite() || !hi.is_finite() || lo > hi {
        return None;
    }
    Some(x.clamp(lo, hi))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(safe_clamp_f64(12.0, 0.0, 10.0), Some(10.0)); assert_eq!(safe_clamp_f64(f64::NAN, 0.0, 1.0), None); assert_eq!(safe_clamp_f64(1.0, 5.0, 2.0), None); } }"#
    ),
    task!(
        "rv99_043_checked_mean_i64",
        "numeric_precision",
        "Compute exact truncated integer mean (`sum / len`) using `i128` accumulation so sums never overflow `i64`; `None` if empty.",
        "pub fn safe_integer_mean(nums: &[i64]) -> Option<i64>",
        r#"pub fn safe_integer_mean(nums: &[i64]) -> Option<i64> {
    if nums.is_empty() {
        return None;
    }
    let sum: i128 = nums.iter().map(|&x| i128::from(x)).sum();
    Some((sum / (nums.len() as i128)) as i64)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(safe_integer_mean(&[i64::MAX, i64::MAX]), Some(i64::MAX)); assert_eq!(safe_integer_mean(&[]), None); } }"#
    ),
    task!(
        "rv99_044_saturating_sub_u64_sum",
        "numeric_precision",
        "Return the sum of `a.saturating_sub(b)` across matching pairs `(a, b)` in `pairs` using `saturating_add`.",
        "pub fn sum_positive_excess(pairs: &[(u64, u64)]) -> u64",
        r#"pub fn sum_positive_excess(pairs: &[(u64, u64)]) -> u64 {
    pairs.iter().fold(0u64, |acc, &(a, b)| acc.saturating_add(a.saturating_sub(b)))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sum_positive_excess(&[(10, 3), (2, 9), (7, 7)]), 7); } }"#
    ),
    task!(
        "rv99_045_variance_population_f64",
        "numeric_precision",
        "Compute population variance of `samples` using Welford's numerically stable one-pass algorithm; `None` if empty or any value is non-finite.",
        "pub fn population_variance(samples: &[f64]) -> Option<f64>",
        r#"pub fn population_variance(samples: &[f64]) -> Option<f64> {
    if samples.is_empty() || samples.iter().any(|x| !x.is_finite()) {
        return None;
    }
    let mut n = 0.0f64;
    let mut mean = 0.0f64;
    let mut m2 = 0.0f64;
    for &x in samples {
        n += 1.0;
        let delta = x - mean;
        mean += delta / n;
        let delta2 = x - mean;
        m2 += delta * delta2;
    }
    Some(m2 / n)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!((population_variance(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]).unwrap() - 4.0).abs() < 1e-9); assert_eq!(population_variance(&[]), None); } }"#
    ),
    task!(
        "rv99_046_decimal_cents_parse",
        "numeric_precision",
        "Parse a decimal dollar string (`\"12.34\"`, `\"-0.05\"`, `\"42\"`, `\"7.5\"`) into exact `i64` cents; reject empty, multiple dots, >2 fractional digits, or overflow with `Err`.",
        "pub fn parse_usd_cents(raw: &str) -> Result<i64, String>",
        r#"pub fn parse_usd_cents(raw: &str) -> Result<i64, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("empty".into());
    }
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    if rest.is_empty() {
        return Err("missing digits".into());
    }
    let (whole_s, frac_s) = rest.split_once('.').unwrap_or((rest, ""));
    if whole_s.is_empty() && frac_s.is_empty() {
        return Err("empty number".into());
    }
    if !whole_s.bytes().all(|b| b.is_ascii_digit()) || !frac_s.bytes().all(|b| b.is_ascii_digit()) || frac_s.len() > 2 {
        return Err("bad decimal".into());
    }
    let whole = if whole_s.is_empty() { 0i64 } else { whole_s.parse::<i64>().map_err(|e| e.to_string())? };
    let frac = match frac_s.len() {
        0 => 0i64,
        1 => frac_s.parse::<i64>().map_err(|e| e.to_string())? * 10,
        2 => frac_s.parse::<i64>().map_err(|e| e.to_string())?,
        _ => unreachable!(),
    };
    let mag = whole.checked_mul(100).and_then(|w| w.checked_add(frac)).ok_or_else(|| "overflow".to_string())?;
    Ok(if neg { -mag } else { mag })
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_usd_cents("12.34"), Ok(1234)); assert_eq!(parse_usd_cents("-0.5"), Ok(-50)); assert_eq!(parse_usd_cents("42"), Ok(4200)); assert!(parse_usd_cents("1.234").is_err()); } }"#
    ),
    task!(
        "rv99_047_checked_arithmetic_seq_sum",
        "numeric_precision",
        "Compute the sum of `count` terms starting at `first` with step `diff` (`first + (first+diff) + ...`) using checked `i64` arithmetic.",
        "pub fn checked_arith_series(first: i64, diff: i64, count: u64) -> Option<i64>",
        r#"pub fn checked_arith_series(first: i64, diff: i64, count: u64) -> Option<i64> {
    if count == 0 {
        return Some(0);
    }
    let n = i128::from(count);
    let sum = n * (2 * i128::from(first) + (n - 1) * i128::from(diff)) / 2;
    i64::try_from(sum).ok()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_arith_series(1, 1, 100), Some(5050)); assert_eq!(checked_arith_series(5, 3, 0), Some(0)); assert_eq!(checked_arith_series(i64::MAX, 1, 2), None); } }"#
    ),
    task!(
        "rv99_048_is_power_of_four",
        "numeric_precision",
        "Return `true` iff `n` is a positive integer power of 4 (`1, 4, 16, 64, ...`).",
        "pub fn is_pow4_u64(n: u64) -> bool",
        r#"pub fn is_pow4_u64(n: u64) -> bool {
    n.is_power_of_two() && (n & 0x5555_5555_5555_5555) != 0
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(is_pow4_u64(1)); assert!(is_pow4_u64(16)); assert!(!is_pow4_u64(8)); assert!(!is_pow4_u64(0)); } }"#
    ),
    task!(
        "rv99_049_abs_diff_max_gap",
        "numeric_precision",
        "Return the maximum `abs_diff` between any pair of adjacent elements in `nums` (`0` if fewer than 2 elements).",
        "pub fn max_adjacent_abs_diff(nums: &[i64]) -> u64",
        r#"pub fn max_adjacent_abs_diff(nums: &[i64]) -> u64 {
    nums.windows(2).map(|w| w[0].abs_diff(w[1])).max().unwrap_or(0)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_adjacent_abs_diff(&[i64::MIN, i64::MAX]), u64::MAX); assert_eq!(max_adjacent_abs_diff(&[5]), 0); } }"#
    ),
    task!(
        "rv99_050_modular_add_mul",
        "numeric_precision",
        "Compute `(a * b + c) % m` for `u64` inputs without intermediate overflow (`None` if `m == 0`).",
        "pub fn mul_add_mod_u64(a: u64, b: u64, c: u64, m: u64) -> Option<u64>",
        r#"pub fn mul_add_mod_u64(a: u64, b: u64, c: u64, m: u64) -> Option<u64> {
    if m == 0 {
        return None;
    }
    let m128 = u128::from(m);
    let res = (u128::from(a % m) * u128::from(b % m) + u128::from(c % m)) % m128;
    Some(res as u64)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(mul_add_mod_u64(u64::MAX, u64::MAX, 5, 1_000_000_007), Some(114_944_274)); assert_eq!(mul_add_mod_u64(1, 2, 3, 0), None); } }"#
    ),
    task!(
        "rv99_051_fixed_point_lerp",
        "numeric_precision",
        "Linearly interpolate `a + t * (b - a)`, returning `None` if `a`, `b`, or `t` is non-finite or `t < 0.0 || t > 1.0`.",
        "pub fn checked_lerp(a: f64, b: f64, t: f64) -> Option<f64>",
        r#"pub fn checked_lerp(a: f64, b: f64, t: f64) -> Option<f64> {
    if !a.is_finite() || !b.is_finite() || !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return None;
    }
    Some(a + (b - a) * t)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_lerp(10.0, 20.0, 0.25), Some(12.5)); assert_eq!(checked_lerp(0.0, 1.0, 1.1), None); } }"#
    ),
    task!(
        "rv99_052_count_set_bits_pair",
        "numeric_precision",
        "Compute the Hamming distance (number of differing bit positions) between `a` and `b`.",
        "pub fn hamming_distance_u64(a: u64, b: u64) -> u32",
        r#"pub fn hamming_distance_u64(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(hamming_distance_u64(0b1010, 0b1100), 2); } }"#
    ),
    task!(
        "rv99_053_reverse_decimal_checked",
        "numeric_precision",
        "Reverse the base-10 digits of signed `n` (preserving sign, e.g. `-120 -> -21`), returning `None` on `i64` overflow.",
        "pub fn reverse_digits_i64(n: i64) -> Option<i64>",
        r#"pub fn reverse_digits_i64(n: i64) -> Option<i64> {
    let sign: i64 = if n < 0 { -1 } else { 1 };
    let mut rem = n.unsigned_abs();
    let mut rev = 0u64;
    while rem > 0 {
        rev = rev.checked_mul(10)?.checked_add(rem % 10)?;
        rem /= 10;
    }
    let abs_max = if sign < 0 { i64::MIN.unsigned_abs() } else { i64::MAX as u64 };
    if rev > abs_max {
        return None;
    }
    if sign < 0 && rev == abs_max {
        return Some(i64::MIN);
    }
    Some(sign * (rev as i64))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(reverse_digits_i64(-1200), Some(-21)); assert_eq!(reverse_digits_i64(8_085_774_586_302_733_229), None); assert_eq!(reverse_digits_i64(-9_085_774_586_302_733_229), None); } }"#
    ),
    task!(
        "rv99_054_integer_log2_floor",
        "numeric_precision",
        "Compute `Some(floor(log2(n)))` for positive `u64`, returning `None` for `0`.",
        "pub fn checked_ilog2_u64(n: u64) -> Option<u32>",
        r#"pub fn checked_ilog2_u64(n: u64) -> Option<u32> {
    n.checked_ilog2()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_ilog2_u64(0), None); assert_eq!(checked_ilog2_u64(1), Some(0)); assert_eq!(checked_ilog2_u64(15), Some(3)); assert_eq!(checked_ilog2_u64(16), Some(4)); } }"#
    ),
    task!(
        "rv99_055_checked_dot_u64",
        "numeric_precision",
        "Compute the dot product of two `u64` slices using `checked_mul` and `checked_add`, returning `Err(\"len\")` on length mismatch and `Err(\"overflow\")` on overflow.",
        "pub fn dot_u64_checked(a: &[u64], b: &[u64]) -> Result<u64, &'static str>",
        r#"pub fn dot_u64_checked(a: &[u64], b: &[u64]) -> Result<u64, &'static str> {
    if a.len() != b.len() {
        return Err("len");
    }
    let mut acc = 0u64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let p = x.checked_mul(y).ok_or("overflow")?;
        acc = acc.checked_add(p).ok_or("overflow")?;
    }
    Ok(acc)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(dot_u64_checked(&[2, 3], &[4, 5]), Ok(23)); assert_eq!(dot_u64_checked(&[1], &[]), Err("len")); assert_eq!(dot_u64_checked(&[u64::MAX], &[2]), Err("overflow")); } }"#
    ),
    task!(
        "rv99_056_sum_of_squares_u64",
        "numeric_precision",
        "Compute `1^2 + 2^2 + ... + n^2` in checked `u64` (`0` for `n == 0`, `None` on overflow).",
        "pub fn checked_sum_squares(n: u64) -> Option<u64>",
        r#"pub fn checked_sum_squares(n: u64) -> Option<u64> {
    let x = u128::from(n);
    let num = x * (x + 1) * (2 * x + 1);
    u64::try_from(num / 6).ok()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_sum_squares(0), Some(0)); assert_eq!(checked_sum_squares(3), Some(14)); assert_eq!(checked_sum_squares(10), Some(385)); } }"#
    ),
    task!(
        "rv99_057_signum_histogram",
        "numeric_precision",
        "Count `(negative_count, zero_count, positive_count)` across `nums`.",
        "pub fn sign_counts(nums: &[i64]) -> (usize, usize, usize)",
        r#"pub fn sign_counts(nums: &[i64]) -> (usize, usize, usize) {
    let (mut neg, mut zero, mut pos) = (0usize, 0usize, 0usize);
    for &x in nums {
        match x.cmp(&0) {
            std::cmp::Ordering::Less => neg += 1,
            std::cmp::Ordering::Equal => zero += 1,
            std::cmp::Ordering::Greater => pos += 1,
        }
    }
    (neg, zero, pos)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sign_counts(&[-2, 0, 5, -1, 0]), (2, 2, 1)); } }"#
    ),
    task!(
        "rv99_058_round_up_alignment",
        "numeric_precision",
        "Align `offset` up to the smallest multiple of `align` (`align` must be a non-zero power of two; `None` otherwise or on `usize` overflow).",
        "pub fn align_up_pow2(offset: usize, align: usize) -> Option<usize>",
        r#"pub fn align_up_pow2(offset: usize, align: usize) -> Option<usize> {
    if !align.is_power_of_two() {
        return None;
    }
    let mask = align - 1;
    offset.checked_add(mask).map(|v| v & !mask)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(align_up_pow2(13, 8), Some(16)); assert_eq!(align_up_pow2(16, 8), Some(16)); assert_eq!(align_up_pow2(5, 3), None); assert_eq!(align_up_pow2(usize::MAX, 4), None); } }"#
    ),
    task!(
        "rv99_059_is_finite_all_matrix",
        "numeric_precision",
        "Return `true` iff every element in every row of `mat` is finite (`!is_nan() && !is_infinite()`).",
        "pub fn matrix_all_finite(mat: &[Vec<f64>]) -> bool",
        r#"pub fn matrix_all_finite(mat: &[Vec<f64>]) -> bool {
    mat.iter().all(|row| row.iter().all(|x| x.is_finite()))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(matrix_all_finite(&[vec![1.0, -2.5], vec![]])); assert!(!matrix_all_finite(&[vec![f64::INFINITY]])); } }"#
    ),
    task!(
        "rv99_060_exponential_moving_avg",
        "numeric_precision",
        "Compute the exponential moving average series with smoothing factor `alpha` in `(0.0, 1.0]`: `ema[0] = xs[0]`, `ema[i] = alpha * xs[i] + (1 - alpha) * ema[i-1]`. Return `None` if `xs` or `alpha` is non-finite or `alpha <= 0.0 || alpha > 1.0`.",
        "pub fn ema_series(xs: &[f64], alpha: f64) -> Option<Vec<f64>>",
        r#"pub fn ema_series(xs: &[f64], alpha: f64) -> Option<Vec<f64>> {
    if !alpha.is_finite() || alpha <= 0.0 || alpha > 1.0 || xs.iter().any(|x| !x.is_finite()) {
        return None;
    }
    if xs.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::with_capacity(xs.len());
    let mut cur = xs[0];
    out.push(cur);
    for &x in &xs[1..] {
        cur = alpha * x + (1.0 - alpha) * cur;
        out.push(cur);
    }
    Some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(ema_series(&[10.0, 20.0], 0.5), Some(vec![10.0, 15.0])); assert_eq!(ema_series(&[1.0], 0.0), None); } }"#
    ),
    task!(
        "rv99_061_checked_add_duration_ms",
        "numeric_precision",
        "Sum step durations `(sec, ms)` normalized to total milliseconds using checked `u64` (`ms` may exceed `999`). Return `None` on overflow.",
        "pub fn sum_durations_to_ms(spans: &[(u64, u64)]) -> Option<u64>",
        r#"pub fn sum_durations_to_ms(spans: &[(u64, u64)]) -> Option<u64> {
    let mut total = 0u64;
    for &(sec, ms) in spans {
        let s_ms = sec.checked_mul(1000)?;
        total = total.checked_add(s_ms)?.checked_add(ms)?;
    }
    Some(total)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sum_durations_to_ms(&[(2, 500), (1, 1200)]), Some(4700)); assert_eq!(sum_durations_to_ms(&[(u64::MAX, 1)]), None); } }"#
    ),
    task!(
        "rv99_062_checked_i64_mean_pair",
        "numeric_precision",
        "Return element-wise average `((a[i] as i128 + b[i] as i128) / 2) as i64`, returning `None` if `a.len() != b.len()`.",
        "pub fn pairwise_trunc_avg(a: &[i64], b: &[i64]) -> Option<Vec<i64>>",
        r#"pub fn pairwise_trunc_avg(a: &[i64], b: &[i64]) -> Option<Vec<i64>> {
    if a.len() != b.len() {
        return None;
    }
    Some(
        a.iter()
            .zip(b.iter())
            .map(|(&x, &y)| ((i128::from(x) + i128::from(y)) / 2) as i64)
            .collect(),
    )
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(pairwise_trunc_avg(&[i64::MAX, -4], &[i64::MAX, -2]), Some(vec![i64::MAX, -3])); assert_eq!(pairwise_trunc_avg(&[1], &[]), None); } }"#
    ),
    task!(
        "rv99_063_count_divisible_range",
        "numeric_precision",
        "Count integers `x` in inclusive `[lo, hi]` divisible by positive `d` (`None` if `d == 0`, `Some(0)` if `lo > hi`).",
        "pub fn count_multiples_in_range(lo: u64, hi: u64, d: u64) -> Option<u64>",
        r#"pub fn count_multiples_in_range(lo: u64, hi: u64, d: u64) -> Option<u64> {
    if d == 0 {
        return None;
    }
    if lo > hi {
        return Some(0);
    }
    let up_hi = (hi / d) + 1;
    let below_lo = if lo == 0 { 0 } else { ((lo - 1) / d) + 1 };
    Some(up_hi - below_lo)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_multiples_in_range(0, 10, 5), Some(3)); assert_eq!(count_multiples_in_range(6, 10, 5), Some(1)); assert_eq!(count_multiples_in_range(10, 5, 2), Some(0)); assert_eq!(count_multiples_in_range(1, 5, 0), None); } }"#
    ),
    task!(
        "rv99_064_u32_clamped_add_slice",
        "numeric_precision",
        "Sum `&[u32]` saturating at `cap` (returning `cap` if raw sum exceeds `cap`).",
        "pub fn sum_capped_u32(vals: &[u32], cap: u32) -> u32",
        r#"pub fn sum_capped_u32(vals: &[u32], cap: u32) -> u32 {
    let mut acc = 0u32;
    for &v in vals {
        acc = acc.saturating_add(v);
        if acc >= cap {
            return cap;
        }
    }
    acc.min(cap)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(sum_capped_u32(&[3, 5, 10], 12), 12); assert_eq!(sum_capped_u32(&[3, 5], 12), 8); } }"#
    ),
    task!(
        "rv99_065_radix_digit_sum_u64",
        "numeric_precision",
        "Return the sum of digits of `n` in base `radix` (`2..=36`), or `None` if `radix < 2 || radix > 36`.",
        "pub fn digit_sum_in_base(mut n: u64, radix: u32) -> Option<u64>",
        r#"pub fn digit_sum_in_base(mut n: u64, radix: u32) -> Option<u64> {
    if !(2..=36).contains(&radix) {
        return None;
    }
    let r = u64::from(radix);
    let mut sum = 0u64;
    while n > 0 {
        sum += n % r;
        n /= r;
    }
    Some(sum)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(digit_sum_in_base(255, 16), Some(30)); assert_eq!(digit_sum_in_base(0, 10), Some(0)); assert_eq!(digit_sum_in_base(5, 1), None); } }"#
    ),
    task!(
        "rv99_066_f64_arg_max_total",
        "numeric_precision",
        "Return the index of the maximum element in `xs` using `f64::total_cmp` (first index on tie); return `None` if `xs` is empty or contains `NaN`.",
        "pub fn safe_argmax_f64(xs: &[f64]) -> Option<usize>",
        r#"pub fn safe_argmax_f64(xs: &[f64]) -> Option<usize> {
    if xs.is_empty() || xs.iter().any(|x| x.is_nan()) {
        return None;
    }
    let mut best_idx = 0usize;
    for (i, &x) in xs.iter().enumerate().skip(1) {
        if x.total_cmp(&xs[best_idx]).is_gt() {
            best_idx = i;
        }
    }
    Some(best_idx)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(safe_argmax_f64(&[1.0, 5.0, 5.0, 2.0]), Some(1)); assert_eq!(safe_argmax_f64(&[1.0, f64::NAN]), None); } }"#
    ),
];
