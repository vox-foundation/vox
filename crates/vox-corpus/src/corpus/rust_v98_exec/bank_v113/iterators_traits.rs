use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. Generic iterator & trait-bound functions across numeric/ord patterns (40 tasks)
    for (k, label) in [(2usize, "2"), (3, "3"), (4, "4"), (5, "5")] {
        let fn_take = format!("generic_top_{label}_sorted");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Given any iterator of `T: Ord`, return up to the `{k}` largest elements in descending order."),
            format!("pub fn {fn_take}<T: Ord, I: IntoIterator<Item = T>>(iter: I) -> Vec<T>"),
            format!("pub fn {fn_take}<T: Ord, I: IntoIterator<Item = T>>(iter: I) -> Vec<T> {{\n    let mut v: Vec<T> = iter.into_iter().collect();\n    v.sort_by(|a, b| b.cmp(a));\n    v.truncate({k});\n    v\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v = {fn_take}([1, 9, 3, 7, 5, 8]); assert_eq!(v[0], 9); assert_eq!(v.len(), {k}); }} }}"),
        ));
        seq += 1;

        let fn_bot = format!("generic_bottom_{label}_sorted");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Given any iterator of `T: Ord`, return up to the `{k}` smallest elements in ascending order."),
            format!("pub fn {fn_bot}<T: Ord, I: IntoIterator<Item = T>>(iter: I) -> Vec<T>"),
            format!("pub fn {fn_bot}<T: Ord, I: IntoIterator<Item = T>>(iter: I) -> Vec<T> {{\n    let mut v: Vec<T> = iter.into_iter().collect();\n    v.sort();\n    v.truncate({k});\n    v\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v = {fn_bot}([9, 1, 7, 3, 5, 2]); assert_eq!(v[0], 1); assert_eq!(v.len(), {k}); }} }}"),
        ));
        seq += 1;

        let fn_grp = format!("batch_into_{label}s");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Collect items from any iterator `I: IntoIterator<Item = T>` into consecutive `Vec<T>` batches of size `{k}` (last batch may be smaller)."),
            format!("pub fn {fn_grp}<T, I: IntoIterator<Item = T>>(iter: I) -> Vec<Vec<T>>"),
            format!("pub fn {fn_grp}<T, I: IntoIterator<Item = T>>(iter: I) -> Vec<Vec<T>> {{\n    let mut out = Vec::new();\n    let mut cur = Vec::with_capacity({k});\n    for item in iter {{\n        cur.push(item);\n        if cur.len() == {k} {{ out.push(std::mem::replace(&mut cur, Vec::with_capacity({k}))); }}\n    }}\n    if !cur.is_empty() {{ out.push(cur); }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let b = {fn_grp}(0..({k} + 1)); assert_eq!(b.len(), 2); assert_eq!(b[0].len(), {k}); assert_eq!(b[1].len(), 1); }} }}"),
        ));
        seq += 1;

        let fn_rep = format!("repeat_each_{label}_times");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Return a `Vec<T>` where each element of `xs: &[T]` (`T: Clone`) is repeated `{k}` consecutive times."),
            format!("pub fn {fn_rep}<T: Clone>(xs: &[T]) -> Vec<T>"),
            format!("pub fn {fn_rep}<T: Clone>(xs: &[T]) -> Vec<T> {{\n    xs.iter().flat_map(|x| std::iter::repeat_n(x.clone(), {k})).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v = {fn_rep}(&[1, 2]); assert_eq!(v.len(), 2 * {k}); assert_eq!(v[0], 1); assert_eq!(v[{k}], 2); }} }}"),
        ));
        seq += 1;

        let fn_sk = format!("skip_every_{label}th");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Collect items from `iter` while dropping every `{k}`-th item (1-based: indices `{k}-1, 2*{k}-1, ...`)."),
            format!("pub fn {fn_sk}<T, I: IntoIterator<Item = T>>(iter: I) -> Vec<T>"),
            format!("pub fn {fn_sk}<T, I: IntoIterator<Item = T>>(iter: I) -> Vec<T> {{\n    iter.into_iter().enumerate().filter(|(i, _)| (i + 1) % {k} != 0).map(|(_, x)| x).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v = {fn_sk}(0..({k} * 2)); assert_eq!(v.len(), ({k} - 1) * 2); }} }}"),
        ));
        seq += 1;

        let fn_asref = format!("join_as_ref_minlen_{label}");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Given `items: &[S]` where `S: AsRef<str>`, filter to strings with at least `{k}` bytes and join them with `\"-\"`."),
            format!("pub fn {fn_asref}<S: AsRef<str>>(items: &[S]) -> String"),
            format!("pub fn {fn_asref}<S: AsRef<str>>(items: &[S]) -> String {{\n    items.iter().map(AsRef::as_ref).filter(|s| s.len() >= {k}).collect::<Vec<_>>().join(\"-\")\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let a = \"x\".repeat({k}); assert_eq!({fn_asref}(&[\"a\", a.as_str()]), a); }} }}"),
        ));
        seq += 1;

        let fn_rot = format!("cyclic_window_{label}");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Return `xs.len()` cyclic windows of length `{k}` wrapping around the end of `xs: &[T]` (`T: Clone`), or empty if `xs.is_empty()`."),
            format!("pub fn {fn_rot}<T: Clone>(xs: &[T]) -> Vec<Vec<T>>"),
            format!("pub fn {fn_rot}<T: Clone>(xs: &[T]) -> Vec<Vec<T>> {{\n    let n = xs.len();\n    if n == 0 {{ return Vec::new(); }}\n    (0..n).map(|i| (0..{k}).map(|d| xs[(i + d) % n].clone()).collect()).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let w = {fn_rot}(&[10, 20]); assert_eq!(w.len(), 2); assert_eq!(w[0].len(), {k}); }} }}"),
        ));
        seq += 1;

        let fn_win = format!("all_adjacent_diff_le_{label}");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Return `true` iff every adjacent pair in `xs: &[i64]` satisfies `a.abs_diff(b) <= {k}`."),
            format!("pub fn {fn_win}(xs: &[i64]) -> bool"),
            format!("pub fn {fn_win}(xs: &[i64]) -> bool {{\n    xs.windows(2).all(|w| w[0].abs_diff(w[1]) <= {k} as u64)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert!({fn_win}(&[0, 1, 2])); assert!(!{fn_win}(&[0, ({k} as i64) + 5])); }} }}"),
        ));
        seq += 1;

        let fn_scan = format!("running_sum_cap_{label}0");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Use `Iterator::scan` to produce the running sum of `xs: &[u64]`, stopping before any step that would exceed `{k}0`."),
            format!("pub fn {fn_scan}(xs: &[u64]) -> Vec<u64>"),
            format!("pub fn {fn_scan}(xs: &[u64]) -> Vec<u64> {{\n    xs.iter().copied().scan(0u64, |acc, x| {{\n        let next = acc.checked_add(x)?;\n        if next > {k}0 {{ return None; }}\n        *acc = next;\n        Some(next)\n    }}).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_scan}(&[5, 5, 100]), vec![5, 10]); }} }}"),
        ));
        seq += 1;

        let fn_tf = format!("try_sum_max_{label}00");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Sum `xs: &[u64]` using `try_fold`, returning `Err(index)` at the first element that pushes the running total above `{k}00`."),
            format!("pub fn {fn_tf}(xs: &[u64]) -> Result<u64, usize>"),
            format!("pub fn {fn_tf}(xs: &[u64]) -> Result<u64, usize> {{\n    xs.iter().enumerate().try_fold(0u64, |acc, (i, &x)| {{\n        let next = acc.checked_add(x).ok_or(i)?;\n        if next > {k}00 {{ Err(i) }} else {{ Ok(next) }}\n    }})\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_tf}(&[10, 20]), Ok(30)); assert_eq!({fn_tf}(&[10, {k}00]), Err(1)); }} }}"),
        ));
        seq += 1;
    }

    // 2. Curated custom Iterator, Display/FromStr/Ord, & generic combinator tasks (40 tasks)
    let extras: &[(&str, &str, &str, &str)] = &[
        (
            "Interleave two slices `a` and `b` of `T: Clone`, appending any remaining tail from the longer slice.",
            "pub fn interleave_slices<T: Clone>(a: &[T], b: &[T]) -> Vec<T>",
            "pub fn interleave_slices<T: Clone>(a: &[T], b: &[T]) -> Vec<T> {\n    let mut out = Vec::with_capacity(a.len() + b.len());\n    let mut ia = a.iter();\n    let mut ib = b.iter();\n    loop {\n        match (ia.next(), ib.next()) {\n            (Some(x), Some(y)) => { out.push(x.clone()); out.push(y.clone()); }\n            (Some(x), None) => out.push(x.clone()),\n            (None, Some(y)) => out.push(y.clone()),\n            (None, None) => break,\n        }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(interleave_slices(&[1, 3, 5], &[2, 4]), vec![1, 2, 3, 4, 5]); } }",
        ),
        (
            "Zip two slices `a` and `b`, padding the shorter side with `pad_a` / `pad_b` until both are exhausted.",
            "pub fn zip_longest_padded<A: Clone, B: Clone>(a: &[A], b: &[B], pad_a: A, pad_b: B) -> Vec<(A, B)>",
            "pub fn zip_longest_padded<A: Clone, B: Clone>(a: &[A], b: &[B], pad_a: A, pad_b: B) -> Vec<(A, B)> {\n    let len = a.len().max(b.len());\n    (0..len).map(|i| (a.get(i).cloned().unwrap_or_else(|| pad_a.clone()), b.get(i).cloned().unwrap_or_else(|| pad_b.clone()))).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(zip_longest_padded(&[1, 2], &[\"a\"], 0, \"_\"), vec![(1, \"a\"), (2, \"_\")]); } }",
        ),
        (
            "Return `(min, max)` of any `IntoIterator<Item = T>` where `T: Ord + Clone` in a single pass, or `None` if empty.",
            "pub fn minmax_single_pass<T: Ord + Clone, I: IntoIterator<Item = T>>(iter: I) -> Option<(T, T)>",
            "pub fn minmax_single_pass<T: Ord + Clone, I: IntoIterator<Item = T>>(iter: I) -> Option<(T, T)> {\n    let mut it = iter.into_iter();\n    let first = it.next()?;\n    let mut lo = first.clone();\n    let mut hi = first;\n    for x in it {\n        if x < lo { lo = x.clone(); }\n        if x > hi { hi = x; }\n    }\n    Some((lo, hi))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(minmax_single_pass([4, 1, 9, 2]), Some((1, 9))); assert_eq!(minmax_single_pass(Vec::<i32>::new()), None); } }",
        ),
        (
            "Return `true` iff `iter` is strictly increasing (`a < b` for all consecutive elements).",
            "pub fn is_strictly_increasing<T: Ord, I: IntoIterator<Item = T>>(iter: I) -> bool",
            "pub fn is_strictly_increasing<T: Ord, I: IntoIterator<Item = T>>(iter: I) -> bool {\n    let mut it = iter.into_iter();\n    let Some(mut prev) = it.next() else { return true; };\n    for cur in it {\n        if cur <= prev { return false; }\n        prev = cur;\n    }\n    true\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(is_strictly_increasing([1, 2, 5])); assert!(!is_strictly_increasing([1, 2, 2])); } }",
        ),
        (
            "Group consecutive equal elements of `iter` into `Vec<(T, usize)>` run-length pairs (`T: Eq`).",
            "pub fn run_length_iter<T: Eq, I: IntoIterator<Item = T>>(iter: I) -> Vec<(T, usize)>",
            "pub fn run_length_iter<T: Eq, I: IntoIterator<Item = T>>(iter: I) -> Vec<(T, usize)> {\n    let mut out: Vec<(T, usize)> = Vec::new();\n    for item in iter {\n        if let Some(last) = out.last_mut() {\n            if last.0 == item { last.1 += 1; continue; }\n        }\n        out.push((item, 1));\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(run_length_iter(['a', 'a', 'b', 'a']), vec![('a', 2), ('b', 1), ('a', 1)]); } }",
        ),
        (
            "Find the index of the maximum element in `xs: &[T]` (`T: Ord`), breaking ties in favor of the *first* occurrence (unlike `Iterator::max_by` which picks last).",
            "pub fn argmax_first<T: Ord>(xs: &[T]) -> Option<usize>",
            "pub fn argmax_first<T: Ord>(xs: &[T]) -> Option<usize> {\n    let mut best_idx = 0usize;\n    let mut best = xs.first()?;\n    for (i, x) in xs.iter().enumerate().skip(1) {\n        if x > best { best = x; best_idx = i; }\n    }\n    Some(best_idx)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(argmax_first(&[3, 9, 9, 2]), Some(1)); assert_eq!(argmax_first::<i32>(&[]), None); } }",
        ),
        (
            "Find the index of the minimum element in `xs: &[T]` (`T: Ord`), breaking ties in favor of the *last* occurrence.",
            "pub fn argmin_last<T: Ord>(xs: &[T]) -> Option<usize>",
            "pub fn argmin_last<T: Ord>(xs: &[T]) -> Option<usize> {\n    let mut best_idx = 0usize;\n    let mut best = xs.first()?;\n    for (i, x) in xs.iter().enumerate().skip(1) {\n        if x <= best { best = x; best_idx = i; }\n    }\n    Some(best_idx)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(argmin_last(&[3, 1, 5, 1, 2]), Some(3)); assert_eq!(argmin_last::<i32>(&[]), None); } }",
        ),
        (
            "Compute the Cartesian product of `a: &[A]` and `b: &[B]` (`A: Clone, B: Clone`) in lexicographic `(a_idx, b_idx)` order.",
            "pub fn cartesian_product<A: Clone, B: Clone>(a: &[A], b: &[B]) -> Vec<(A, B)>",
            "pub fn cartesian_product<A: Clone, B: Clone>(a: &[A], b: &[B]) -> Vec<(A, B)> {\n    let mut out = Vec::with_capacity(a.len() * b.len());\n    for x in a { for y in b { out.push((x.clone(), y.clone())); } }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(cartesian_product(&[1, 2], &['x', 'y']), vec![(1, 'x'), (1, 'y'), (2, 'x'), (2, 'y')]); } }",
        ),
        (
            "Flatten one level of `Vec<Vec<T>>` while inserting `sep.clone()` between consecutive non-empty inner vectors.",
            "pub fn join_vecs_with_sep<T: Clone>(groups: &[Vec<T>], sep: T) -> Vec<T>",
            "pub fn join_vecs_with_sep<T: Clone>(groups: &[Vec<T>], sep: T) -> Vec<T> {\n    let mut out = Vec::new();\n    let mut first = true;\n    for g in groups {\n        if g.is_empty() { continue; }\n        if !first { out.push(sep.clone()); }\n        first = false;\n        out.extend_from_slice(g);\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(join_vecs_with_sep(&[vec![1, 2], vec![], vec![3]], 0), vec![1, 2, 0, 3]); } }",
        ),
        (
            "Return `true` iff `needle: &[T]` appears as a subsequence (not necessarily contiguous) of `haystack: &[T]` (`T: Eq`).",
            "pub fn is_subsequence<T: Eq>(needle: &[T], haystack: &[T]) -> bool",
            "pub fn is_subsequence<T: Eq>(needle: &[T], haystack: &[T]) -> bool {\n    let mut i = 0usize;\n    for x in haystack {\n        if i < needle.len() && *x == needle[i] { i += 1; }\n    }\n    i == needle.len()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(is_subsequence(&[1, 3, 5], &[0, 1, 2, 3, 4, 5])); assert!(!is_subsequence(&[3, 1], &[1, 2, 3])); } }",
        ),
        (
            "Format any slice `xs: &[T]` (`T: std::fmt::Display`) as a comma-separated string with `\" and \"` before the final item for `len >= 2` (e.g. `\"a, b and c\"`).",
            "pub fn format_human_list<T: std::fmt::Display>(xs: &[T]) -> String",
            "pub fn format_human_list<T: std::fmt::Display>(xs: &[T]) -> String {\n    match xs {\n        [] => String::new(),\n        [a] => a.to_string(),\n        [a, b] => format!(\"{a} and {b}\"),\n        [head @ .., last] => {\n            let prefix = head.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(\", \");\n            format!(\"{prefix} and {last}\")\n        }\n    }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(format_human_list(&[\"a\", \"b\", \"c\"]), \"a, b and c\"); assert_eq!(format_human_list(&[1, 2]), \"1 and 2\"); } }",
        ),
        (
            "Partition `iter` into `(matching, non_matching)` using a predicate `F: FnMut(&T) -> bool`.",
            "pub fn split_by_predicate<T, I: IntoIterator<Item = T>, F: FnMut(&T) -> bool>(iter: I, mut pred: F) -> (Vec<T>, Vec<T>)",
            "pub fn split_by_predicate<T, I: IntoIterator<Item = T>, F: FnMut(&T) -> bool>(iter: I, mut pred: F) -> (Vec<T>, Vec<T>) {\n    let (mut yes, mut no) = (Vec::new(), Vec::new());\n    for x in iter { if pred(&x) { yes.push(x); } else { no.push(x); } }\n    (yes, no)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(split_by_predicate(1..=5, |x| x % 2 == 0), (vec![2, 4], vec![1, 3, 5])); } }",
        ),
        (
            "Compute the first-order differences `xs[i+1] - xs[i]` for `xs: &[i64]` using `windows(2)`.",
            "pub fn adjacent_deltas(xs: &[i64]) -> Vec<i64>",
            "pub fn adjacent_deltas(xs: &[i64]) -> Vec<i64> {\n    xs.windows(2).map(|w| w[1] - w[0]).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(adjacent_deltas(&[10, 13, 9, 15]), vec![3, -4, 6]); } }",
        ),
        (
            "Apply a fallible mapping `f: FnMut(T) -> Result<U, E>` across `iter` and collect into `Result<Vec<U>, E>`, short-circuiting on the first `Err`.",
            "pub fn try_map_vec<T, U, E, I: IntoIterator<Item = T>, F: FnMut(T) -> Result<U, E>>(iter: I, f: F) -> Result<Vec<U>, E>",
            "pub fn try_map_vec<T, U, E, I: IntoIterator<Item = T>, F: FnMut(T) -> Result<U, E>>(iter: I, f: F) -> Result<Vec<U>, E> {\n    iter.into_iter().map(f).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(try_map_vec([\"1\", \"2\"], |s| s.parse::<i32>()), Ok(vec![1, 2])); assert!(try_map_vec([\"1\", \"x\"], |s| s.parse::<i32>()).is_err()); } }",
        ),
        (
            "Return the unique elements of `iter` (`T: Eq + std::hash::Hash + Clone`) that appear *strictly once*, preserving their original order.",
            "pub fn singleton_elements_ordered<T: Eq + std::hash::Hash + Clone, I: IntoIterator<Item = T>>(iter: I) -> Vec<T>",
            "pub fn singleton_elements_ordered<T: Eq + std::hash::Hash + Clone, I: IntoIterator<Item = T>>(iter: I) -> Vec<T> {\n    let items: Vec<T> = iter.into_iter().collect();\n    let mut counts = std::collections::HashMap::new();\n    for x in &items { *counts.entry(x.clone()).or_insert(0usize) += 1; }\n    items.into_iter().filter(|x| counts[x] == 1).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(singleton_elements_ordered([3, 1, 3, 2, 1, 4]), vec![2, 4]); } }",
        ),
        (
            "Unzip a slice of `(A, B, C)` triples (`A, B, C: Clone`) into `(Vec<A>, Vec<B>, Vec<C>)`.",
            "pub fn unzip_triples<A: Clone, B: Clone, C: Clone>(xs: &[(A, B, C)]) -> (Vec<A>, Vec<B>, Vec<C>)",
            "pub fn unzip_triples<A: Clone, B: Clone, C: Clone>(xs: &[(A, B, C)]) -> (Vec<A>, Vec<B>, Vec<C>) {\n    let (mut va, mut vb, mut vc) = (Vec::with_capacity(xs.len()), Vec::with_capacity(xs.len()), Vec::with_capacity(xs.len()));\n    for (a, b, c) in xs { va.push(a.clone()); vb.push(b.clone()); vc.push(c.clone()); }\n    (va, vb, vc)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(unzip_triples(&[(1, 'a', true), (2, 'b', false)]), (vec![1, 2], vec!['a', 'b'], vec![true, false])); } }",
        ),
        (
            "Implement a `RangeStep` iterator struct yielding `start, start + step, ...` strictly `< end` (empty if `step == 0` or `start >= end`) and collect it via `collect_range_step`.",
            "pub fn collect_range_step(start: u64, end: u64, step: u64) -> Vec<u64>",
            "pub struct RangeStep { cur: u64, end: u64, step: u64 }\nimpl Iterator for RangeStep {\n    type Item = u64;\n    fn next(&mut self) -> Option<u64> {\n        if self.step == 0 || self.cur >= self.end { return None; }\n        let v = self.cur;\n        self.cur = self.cur.saturating_add(self.step);\n        Some(v)\n    }\n}\npub fn collect_range_step(start: u64, end: u64, step: u64) -> Vec<u64> {\n    RangeStep { cur: start, end, step }.collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(collect_range_step(2, 10, 3), vec![2, 5, 8]); assert!(collect_range_step(2, 10, 0).is_empty()); } }",
        ),
        (
            "Sort `items: &mut [T]` by a derived key `K: Ord` descending, preserving relative order on ties (`sort_by_key` + `Reverse`).",
            "pub fn sort_desc_by_key<T, K: Ord, F: FnMut(&T) -> K>(items: &mut [T], mut key: F)",
            "pub fn sort_desc_by_key<T, K: Ord, F: FnMut(&T) -> K>(items: &mut [T], mut key: F) {\n    items.sort_by_key(|x| std::cmp::Reverse(key(x)));\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut v = vec![(\"a\", 2), (\"b\", 5), (\"c\", 5)]; sort_desc_by_key(&mut v, |x| x.1); assert_eq!(v, vec![(\"b\", 5), (\"c\", 5), (\"a\", 2)]); } }",
        ),
        (
            "Return the number of elements in `xs` that equal the maximum element (`0` if empty) for any `T: Ord`.",
            "pub fn count_max_elements<T: Ord>(xs: &[T]) -> usize",
            "pub fn count_max_elements<T: Ord>(xs: &[T]) -> usize {\n    let Some(m) = xs.iter().max() else { return 0; };\n    xs.iter().filter(|&x| x == m).count()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_max_elements(&[1, 5, 3, 5, 5]), 3); assert_eq!(count_max_elements::<i32>(&[]), 0); } }",
        ),
        (
            "Pair each element of `xs: &[T]` (`T: Clone`) with its previous element as `(Option<T>, T)`.",
            "pub fn with_previous<T: Clone>(xs: &[T]) -> Vec<(Option<T>, T)>",
            "pub fn with_previous<T: Clone>(xs: &[T]) -> Vec<(Option<T>, T)> {\n    let mut prev: Option<T> = None;\n    xs.iter().map(|x| {\n        let pair = (prev.clone(), x.clone());\n        prev = Some(x.clone());\n        pair\n    }).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(with_previous(&[10, 20, 30]), vec![(None, 10), (Some(10), 20), (Some(20), 30)]); } }",
        ),
    ];
    for &(prompt, sig, code, tests) in extras {
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            prompt,
            sig,
            code,
            tests,
        ));
        seq += 1;
    }

    // 20 more trait/combinator tasks across types (hit exact 80)
    for (ty, sfx) in [
        ("i32", "i32"),
        ("i64", "i64"),
        ("u32", "u32"),
        ("u64", "u64"),
    ] {
        let fn_rev = format!("fold_weighted_index_{sfx}");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Compute `sum((i + 1) * xs[i])` for `xs: &[{ty}]` using `enumerate` and saturating arithmetic."),
            format!("pub fn {fn_rev}(xs: &[{ty}]) -> {ty}"),
            format!("pub fn {fn_rev}(xs: &[{ty}]) -> {ty} {{\n    xs.iter().enumerate().fold(0 as {ty}, |acc, (i, &x)| acc.saturating_add(((i + 1) as {ty}).saturating_mul(x)))\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_rev}(&[10, 20, 30]), 140); }} }}"),
        ));
        seq += 1;

        let fn_all = format!("all_unique_{sfx}");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Return `true` iff all elements in `xs: &[{ty}]` are pairwise distinct."),
            format!("pub fn {fn_all}(xs: &[{ty}]) -> bool"),
            format!("pub fn {fn_all}(xs: &[{ty}]) -> bool {{\n    let mut seen = std::collections::HashSet::with_capacity(xs.len());\n    xs.iter().all(|&x| seen.insert(x))\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert!({fn_all}(&[1, 2, 3])); assert!(!{fn_all}(&[1, 2, 1])); }} }}"),
        ));
        seq += 1;

        let fn_zip = format!("elementwise_max_{sfx}");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Return a `Vec<{ty}>` containing `a[i].max(b[i])` for `i < a.len().min(b.len())`."),
            format!("pub fn {fn_zip}(a: &[{ty}], b: &[{ty}]) -> Vec<{ty}>"),
            format!("pub fn {fn_zip}(a: &[{ty}], b: &[{ty}]) -> Vec<{ty}> {{\n    a.iter().zip(b.iter()).map(|(&x, &y)| x.max(y)).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_zip}(&[1, 5, 2], &[3, 2, 9]), vec![3, 5, 9]); }} }}"),
        ));
        seq += 1;

        let fn_sum = format!("sum_at_even_indices_{sfx}");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            format!("Return the saturating sum of elements at even indices (`0, 2, 4, ...`) in `xs: &[{ty}]`."),
            format!("pub fn {fn_sum}(xs: &[{ty}]) -> {ty}"),
            format!("pub fn {fn_sum}(xs: &[{ty}]) -> {ty} {{\n    xs.iter().step_by(2).fold(0 as {ty}, |acc, &x| acc.saturating_add(x))\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_sum}(&[2, 9, 4, 8, 6]), 12); }} }}"),
        ));
        seq += 1;

        let fn_cnt = format!("count_strict_local_max_{sfx}");
        out.push(cand(
            format!("rv113_itr_{seq:03}"),
            "v113_iterators_traits",
            "Count interior indices `1..xs.len()-1` where `xs[i] > xs[i-1]` and `xs[i] > xs[i+1]`.".to_string(),
            format!("pub fn {fn_cnt}(xs: &[{ty}]) -> usize"),
            format!("pub fn {fn_cnt}(xs: &[{ty}]) -> usize {{\n    xs.windows(3).filter(|w| w[1] > w[0] && w[1] > w[2]).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_cnt}(&[1, 5, 2, 8, 3]), 2); assert_eq!({fn_cnt}(&[1, 2]), 0); }} }}"),
        ));
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
