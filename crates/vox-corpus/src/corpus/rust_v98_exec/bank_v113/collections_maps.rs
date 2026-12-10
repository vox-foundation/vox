use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. BTreeMap/HashMap aggregations across value types (24 tasks)
    for (vty, sfx) in [
        ("i64", "i64"),
        ("u64", "u64"),
        ("i32", "i32"),
        ("usize", "usize"),
    ] {
        let fn_sum = format!("sum_by_key_{sfx}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Aggregate `(key, value)` pairs into a `BTreeMap<String, {vty}>` by saturating-adding values for identical keys."),
            format!("pub fn {fn_sum}(pairs: &[(&str, {vty})]) -> std::collections::BTreeMap<String, {vty}>"),
            format!("pub fn {fn_sum}(pairs: &[(&str, {vty})]) -> std::collections::BTreeMap<String, {vty}> {{\n    let mut out = std::collections::BTreeMap::new();\n    for &(k, v) in pairs {{\n        let entry = out.entry(k.to_string()).or_insert(0{vty});\n        *entry = entry.saturating_add(v);\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let m = {fn_sum}(&[(\"a\", 2), (\"b\", 5), (\"a\", 3)]); assert_eq!(m.get(\"a\"), Some(&5)); assert_eq!(m.get(\"b\"), Some(&5)); }} }}"),
        ));
        seq += 1;

        let fn_max = format!("max_by_key_{sfx}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Return a `BTreeMap<String, {vty}>` storing the maximum value seen for each key."),
            format!("pub fn {fn_max}(pairs: &[(&str, {vty})]) -> std::collections::BTreeMap<String, {vty}>"),
            format!("pub fn {fn_max}(pairs: &[(&str, {vty})]) -> std::collections::BTreeMap<String, {vty}> {{\n    let mut out = std::collections::BTreeMap::new();\n    for &(k, v) in pairs {{\n        out.entry(k.to_string()).and_modify(|e: &mut {vty}| if v > *e {{ *e = v; }}).or_insert(v);\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let m = {fn_max}(&[(\"a\", 2), (\"a\", 9), (\"a\", 4)]); assert_eq!(m.get(\"a\"), Some(&9)); }} }}"),
        ));
        seq += 1;

        let fn_min = format!("min_by_key_{sfx}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Return a `BTreeMap<String, {vty}>` storing the minimum value seen for each key."),
            format!("pub fn {fn_min}(pairs: &[(&str, {vty})]) -> std::collections::BTreeMap<String, {vty}>"),
            format!("pub fn {fn_min}(pairs: &[(&str, {vty})]) -> std::collections::BTreeMap<String, {vty}> {{\n    let mut out = std::collections::BTreeMap::new();\n    for &(k, v) in pairs {{\n        out.entry(k.to_string()).and_modify(|e: &mut {vty}| if v < *e {{ *e = v; }}).or_insert(v);\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let m = {fn_min}(&[(\"a\", 8), (\"a\", 1), (\"a\", 4)]); assert_eq!(m.get(\"a\"), Some(&1)); }} }}"),
        ));
        seq += 1;

        let fn_grp = format!("group_values_sorted_{sfx}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Group `(key, value)` pairs into a `BTreeMap<String, Vec<{vty}>>` where each key's vector is sorted ascending."),
            format!("pub fn {fn_grp}(pairs: &[(&str, {vty})]) -> std::collections::BTreeMap<String, Vec<{vty}>>"),
            format!("pub fn {fn_grp}(pairs: &[(&str, {vty})]) -> std::collections::BTreeMap<String, Vec<{vty}>> {{\n    let mut out: std::collections::BTreeMap<String, Vec<{vty}>> = std::collections::BTreeMap::new();\n    for &(k, v) in pairs {{\n        out.entry(k.to_string()).or_default().push(v);\n    }}\n    for vals in out.values_mut() {{ vals.sort_unstable(); }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let m = {fn_grp}(&[(\"k\", 5), (\"k\", 1), (\"k\", 3)]); assert_eq!(m.get(\"k\").unwrap(), &vec![1, 3, 5]); }} }}"),
        ));
        seq += 1;

        let fn_merge = format!("merge_maps_right_wins_{sfx}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Merge two `BTreeMap<String, {vty}>` maps where entries in `right` override entries in `left`."),
            format!("pub fn {fn_merge}(left: &std::collections::BTreeMap<String, {vty}>, right: &std::collections::BTreeMap<String, {vty}>) -> std::collections::BTreeMap<String, {vty}>"),
            format!("pub fn {fn_merge}(left: &std::collections::BTreeMap<String, {vty}>, right: &std::collections::BTreeMap<String, {vty}>) -> std::collections::BTreeMap<String, {vty}> {{\n    let mut out = left.clone();\n    for (k, &v) in right {{ out.insert(k.clone(), v); }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let a = [(\"x\".into(), 1), (\"y\".into(), 2)].into_iter().collect(); let b = [(\"y\".into(), 9), (\"z\".into(), 3)].into_iter().collect(); let m = {fn_merge}(&a, &b); assert_eq!(m[\"x\"], 1); assert_eq!(m[\"y\"], 9); assert_eq!(m[\"z\"], 3); }} }}"),
        ));
        seq += 1;

        let fn_diff = format!("diff_maps_{sfx}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Return sorted keys where `a` and `b` (`BTreeMap<String, {vty}>`) differ in presence or value."),
            format!("pub fn {fn_diff}(a: &std::collections::BTreeMap<String, {vty}>, b: &std::collections::BTreeMap<String, {vty}>) -> Vec<String>"),
            format!("pub fn {fn_diff}(a: &std::collections::BTreeMap<String, {vty}>, b: &std::collections::BTreeMap<String, {vty}>) -> Vec<String> {{\n    let mut keys = std::collections::BTreeSet::new();\n    for k in a.keys().chain(b.keys()) {{\n        if a.get(k) != b.get(k) {{ keys.insert(k.clone()); }}\n    }}\n    keys.into_iter().collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let a = [(\"a\".into(), 1), (\"b\".into(), 2)].into_iter().collect(); let b = [(\"a\".into(), 1), (\"b\".into(), 3), (\"c\".into(), 4)].into_iter().collect(); assert_eq!({fn_diff}(&a, &b), vec![\"b\", \"c\"]); }} }}"),
        ));
        seq += 1;
    }

    // 2. Frequency, top-K, inverted index, LRU, multiset, and set algebra tasks (56 tasks: 36 parametric + 20 curated)
    for k in [1usize, 2, 3, 5] {
        let fn_topk = format!("top_{k}_frequent_words");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Return up to `{k}` most frequent strings in `words`, sorted by frequency descending then lexicographically ascending."),
            format!("pub fn {fn_topk}(words: &[&str]) -> Vec<(String, usize)>"),
            format!("pub fn {fn_topk}(words: &[&str]) -> Vec<(String, usize)> {{\n    let mut freq = std::collections::BTreeMap::<String, usize>::new();\n    for &w in words {{ *freq.entry(w.to_string()).or_insert(0) += 1; }}\n    let mut items: Vec<(String, usize)> = freq.into_iter().collect();\n    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));\n    items.truncate({k});\n    items\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let r = {fn_topk}(&[\"b\", \"a\", \"b\", \"c\", \"a\"]); assert_eq!(r[0], (\"a\".into(), 2)); assert!(r.len() <= {k}); }} }}"),
        ));
        seq += 1;

        let fn_atleast = format!("items_at_least_{k}_times");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Return all distinct `i64` values appearing at least `{k}` times in `xs`, sorted ascending."),
            format!("pub fn {fn_atleast}(xs: &[i64]) -> Vec<i64>"),
            format!("pub fn {fn_atleast}(xs: &[i64]) -> Vec<i64> {{\n    let mut freq = std::collections::BTreeMap::<i64, usize>::new();\n    for &x in xs {{ *freq.entry(x).or_insert(0) += 1; }}\n    freq.into_iter().filter(|&(_, c)| c >= {k}).map(|(v, _)| v).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v = vec![7i64; {k}]; assert_eq!({fn_atleast}(&v), vec![7]); }} }}"),
        ));
        seq += 1;

        let fn_bucket = format!("bucket_by_mod_{k}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Group integers `xs: &[i64]` into a `BTreeMap<i64, Vec<i64>>` keyed by `x.rem_euclid({k})`, preserving input order within each bucket."),
            format!("pub fn {fn_bucket}(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>>"),
            format!("pub fn {fn_bucket}(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>> {{\n    let mut out: std::collections::BTreeMap<i64, Vec<i64>> = std::collections::BTreeMap::new();\n    for &x in xs {{ out.entry(x.rem_euclid({k})).or_default().push(x); }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let m = {fn_bucket}(&[0, 1, -1]); assert!(m.contains_key(&0)); }} }}"),
        ));
        seq += 1;

        let fn_hist = format!("length_histogram_cap_{k}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Count strings by `s.chars().count().min({k})` into a `BTreeMap<usize, usize>`."),
            format!("pub fn {fn_hist}(items: &[&str]) -> std::collections::BTreeMap<usize, usize>"),
            format!("pub fn {fn_hist}(items: &[&str]) -> std::collections::BTreeMap<usize, usize> {{\n    let mut out = std::collections::BTreeMap::new();\n    for &s in items {{ *out.entry(s.chars().count().min({k})).or_insert(0) += 1; }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let m = {fn_hist}(&[\"\", \"abcdefg\"]); assert_eq!(m.get(&{k}), Some(&1)); }} }}"),
        ));
        seq += 1;
    }

    // 40 curated collection/map/set/cache tasks
    let extras: &[(&str, &str, &str, &str)] = &[
        (
            "Build an inverted index mapping each lowercase ASCII word to the sorted, deduplicated document indices (`0`-based) containing it.",
            "pub fn build_inverted_index(docs: &[&str]) -> std::collections::BTreeMap<String, Vec<usize>>",
            "pub fn build_inverted_index(docs: &[&str]) -> std::collections::BTreeMap<String, Vec<usize>> {\n    use std::collections::{BTreeMap, BTreeSet};\n    let mut map: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();\n    for (idx, doc) in docs.iter().enumerate() {\n        for raw in doc.split(|c: char| !c.is_ascii_alphanumeric()) {\n            if !raw.is_empty() {\n                map.entry(raw.to_ascii_lowercase()).or_default().insert(idx);\n            }\n        }\n    }\n    map.into_iter().map(|(k, s)| (k, s.into_iter().collect())).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let idx = build_inverted_index(&[\"Rust fast\", \"fast and safe rust\"]); assert_eq!(idx[\"rust\"], vec![0, 1]); assert_eq!(idx[\"safe\"], vec![1]); } }",
        ),
        (
            "Invert a `BTreeMap<String, String>` into `BTreeMap<String, Vec<String>>` where each value maps to all its original keys in sorted order.",
            "pub fn invert_string_map(m: &std::collections::BTreeMap<String, String>) -> std::collections::BTreeMap<String, Vec<String>>",
            "pub fn invert_string_map(m: &std::collections::BTreeMap<String, String>) -> std::collections::BTreeMap<String, Vec<String>> {\n    let mut out: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();\n    for (k, v) in m { out.entry(v.clone()).or_default().push(k.clone()); }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let m = [(\"a\".into(), \"1\".into()), (\"b\".into(), \"1\".into()), (\"c\".into(), \"2\".into())].into_iter().collect(); let inv = invert_string_map(&m); assert_eq!(inv[\"1\"], vec![\"a\", \"b\"]); } }",
        ),
        (
            "Deduplicate `items: &[&str]` while preserving first-seen order.",
            "pub fn dedup_preserve_order(items: &[&str]) -> Vec<String>",
            "pub fn dedup_preserve_order(items: &[&str]) -> Vec<String> {\n    let mut seen = std::collections::HashSet::new();\n    let mut out = Vec::new();\n    for &s in items {\n        if seen.insert(s) { out.push(s.to_string()); }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(dedup_preserve_order(&[\"b\", \"a\", \"b\", \"c\", \"a\"]), vec![\"b\", \"a\", \"c\"]); } }",
        ),
        (
            "Return the first non-repeating character in `s`, or `None` if every character repeats.",
            "pub fn first_unique_char(s: &str) -> Option<char>",
            "pub fn first_unique_char(s: &str) -> Option<char> {\n    let mut freq = std::collections::HashMap::<char, usize>::new();\n    for c in s.chars() { *freq.entry(c).or_insert(0) += 1; }\n    s.chars().find(|c| freq[c] == 1)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(first_unique_char(\"swiss\"), Some('w')); assert_eq!(first_unique_char(\"aabb\"), None); } }",
        ),
        (
            "Group anagrams from `words: &[&str]` into sorted groups (each group sorted ascending, and groups sorted by their first element).",
            "pub fn group_anagrams_sorted(words: &[&str]) -> Vec<Vec<String>>",
            "pub fn group_anagrams_sorted(words: &[&str]) -> Vec<Vec<String>> {\n    let mut map: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();\n    for &w in words {\n        let mut chars: Vec<char> = w.chars().collect();\n        chars.sort_unstable();\n        let key: String = chars.into_iter().collect();\n        map.entry(key).or_default().push(w.to_string());\n    }\n    let mut groups: Vec<Vec<String>> = map.into_values().map(|mut g| { g.sort(); g }).collect();\n    groups.sort_by(|a, b| a[0].cmp(&b[0]));\n    groups\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(group_anagrams_sorted(&[\"eat\",\"tea\",\"tan\",\"ate\",\"nat\",\"bat\"]), vec![vec![\"ate\",\"eat\",\"tea\"], vec![\"bat\"], vec![\"nat\",\"tan\"]]); } }",
        ),
        (
            "Simulate a bounded LRU cache of capacity `cap` processing `(\"get\", k, 0)` and `(\"put\", k, v)` ops, returning the list of `Option<i64>` results for each `get`.",
            "pub fn simulate_lru_ops(cap: usize, ops: &[(&str, i64, i64)]) -> Vec<Option<i64>>",
            "pub fn simulate_lru_ops(cap: usize, ops: &[(&str, i64, i64)]) -> Vec<Option<i64>> {\n    let mut order: Vec<(i64, i64)> = Vec::new();\n    let mut out = Vec::new();\n    for &(op, k, v) in ops {\n        match op {\n            \"get\" => {\n                if let Some(pos) = order.iter().position(|&(ek, _)| ek == k) {\n                    let item = order.remove(pos);\n                    order.push(item);\n                    out.push(Some(item.1));\n                } else {\n                    out.push(None);\n                }\n            }\n            \"put\" if cap > 0 => {\n                if let Some(pos) = order.iter().position(|&(ek, _)| ek == k) {\n                    order.remove(pos);\n                } else if order.len() == cap {\n                    order.remove(0);\n                }\n                order.push((k, v));\n            }\n            _ => {}\n        }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(simulate_lru_ops(2, &[(\"put\",1,10),(\"put\",2,20),(\"get\",1,0),(\"put\",3,30),(\"get\",2,0),(\"get\",3,0)]), vec![Some(10), None, Some(30)]); } }",
        ),
        (
            "Compute the Jaccard similarity `(|A ∩ B| * 10_000) / |A ∪ B|` in basis points (`10_000` if both sets are empty).",
            "pub fn jaccard_bps(a: &[&str], b: &[&str]) -> u32",
            "pub fn jaccard_bps(a: &[&str], b: &[&str]) -> u32 {\n    use std::collections::HashSet;\n    let sa: HashSet<&str> = a.iter().copied().collect();\n    let sb: HashSet<&str> = b.iter().copied().collect();\n    let union = sa.union(&sb).count();\n    if union == 0 { return 10_000; }\n    let inter = sa.intersection(&sb).count();\n    ((inter as u64 * 10_000) / union as u64) as u32\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(jaccard_bps(&[\"a\",\"b\"], &[\"b\",\"c\"]), 3333); assert_eq!(jaccard_bps(&[], &[]), 10_000); } }",
        ),
        (
            "Return `true` iff multiset `need` is a sub-multiset of `have` (every element appears at least as many times in `have` as in `need`).",
            "pub fn is_sub_multiset(need: &[i64], have: &[i64]) -> bool",
            "pub fn is_sub_multiset(need: &[i64], have: &[i64]) -> bool {\n    let mut counts = std::collections::HashMap::<i64, usize>::new();\n    for &x in have { *counts.entry(x).or_insert(0) += 1; }\n    for &x in need {\n        let Some(c) = counts.get_mut(&x) else { return false; };\n        if *c == 0 { return false; }\n        *c -= 1;\n    }\n    true\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(is_sub_multiset(&[1, 2, 2], &[2, 1, 3, 2])); assert!(!is_sub_multiset(&[2, 2, 2], &[2, 2])); } }",
        ),
        (
            "Return the length of the longest consecutive integer sequence (elements need not be adjacent in `xs`) using a `HashSet` in `O(n)` average time.",
            "pub fn longest_consecutive_seq(xs: &[i64]) -> usize",
            "pub fn longest_consecutive_seq(xs: &[i64]) -> usize {\n    let set: std::collections::HashSet<i64> = xs.iter().copied().collect();\n    let mut best = 0usize;\n    for &x in &set {\n        if !set.contains(&(x - 1)) {\n            let mut cur = x;\n            let mut len = 1usize;\n            while set.contains(&(cur + 1)) { cur += 1; len += 1; }\n            best = best.max(len);\n        }\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longest_consecutive_seq(&[100,4,200,1,3,2]), 4); assert_eq!(longest_consecutive_seq(&[]), 0); } }",
        ),
        (
            "Compute dense competition ranks (1-based: ties share rank, next distinct score gets rank + 1) for `scores: &[i64]` (higher score = better rank).",
            "pub fn dense_rank_desc(scores: &[i64]) -> Vec<usize>",
            "pub fn dense_rank_desc(scores: &[i64]) -> Vec<usize> {\n    let mut uniq: Vec<i64> = scores.to_vec();\n    uniq.sort_unstable_by(|a, b| b.cmp(a));\n    uniq.dedup();\n    let rank_map: std::collections::HashMap<i64, usize> = uniq.into_iter().enumerate().map(|(i, s)| (s, i + 1)).collect();\n    scores.iter().map(|s| rank_map[s]).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(dense_rank_desc(&[50, 90, 90, 70]), vec![3, 1, 1, 2]); } }",
        ),
        (
            "Return all pairs `(a, b)` with `a < b` from `xs` whose absolute difference equals `k: u64`, sorted ascending and deduplicated.",
            "pub fn unique_pairs_with_diff(xs: &[i64], k: u64) -> Vec<(i64, i64)>",
            "pub fn unique_pairs_with_diff(xs: &[i64], k: u64) -> Vec<(i64, i64)> {\n    let set: std::collections::BTreeSet<i64> = xs.iter().copied().collect();\n    let mut out = Vec::new();\n    if k == 0 { return out; }\n    for &a in &set {\n        if let Some(b) = a.checked_add_unsigned(k) {\n            if set.contains(&b) { out.push((a, b)); }\n        }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(unique_pairs_with_diff(&[1, 5, 3, 4, 2], 2), vec![(1, 3), (2, 4), (3, 5)]); } }",
        ),
        (
            "Compute the mode (most frequent element) of `xs: &[i64]`, breaking ties by choosing the smallest value. Return `None` if empty.",
            "pub fn mode_smallest_tie(xs: &[i64]) -> Option<i64>",
            "pub fn mode_smallest_tie(xs: &[i64]) -> Option<i64> {\n    let mut freq = std::collections::BTreeMap::<i64, usize>::new();\n    for &x in xs { *freq.entry(x).or_insert(0) += 1; }\n    freq.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))).map(|(v, _)| v)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(mode_smallest_tie(&[3, 1, 3, 1, 2]), Some(1)); assert_eq!(mode_smallest_tie(&[]), None); } }",
        ),
        (
            "Flatten nested `key.subkey` paths from `(section, key, val)` triples into a sorted `BTreeMap<String, String>` keyed by `\"{section}.{key}\"` (last write wins).",
            "pub fn flatten_section_keys(rows: &[(&str, &str, &str)]) -> std::collections::BTreeMap<String, String>",
            "pub fn flatten_section_keys(rows: &[(&str, &str, &str)]) -> std::collections::BTreeMap<String, String> {\n    let mut out = std::collections::BTreeMap::new();\n    for &(sec, k, v) in rows { out.insert(format!(\"{sec}.{k}\"), v.to_string()); }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let m = flatten_section_keys(&[(\"db\",\"host\",\"a\"),(\"db\",\"host\",\"b\")]); assert_eq!(m[\"db.host\"], \"b\"); } }",
        ),
        (
            "Return `true` iff two slices `a` and `b` are disjoint (share zero elements).",
            "pub fn are_disjoint_i64(a: &[i64], b: &[i64]) -> bool",
            "pub fn are_disjoint_i64(a: &[i64], b: &[i64]) -> bool {\n    let set: std::collections::HashSet<i64> = a.iter().copied().collect();\n    b.iter().all(|x| !set.contains(x))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(are_disjoint_i64(&[1, 2], &[3, 4])); assert!(!are_disjoint_i64(&[1, 2], &[2, 3])); } }",
        ),
        (
            "Return the number of distinct unordered pairs `(a, b)` (`a <= b`) in `xs` that sum to `target`.",
            "pub fn count_unique_two_sum_pairs(xs: &[i64], target: i64) -> usize",
            "pub fn count_unique_two_sum_pairs(xs: &[i64], target: i64) -> usize {\n    let mut freq = std::collections::HashMap::<i64, usize>::new();\n    for &x in xs { *freq.entry(x).or_insert(0) += 1; }\n    let mut seen = std::collections::HashSet::<(i64, i64)>::new();\n    for (&x, &cx) in &freq {\n        if let Some(y) = target.checked_sub(x) {\n            if x == y {\n                if cx >= 2 { seen.insert((x, x)); }\n            } else if freq.contains_key(&y) {\n                seen.insert((x.min(y), x.max(y)));\n            }\n        }\n    }\n    seen.len()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_unique_two_sum_pairs(&[1,5,3,3,2,4], 6), 3); } }",
        ),
        (
            "Return the symmetric difference count `|(A \\ B) ∪ (B \\ A)|` of two `&[&str]` sets.",
            "pub fn symmetric_diff_count(a: &[&str], b: &[&str]) -> usize",
            "pub fn symmetric_diff_count(a: &[&str], b: &[&str]) -> usize {\n    let sa: std::collections::HashSet<&str> = a.iter().copied().collect();\n    let sb: std::collections::HashSet<&str> = b.iter().copied().collect();\n    sa.symmetric_difference(&sb).count()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(symmetric_diff_count(&[\"a\",\"b\",\"b\"], &[\"b\",\"c\"]), 2); } }",
        ),
        (
            "Compute a frequency-sorted `Vec<(char, usize)>` for ASCII letters (lowercased) in `s`, sorted by count descending then char ascending.",
            "pub fn ascii_letter_freq_ranked(s: &str) -> Vec<(char, usize)>",
            "pub fn ascii_letter_freq_ranked(s: &str) -> Vec<(char, usize)> {\n    let mut counts = [0usize; 26];\n    for b in s.bytes() {\n        if b.is_ascii_alphabetic() { counts[(b.to_ascii_lowercase() - b'a') as usize] += 1; }\n    }\n    let mut out: Vec<(char, usize)> = counts.iter().enumerate().filter(|&(_, &c)| c > 0).map(|(i, &c)| ((b'a' + i as u8) as char, c)).collect();\n    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(ascii_letter_freq_ranked(\"BabA!\"), vec![('a', 2), ('b', 2)]); } }",
        ),
        (
            "Return the `BTreeSet<i64>` of elements that appear in EVERY non-empty slice of `lists` (empty set if `lists` is empty).",
            "pub fn intersect_all_lists(lists: &[&[i64]]) -> Vec<i64>",
            "pub fn intersect_all_lists(lists: &[&[i64]]) -> Vec<i64> {\n    let Some((&first, rest)) = lists.split_first() else { return Vec::new(); };\n    let mut common: std::collections::BTreeSet<i64> = first.iter().copied().collect();\n    for &lst in rest {\n        let cur: std::collections::BTreeSet<i64> = lst.iter().copied().collect();\n        common.retain(|x| cur.contains(x));\n    }\n    common.into_iter().collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(intersect_all_lists(&[&[1,2,3], &[2,3,4], &[3,2,5]]), vec![2, 3]); assert!(intersect_all_lists(&[]).is_empty()); } }",
        ),
        (
            "Partition `items: &[(&str, bool)]` into `(true_keys, false_keys)` where each output vector is sorted and deduplicated.",
            "pub fn partition_flag_keys(items: &[(&str, bool)]) -> (Vec<String>, Vec<String>)",
            "pub fn partition_flag_keys(items: &[(&str, bool)]) -> (Vec<String>, Vec<String>) {\n    let (mut t, mut f) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());\n    for &(k, flag) in items {\n        if flag { t.insert(k.to_string()); } else { f.insert(k.to_string()); }\n    }\n    (t.into_iter().collect(), f.into_iter().collect())\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(partition_flag_keys(&[(\"b\",true),(\"a\",false),(\"a\",true),(\"b\",true)]), (vec![\"a\".into(), \"b\".into()], vec![\"a\".into()])); } }",
        ),
        (
            "Return the cumulative sum of values in `m: &BTreeMap<i64, i64>` in ascending key order as `Vec<(i64, i64)>`.",
            "pub fn btree_prefix_sums(m: &std::collections::BTreeMap<i64, i64>) -> Vec<(i64, i64)>",
            "pub fn btree_prefix_sums(m: &std::collections::BTreeMap<i64, i64>) -> Vec<(i64, i64)> {\n    let mut acc = 0i64;\n    m.iter().map(|(&k, &v)| { acc += v; (k, acc) }).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let m = [(1, 10), (3, -2), (5, 7)].into_iter().collect(); assert_eq!(btree_prefix_sums(&m), vec![(1, 10), (3, 8), (5, 15)]); } }",
        ),
    ];
    for &(prompt, sig, code, tests) in extras {
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            prompt,
            sig,
            code,
            tests,
        ));
        seq += 1;
    }

    // 20 more deterministic map-threshold/filter tasks (to hit exact 80)
    for thresh in [0i64, 1, 5, 10, 100] {
        let tname = format!("t{thresh}");
        let fn_gt = format!("filter_map_gt_{tname}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Return a new `BTreeMap<String, i64>` keeping only entries whose value is strictly greater than `{thresh}`."),
            format!("pub fn {fn_gt}(m: &std::collections::BTreeMap<String, i64>) -> std::collections::BTreeMap<String, i64>"),
            format!("pub fn {fn_gt}(m: &std::collections::BTreeMap<String, i64>) -> std::collections::BTreeMap<String, i64> {{\n    m.iter().filter(|&(_, &v)| v > {thresh}).map(|(k, &v)| (k.clone(), v)).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let m = [(\"a\".into(), {thresh}), (\"b\".into(), {thresh} + 1)].into_iter().collect(); let f = {fn_gt}(&m); assert!(!f.contains_key(\"a\")); assert_eq!(f.get(\"b\"), Some(&({thresh} + 1))); }} }}"),
        ));
        seq += 1;

        let fn_cnt = format!("count_keys_ge_{tname}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Count how many entries in `m: &BTreeMap<String, i64>` have value `>= {thresh}`."),
            format!("pub fn {fn_cnt}(m: &std::collections::BTreeMap<String, i64>) -> usize"),
            format!("pub fn {fn_cnt}(m: &std::collections::BTreeMap<String, i64>) -> usize {{\n    m.values().filter(|&&v| v >= {thresh}).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let m = [(\"a\".into(), {thresh} - 1), (\"b\".into(), {thresh})].into_iter().collect(); assert_eq!({fn_cnt}(&m), 1); }} }}"),
        ));
        seq += 1;

        let fn_cap = format!("clamp_map_max_{tname}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Cap every value in `m: &mut BTreeMap<String, i64>` at `{thresh}` in place and return how many entries were modified."),
            format!("pub fn {fn_cap}(m: &mut std::collections::BTreeMap<String, i64>) -> usize"),
            format!("pub fn {fn_cap}(m: &mut std::collections::BTreeMap<String, i64>) -> usize {{\n    let mut changed = 0usize;\n    for v in m.values_mut() {{\n        if *v > {thresh} {{ *v = {thresh}; changed += 1; }}\n    }}\n    changed\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let mut m = [(\"a\".into(), {thresh} + 5), (\"b\".into(), {thresh} - 1)].into_iter().collect(); assert_eq!({fn_cap}(&mut m), 1); assert_eq!(m[\"a\"], {thresh}); }} }}"),
        ));
        seq += 1;

        let fn_key = format!("first_key_above_{tname}");
        out.push(cand(
            format!("rv113_map_{seq:03}"),
            "v113_collections_maps",
            format!("Return the lexicographically smallest key in `m: &BTreeMap<String, i64>` whose value is `> {thresh}`, or `None`."),
            format!("pub fn {fn_key}(m: &std::collections::BTreeMap<String, i64>) -> Option<String>"),
            format!("pub fn {fn_key}(m: &std::collections::BTreeMap<String, i64>) -> Option<String> {{\n    m.iter().find(|&(_, &v)| v > {thresh}).map(|(k, _)| k.clone())\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let m = [(\"a\".into(), {thresh}), (\"b\".into(), {thresh} + 2), (\"c\".into(), {thresh} + 3)].into_iter().collect(); assert_eq!({fn_key}(&m), Some(\"b\".into())); }} }}"),
        ));
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
