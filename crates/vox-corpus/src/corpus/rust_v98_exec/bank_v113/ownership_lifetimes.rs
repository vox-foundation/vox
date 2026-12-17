use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. Cow<'_, str> zero-copy normalization tasks (16 tasks)
    for (needle, repl, label) in [
        ("\t", "    ", "tabs_to_spaces"),
        ("\r\n", "\n", "crlf_to_lf"),
        ("  ", " ", "double_space"),
        ("\\", "/", "backslash_to_slash"),
    ] {
        let fn_cow = format!("cow_replace_{label}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Return `Cow::Borrowed(s)` when `s` does not contain `{needle:?}`, or `Cow::Owned` with all occurrences replaced by `{repl:?}`."),
            format!("pub fn {fn_cow}(s: &str) -> std::borrow::Cow<'_, str>"),
            format!("pub fn {fn_cow}(s: &str) -> std::borrow::Cow<'_, str> {{\n    if s.contains({needle:?}) {{\n        std::borrow::Cow::Owned(s.replace({needle:?}, {repl:?}))\n    }} else {{\n        std::borrow::Cow::Borrowed(s)\n    }}\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; use std::borrow::Cow; #[test] fn ok() {{ assert!(matches!({fn_cow}(\"plain\"), Cow::Borrowed(\"plain\"))); let s = format!(\"a{{0}}b\", {needle:?}); assert!(matches!({fn_cow}(&s), Cow::Owned(_))); }} }}"),
        ));
        seq += 1;

        let fn_strip = format!("cow_strip_prefix_{label}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Strip a single leading `{needle:?}` from `s` if present, returning a borrowed `&str` slice with the same lifetime as `s`."),
            format!("pub fn {fn_strip}<'a>(s: &'a str) -> &'a str"),
            format!("pub fn {fn_strip}<'a>(s: &'a str) -> &'a str {{\n    s.strip_prefix({needle:?}).unwrap_or(s)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = format!(\"{{0}}tail\", {needle:?}); assert_eq!({fn_strip}(&s), \"tail\"); assert_eq!({fn_strip}(\"plain\"), \"plain\"); }} }}"),
        ));
        seq += 1;

        let fn_split = format!("split_borrowed_{label}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Split `s` on `{needle:?}` and return a `Vec<&'a str>` of non-empty borrowed slices without allocating owned `String`s."),
            format!("pub fn {fn_split}<'a>(s: &'a str) -> Vec<&'a str>"),
            format!("pub fn {fn_split}<'a>(s: &'a str) -> Vec<&'a str> {{\n    s.split({needle:?}).filter(|p| !p.is_empty()).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = format!(\"x{{0}}{{0}}y\", {needle:?}); assert_eq!({fn_split}(&s), vec![\"x\", \"y\"]); }} }}"),
        ));
        seq += 1;

        let fn_pair = format!("split_once_borrowed_{label}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Split `s` at the first `{needle:?}` into `(&'a str, Option<&'a str>)` without allocating."),
            format!("pub fn {fn_pair}<'a>(s: &'a str) -> (&'a str, Option<&'a str>)"),
            format!("pub fn {fn_pair}<'a>(s: &'a str) -> (&'a str, Option<&'a str>) {{\n    match s.split_once({needle:?}) {{ Some((a, b)) => (a, Some(b)), None => (s, None) }}\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let s = format!(\"a{{0}}b\", {needle:?}); assert_eq!({fn_pair}(&s), (\"a\", Some(\"b\"))); assert_eq!({fn_pair}(\"only\"), (\"only\", None)); }} }}"),
        ));
        seq += 1;
    }

    // 2. Borrow-checked in-place mutation, Option/Result combinators, mem::take/swap, & lifetimes (24 tasks)
    for (ty, sfx) in [
        ("i32", "i32"),
        ("i64", "i64"),
        ("u32", "u32"),
        ("u64", "u64"),
    ] {
        let fn_rev = format!("reverse_in_place_{sfx}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Reverse `xs: &mut [{ty}]` in place using `swap` without allocating."),
            format!("pub fn {fn_rev}(xs: &mut [{ty}])"),
            format!("pub fn {fn_rev}(xs: &mut [{ty}]) {{\n    let n = xs.len();\n    for i in 0..(n / 2) {{ xs.swap(i, n - 1 - i); }}\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let mut v = [1, 2, 3, 4]; {fn_rev}(&mut v); assert_eq!(v, [4, 3, 2, 1]); }} }}"),
        ));
        seq += 1;

        let fn_keep = format!("retain_even_in_place_{sfx}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Retain only even `{ty}` elements in `v: &mut Vec<{ty}>` in place and return how many elements were removed."),
            format!("pub fn {fn_keep}(v: &mut Vec<{ty}>) -> usize"),
            format!("pub fn {fn_keep}(v: &mut Vec<{ty}>) -> usize {{\n    let before = v.len();\n    v.retain(|&x| x % 2 == 0);\n    before - v.len()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let mut v = vec![1, 2, 3, 4, 5]; assert_eq!({fn_keep}(&mut v), 3); assert_eq!(v, vec![2, 4]); }} }}"),
        ));
        seq += 1;

        let fn_take = format!("take_matching_prefix_{sfx}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Split `xs: &'a [{ty}]` into `(prefix, rest)` where `prefix` is the longest leading slice of elements `<= limit`."),
            format!("pub fn {fn_take}<'a>(xs: &'a [{ty}], limit: {ty}) -> (&'a [{ty}], &'a [{ty}])"),
            format!("pub fn {fn_take}<'a>(xs: &'a [{ty}], limit: {ty}) -> (&'a [{ty}], &'a [{ty}]) {{\n    let idx = xs.iter().position(|&x| x > limit).unwrap_or(xs.len());\n    xs.split_at(idx)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_take}(&[1, 3, 5, 2], 3), (&[1, 3][..], &[5, 2][..])); }} }}"),
        ));
        seq += 1;

        let fn_opt = format!("first_some_and_gt_{sfx}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Return the first `Some(v)` in `items: &[Option<{ty}>]` where `v > min_val`, or `None`."),
            format!("pub fn {fn_opt}(items: &[Option<{ty}>], min_val: {ty}) -> Option<{ty}>"),
            format!("pub fn {fn_opt}(items: &[Option<{ty}>], min_val: {ty}) -> Option<{ty}> {{\n    items.iter().copied().flatten().find(|&v| v > min_val)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_opt}(&[None, Some(2), Some(8), Some(5)], 4), Some(8)); assert_eq!({fn_opt}(&[None, Some(1)], 4), None); }} }}"),
        ));
        seq += 1;

        let fn_res = format!("parse_all_{sfx}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Parse every `&str` in `raw` as `{ty}`, returning `Ok(Vec<{ty}>)` or the first failing index as `Err(usize)`."),
            format!("pub fn {fn_res}(raw: &[&str]) -> Result<Vec<{ty}>, usize>"),
            format!("pub fn {fn_res}(raw: &[&str]) -> Result<Vec<{ty}>, usize> {{\n    let mut out = Vec::with_capacity(raw.len());\n    for (i, s) in raw.iter().enumerate() {{\n        let v = s.trim().parse::<{ty}>().map_err(|_| i)?;\n        out.push(v);\n    }}\n    Ok(out)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_res}(&[\"1\", \" 2 \"]), Ok(vec![1, 2])); assert_eq!({fn_res}(&[\"1\", \"bad\"]), Err(1)); }} }}"),
        ));
        seq += 1;

        let fn_mut = format!("get_two_mut_swap_{sfx}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("If both `i` and `j` are in bounds of `xs: &mut [{ty}]` and `xs[i] > xs[j]`, swap them and return `Some(true)`; if in bounds with no swap return `Some(false)`; if out of bounds return `None`."),
            format!("pub fn {fn_mut}(xs: &mut [{ty}], i: usize, j: usize) -> Option<bool>"),
            format!("pub fn {fn_mut}(xs: &mut [{ty}], i: usize, j: usize) -> Option<bool> {{\n    if i >= xs.len() || j >= xs.len() {{ return None; }}\n    if xs[i] > xs[j] {{ xs.swap(i, j); Some(true) }} else {{ Some(false) }}\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let mut v = [5, 2]; assert_eq!({fn_mut}(&mut v, 0, 1), Some(true)); assert_eq!(v, [2, 5]); assert_eq!({fn_mut}(&mut v, 0, 9), None); }} }}"),
        ));
        seq += 1;
    }

    // 3. Curated Rust 2024 ownership, lifetime, Box/enum, let-else, and Borrow patterns (40 tasks)
    let extras: &[(&str, &str, &str, &str)] = &[
        (
            "Return the longer of two `&str` slices tied to lifetime `'a` (returning `a` on a tie by `char` count).",
            "pub fn longer_str<'a>(a: &'a str, b: &'a str) -> &'a str",
            "pub fn longer_str<'a>(a: &'a str, b: &'a str) -> &'a str {\n    if a.chars().count() >= b.chars().count() { a } else { b }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longer_str(\"rust\", \"go\"), \"rust\"); assert_eq!(longer_str(\"ab\", \"cd\"), \"ab\"); } }",
        ),
        (
            "Trim matching leading and trailing ASCII quotes (`\"` or `'`) from `s` without allocating, returning `s` unchanged if the ends do not match.",
            "pub fn unquote_borrowed<'a>(s: &'a str) -> &'a str",
            "pub fn unquote_borrowed<'a>(s: &'a str) -> &'a str {\n    if let Some(inner) = s.strip_prefix('\"').and_then(|t| t.strip_suffix('\"')) {\n        inner\n    } else if let Some(inner) = s.strip_prefix('\\'').and_then(|t| t.strip_suffix('\\'')) {\n        inner\n    } else {\n        s\n    }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(unquote_borrowed(\"\\\"hi\\\"\"), \"hi\"); assert_eq!(unquote_borrowed(\"'hi'\"), \"hi\"); assert_eq!(unquote_borrowed(\"\\\"hi'\"), \"\\\"hi'\"); } }",
        ),
        (
            "Given `map: &HashMap<String, i64>` and a borrowed `key: &str`, look up `key` without allocating a `String`.",
            "pub fn lookup_str_key(map: &std::collections::HashMap<String, i64>, key: &str) -> Option<i64>",
            "pub fn lookup_str_key(map: &std::collections::HashMap<String, i64>, key: &str) -> Option<i64> {\n    map.get(key).copied()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let m = [(\"k\".to_string(), 7)].into_iter().collect(); assert_eq!(lookup_str_key(&m, \"k\"), Some(7)); assert_eq!(lookup_str_key(&m, \"z\"), None); } }",
        ),
        (
            "Drain all negative numbers from `xs: &mut Vec<i64>` into a returned `Vec<i64>` while keeping non-negative numbers in order.",
            "pub fn extract_negatives(xs: &mut Vec<i64>) -> Vec<i64>",
            "pub fn extract_negatives(xs: &mut Vec<i64>) -> Vec<i64> {\n    let mut neg = Vec::new();\n    let mut keep = Vec::with_capacity(xs.len());\n    for x in xs.drain(..) {\n        if x < 0 { neg.push(x); } else { keep.push(x); }\n    }\n    *xs = keep;\n    neg\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut v = vec![3, -1, 0, -5, 2]; let n = extract_negatives(&mut v); assert_eq!(n, vec![-1, -5]); assert_eq!(v, vec![3, 0, 2]); } }",
        ),
        (
            "Take ownership of the `String` inside `slot: &mut Option<String>` if it is non-empty (leaving `None`), otherwise leave `slot` untouched and return `None`.",
            "pub fn take_if_non_empty(slot: &mut Option<String>) -> Option<String>",
            "pub fn take_if_non_empty(slot: &mut Option<String>) -> Option<String> {\n    if slot.as_deref().is_some_and(|s| !s.is_empty()) {\n        slot.take()\n    } else {\n        None\n    }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut a = Some(String::new()); assert_eq!(take_if_non_empty(&mut a), None); assert!(a.is_some()); let mut b = Some(\"ok\".into()); assert_eq!(take_if_non_empty(&mut b), Some(\"ok\".into())); assert!(b.is_none()); } }",
        ),
        (
            "Return borrowed slices of `xs` split on every occurrence of `sep`, omitting empty sub-slices.",
            "pub fn split_slice_non_empty<'a>(xs: &'a [i64], sep: i64) -> Vec<&'a [i64]>",
            "pub fn split_slice_non_empty<'a>(xs: &'a [i64], sep: i64) -> Vec<&'a [i64]> {\n    xs.split(|&x| x == sep).filter(|s| !s.is_empty()).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(split_slice_non_empty(&[0, 1, 2, 0, 0, 3, 0], 0), vec![&[1, 2][..], &[3][..]]); } }",
        ),
        (
            "Move the element at `idx` to the front of `v: &mut Vec<String>` preserving relative order of other elements; return `false` if `idx >= v.len()`.",
            "pub fn move_to_front(v: &mut Vec<String>, idx: usize) -> bool",
            "pub fn move_to_front(v: &mut Vec<String>, idx: usize) -> bool {\n    if idx >= v.len() { return false; }\n    v[..=idx].rotate_right(1);\n    true\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut v: Vec<String> = vec![\"a\".into(), \"b\".into(), \"c\".into()]; assert!(move_to_front(&mut v, 2)); assert_eq!(v, vec![\"c\", \"a\", \"b\"]); assert!(!move_to_front(&mut v, 9)); } }",
        ),
        (
            "Replace `target: &mut String` with `replacement` and return the previous `String` without cloning.",
            "pub fn swap_string_value(target: &mut String, replacement: String) -> String",
            "pub fn swap_string_value(target: &mut String, replacement: String) -> String {\n    std::mem::replace(target, replacement)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut s = String::from(\"old\"); let prev = swap_string_value(&mut s, \"new\".into()); assert_eq!(prev, \"old\"); assert_eq!(s, \"new\"); } }",
        ),
        (
            "Drain leading elements from `queue: &mut Vec<String>` up to (and excluding) the first element equal to `sentinel`, returning the drained prefix in original order.",
            "pub fn drain_prefix_before(queue: &mut Vec<String>, sentinel: &str) -> Vec<String>",
            "pub fn drain_prefix_before(queue: &mut Vec<String>, sentinel: &str) -> Vec<String> {\n    let pos = queue.iter().position(|s| s == sentinel).unwrap_or(queue.len());\n    queue.drain(..pos).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut q: Vec<String> = vec![\"a\".into(), \"b\".into(), \"STOP\".into(), \"c\".into()]; let pre = drain_prefix_before(&mut q, \"STOP\"); assert_eq!(pre, vec![\"a\", \"b\"]); assert_eq!(q, vec![\"STOP\", \"c\"]); } }",
        ),
        (
            "Return `Cow::Borrowed(s)` if `s` is already lowercase ASCII, or `Cow::Owned(s.to_ascii_lowercase())` otherwise.",
            "pub fn cow_ascii_lower(s: &str) -> std::borrow::Cow<'_, str>",
            "pub fn cow_ascii_lower(s: &str) -> std::borrow::Cow<'_, str> {\n    if s.bytes().any(|b| b.is_ascii_uppercase()) {\n        std::borrow::Cow::Owned(s.to_ascii_lowercase())\n    } else {\n        std::borrow::Cow::Borrowed(s)\n    }\n}",
            "#[cfg(test)] mod tests { use super::*; use std::borrow::Cow; #[test] fn ok() { assert!(matches!(cow_ascii_lower(\"abc\"), Cow::Borrowed(\"abc\"))); assert_eq!(cow_ascii_lower(\"AbC\"), \"abc\"); } }",
        ),
        (
            "Find the substring strictly between the first `start` marker and the first subsequent `end` marker without allocating.",
            "pub fn slice_between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str>",
            "pub fn slice_between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {\n    let (_, after) = s.split_once(start)?;\n    let (mid, _) = after.split_once(end)?;\n    Some(mid)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(slice_between(\"pre[body]post\", \"[\", \"]\"), Some(\"body\")); assert_eq!(slice_between(\"no end[\", \"[\", \"]\"), None); } }",
        ),
        (
            "Split `xs: &mut [i64]` at `mid` using `split_at_mut`, add `delta` to the left half and subtract `delta` from the right half. Return `false` if `mid > xs.len()`.",
            "pub fn shift_halves_in_place(xs: &mut [i64], mid: usize, delta: i64) -> bool",
            "pub fn shift_halves_in_place(xs: &mut [i64], mid: usize, delta: i64) -> bool {\n    if mid > xs.len() { return false; }\n    let (left, right) = xs.split_at_mut(mid);\n    for x in left { *x += delta; }\n    for x in right { *x -= delta; }\n    true\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut v = [10, 10, 10, 10]; assert!(shift_halves_in_place(&mut v, 2, 3)); assert_eq!(v, [13, 13, 7, 7]); assert!(!shift_halves_in_place(&mut v, 9, 1)); } }",
        ),
        (
            "Insert `value` into a sorted `Vec<i64>` maintaining sorted order, only if `value` is not already present. Return `true` if inserted.",
            "pub fn insert_sorted_unique(xs: &mut Vec<i64>, value: i64) -> bool",
            "pub fn insert_sorted_unique(xs: &mut Vec<i64>, value: i64) -> bool {\n    match xs.binary_search(&value) {\n        Ok(_) => false,\n        Err(pos) => { xs.insert(pos, value); true }\n    }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut v = vec![1, 4, 7]; assert!(insert_sorted_unique(&mut v, 4) == false); assert!(insert_sorted_unique(&mut v, 5)); assert_eq!(v, vec![1, 4, 5, 7]); } }",
        ),
        (
            "Collect `Option<T>` values from `xs: Vec<Option<i64>>` into `Option<Vec<i64>>`, returning `None` if any element is `None`.",
            "pub fn sequence_options(xs: Vec<Option<i64>>) -> Option<Vec<i64>>",
            "pub fn sequence_options(xs: Vec<Option<i64>>) -> Option<Vec<i64>> {\n    xs.into_iter().collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(sequence_options(vec![Some(1), Some(2)]), Some(vec![1, 2])); assert_eq!(sequence_options(vec![Some(1), None]), None); } }",
        ),
        (
            "Append `suffix` to every `String` in `items: &mut [String]` in place and return the total new byte length across all items.",
            "pub fn append_suffix_all(items: &mut [String], suffix: &str) -> usize",
            "pub fn append_suffix_all(items: &mut [String], suffix: &str) -> usize {\n    let mut total = 0usize;\n    for s in items.iter_mut() {\n        s.push_str(suffix);\n        total += s.len();\n    }\n    total\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut v = vec![\"a\".into(), \"bc\".into()]; assert_eq!(append_suffix_all(&mut v, \"!\"), 5); assert_eq!(v, vec![\"a!\", \"bc!\"]); } }",
        ),
        (
            "Return the first borrowed `&'a str` from `candidates` that starts with `prefix`, or `None`.",
            "pub fn first_with_prefix<'a>(candidates: &[&'a str], prefix: &str) -> Option<&'a str>",
            "pub fn first_with_prefix<'a>(candidates: &[&'a str], prefix: &str) -> Option<&'a str> {\n    candidates.iter().copied().find(|s| s.starts_with(prefix))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(first_with_prefix(&[\"bar\", \"foo_1\", \"foo_2\"], \"foo_\"), Some(\"foo_1\")); } }",
        ),
        (
            "Pop up to `n` elements from the end of `stack: &mut Vec<i64>` and return them in pop order (LIFO).",
            "pub fn pop_n_lifo(stack: &mut Vec<i64>, n: usize) -> Vec<i64>",
            "pub fn pop_n_lifo(stack: &mut Vec<i64>, n: usize) -> Vec<i64> {\n    let take = n.min(stack.len());\n    let mut out = Vec::with_capacity(take);\n    for _ in 0..take {\n        if let Some(v) = stack.pop() { out.push(v); }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut s = vec![1, 2, 3, 4]; assert_eq!(pop_n_lifo(&mut s, 2), vec![4, 3]); assert_eq!(s, vec![1, 2]); } }",
        ),
        (
            "Return a borrowed slice of `xs` with leading and trailing zeros stripped.",
            "pub fn trim_zero_ends<'a>(xs: &'a [i64]) -> &'a [i64]",
            "pub fn trim_zero_ends<'a>(xs: &'a [i64]) -> &'a [i64] {\n    let start = xs.iter().position(|&x| x != 0).unwrap_or(xs.len());\n    let end = xs.iter().rposition(|&x| x != 0).map_or(start, |i| i + 1);\n    &xs[start..end]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(trim_zero_ends(&[0, 0, 3, 0, 5, 0]), &[3, 0, 5]); assert_eq!(trim_zero_ends(&[0, 0]), &[]); } }",
        ),
        (
            "Given `xs: &mut [i64]`, move all zeros to the end while preserving the relative order of non-zero elements in place.",
            "pub fn move_zeros_end(xs: &mut [i64])",
            "pub fn move_zeros_end(xs: &mut [i64]) {\n    let mut write = 0usize;\n    for read in 0..xs.len() {\n        if xs[read] != 0 { xs.swap(write, read); write += 1; }\n    }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut v = [0, 1, 0, 3, 12]; move_zeros_end(&mut v); assert_eq!(v, [1, 3, 12, 0, 0]); } }",
        ),
        (
            "Transpose a rectangular `Vec<Vec<i64>>` matrix, returning `None` if rows have inconsistent lengths (return `Some(vec![])` if empty).",
            "pub fn transpose_matrix_checked(rows: &[Vec<i64>]) -> Option<Vec<Vec<i64>>>",
            "pub fn transpose_matrix_checked(rows: &[Vec<i64>]) -> Option<Vec<Vec<i64>>> {\n    if rows.is_empty() { return Some(Vec::new()); }\n    let cols = rows[0].len();\n    if rows.iter().any(|r| r.len() != cols) { return None; }\n    let mut out = vec![Vec::with_capacity(rows.len()); cols];\n    for r in rows {\n        for (c, &v) in r.iter().enumerate() { out[c].push(v); }\n    }\n    Some(out)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(transpose_matrix_checked(&[vec![1,2,3], vec![4,5,6]]), Some(vec![vec![1,4], vec![2,5], vec![3,6]])); assert_eq!(transpose_matrix_checked(&[vec![1], vec![2,3]]), None); } }",
        ),
    ];
    for &(prompt, sig, code, tests) in extras {
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            prompt,
            sig,
            code,
            tests,
        ));
        seq += 1;
    }

    // 20 more borrowed-view / Result / slice-mut tasks across window/step sizes
    for step in [2usize, 3, 4, 5] {
        let fn_every = format!("take_every_{step}_borrowed");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Return every `{step}`-th borrowed `&'a str` starting from index `0`."),
            format!("pub fn {fn_every}<'a>(items: &[&'a str]) -> Vec<&'a str>"),
            format!("pub fn {fn_every}<'a>(items: &[&'a str]) -> Vec<&'a str> {{\n    items.iter().step_by({step}).copied().collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v = [\"a\",\"b\",\"c\",\"d\",\"e\",\"f\"]; assert_eq!({fn_every}(&v)[0], \"a\"); assert_eq!({fn_every}(&v).len(), (v.len() + {step} - 1) / {step}); }} }}"),
        ));
        seq += 1;

        let fn_scale = format!("scale_by_{step}_checked_mut");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Multiply every element of `xs: &mut [i64]` by `{step}` using checked arithmetic; if any overflows, leave `xs` unmodified and return `false`."),
            format!("pub fn {fn_scale}(xs: &mut [i64]) -> bool"),
            format!("pub fn {fn_scale}(xs: &mut [i64]) -> bool {{\n    if xs.iter().any(|x| x.checked_mul({step}).is_none()) {{ return false; }}\n    for x in xs.iter_mut() {{ *x *= {step}; }}\n    true\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let mut a = [1, 2]; assert!({fn_scale}(&mut a)); assert_eq!(a, [{step}, 2 * {step}]); let mut b = [1, i64::MAX]; assert!(!{fn_scale}(&mut b)); assert_eq!(b, [1, i64::MAX]); }} }}"),
        ));
        seq += 1;

        let fn_chk = format!("exact_chunks_sum_{step}");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Sum each full length-`{step}` chunk of `xs: &[i64]` and return `(chunk_sums, remainder_slice)`."),
            format!("pub fn {fn_chk}<'a>(xs: &'a [i64]) -> (Vec<i64>, &'a [i64])"),
            format!("pub fn {fn_chk}<'a>(xs: &'a [i64]) -> (Vec<i64>, &'a [i64]) {{\n    let chunks = xs.chunks_exact({step});\n    let rem = chunks.remainder();\n    let sums = chunks.map(|c| c.iter().copied().sum()).collect();\n    (sums, rem)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v = vec![1i64; {step} + 1]; let (s, r) = {fn_chk}(&v); assert_eq!(s, vec![{step} as i64]); assert_eq!(r, &[1]); }} }}"),
        ));
        seq += 1;

        let fn_take = format!("take_first_{step}_ok");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Return the first `{step}` elements of `xs: &'a [i64]` as `Result<&'a [i64; {step}], usize>` (returning `Err(xs.len())` if fewer than `{step}` elements exist)."),
            format!("pub fn {fn_take}<'a>(xs: &'a [i64]) -> Result<&'a [i64; {step}], usize>"),
            format!("pub fn {fn_take}<'a>(xs: &'a [i64]) -> Result<&'a [i64; {step}], usize> {{\n    xs.get(..{step}).and_then(|s| s.try_into().ok()).ok_or(xs.len())\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_take}(&[1]), Err(1)); let v = vec![7i64; {step}]; assert_eq!({fn_take}(&v).unwrap().len(), {step}); }} }}"),
        ));
        seq += 1;

        let fn_win = format!("split_last_{step}_borrowed");
        out.push(cand(
            format!("rv113_own_{seq:03}"),
            "v113_ownership_lifetimes",
            format!("Split `xs: &'a [i64]` into `(init, tail)` where `tail` has length `{step}`, or return `None` if `xs.len() < {step}`."),
            format!("pub fn {fn_win}<'a>(xs: &'a [i64]) -> Option<(&'a [i64], &'a [i64])>"),
            format!("pub fn {fn_win}<'a>(xs: &'a [i64]) -> Option<(&'a [i64], &'a [i64])> {{\n    if xs.len() < {step} {{ return None; }}\n    Some(xs.split_at(xs.len() - {step}))\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_win}(&[1]), None); let v: Vec<i64> = (0..({step} as i64 + 1)).collect(); let (a, b) = {fn_win}(&v).unwrap(); assert_eq!(a.len(), 1); assert_eq!(b.len(), {step}); }} }}"),
        ));
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
