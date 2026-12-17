use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. Sliding window aggregates across sizes (20 tasks)
    for k in [2usize, 3, 4, 5, 6] {
        let fn_sum = format!("max_window_sum_k{k}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            format!("Return the maximum sum of any contiguous window of length `{k}` in `xs: &[i64]`, or `None` if `xs.len() < {k}`."),
            format!("pub fn {fn_sum}(xs: &[i64]) -> Option<i64>"),
            format!("pub fn {fn_sum}(xs: &[i64]) -> Option<i64> {{\n    if xs.len() < {k} {{ return None; }}\n    let mut win: i64 = xs[..{k}].iter().copied().sum();\n    let mut best = win;\n    for i in {k}..xs.len() {{\n        win += xs[i] - xs[i - {k}];\n        if win > best {{ best = win; }}\n    }}\n    Some(best)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_sum}(&[1]), None); let v = vec![1i64; {k} + 2]; assert_eq!({fn_sum}(&v), Some({k} as i64)); }} }}"),
        ));
        seq += 1;

        let fn_min = format!("min_window_sum_k{k}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            format!("Return the minimum sum of any contiguous window of length `{k}` in `xs: &[i64]`, or `None` if `xs.len() < {k}`."),
            format!("pub fn {fn_min}(xs: &[i64]) -> Option<i64>"),
            format!("pub fn {fn_min}(xs: &[i64]) -> Option<i64> {{\n    if xs.len() < {k} {{ return None; }}\n    let mut win: i64 = xs[..{k}].iter().copied().sum();\n    let mut best = win;\n    for i in {k}..xs.len() {{\n        win += xs[i] - xs[i - {k}];\n        if win < best {{ best = win; }}\n    }}\n    Some(best)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_min}(&[1]), None); let mut v = vec![5i64; {k} + 2]; v[0] = -1; assert_eq!({fn_min}(&v), Some(5 * ({k} as i64 - 1) - 1)); }} }}"),
        ));
        seq += 1;

        let fn_avg = format!("window_floor_avgs_k{k}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            format!("Return a `Vec<i64>` containing the Euclidean floor average (`sum.div_euclid({k})`) of every contiguous length-`{k}` window in `xs`."),
            format!("pub fn {fn_avg}(xs: &[i64]) -> Vec<i64>"),
            format!("pub fn {fn_avg}(xs: &[i64]) -> Vec<i64> {{\n    if xs.len() < {k} {{ return Vec::new(); }}\n    let mut out = Vec::with_capacity(xs.len() - {k} + 1);\n    let mut win: i64 = xs[..{k}].iter().copied().sum();\n    out.push(win.div_euclid({k}));\n    for i in {k}..xs.len() {{\n        win += xs[i] - xs[i - {k}];\n        out.push(win.div_euclid({k}));\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert!( {fn_avg}(&[]).is_empty() ); let v = vec![{k} as i64; {k} + 1]; assert_eq!({fn_avg}(&v), vec![{k} as i64, {k} as i64]); }} }}"),
        ));
        seq += 1;

        let fn_inc = format!("count_strict_inc_windows_k{k}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            format!("Count how many contiguous length-`{k}` windows in `xs: &[i64]` are strictly increasing."),
            format!("pub fn {fn_inc}(xs: &[i64]) -> usize"),
            format!("pub fn {fn_inc}(xs: &[i64]) -> usize {{\n    xs.windows({k}).filter(|w| w.windows(2).all(|p| p[0] < p[1])).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v: Vec<i64> = (0..({k} as i64 + 2)).collect(); assert_eq!({fn_inc}(&v), 3); assert_eq!({fn_inc}(&[5, 4, 3, 2, 1, 0]), 0); }} }}"),
        ));
        seq += 1;
    }

    // 2. Prefix/suffix, monotonic & two-pointer queries across integer types (24 tasks)
    for (ty, sfx) in [
        ("i32", "i32"),
        ("i64", "i64"),
        ("u32", "u32"),
        ("u64", "u64"),
    ] {
        let fn_pre = format!("prefix_max_{sfx}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            format!("Return a `Vec<{ty}>` where index `i` holds the maximum of `xs[..=i]`."),
            format!("pub fn {fn_pre}(xs: &[{ty}]) -> Vec<{ty}>"),
            format!("pub fn {fn_pre}(xs: &[{ty}]) -> Vec<{ty}> {{\n    let mut out = Vec::with_capacity(xs.len());\n    let mut cur = None;\n    for &x in xs {{\n        let m = match cur {{ Some(c) if c >= x => c, _ => x }};\n        cur = Some(m);\n        out.push(m);\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_pre}(&[3, 1, 4, 2, 5]), vec![3, 3, 4, 4, 5]); assert!({fn_pre}(&[]).is_empty()); }} }}"),
        ));
        seq += 1;

        let fn_suf = format!("suffix_min_{sfx}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            format!("Return a `Vec<{ty}>` where index `i` holds the minimum of `xs[i..]`."),
            format!("pub fn {fn_suf}(xs: &[{ty}]) -> Vec<{ty}>"),
            format!("pub fn {fn_suf}(xs: &[{ty}]) -> Vec<{ty}> {{\n    if xs.is_empty() {{ return Vec::new(); }}\n    let mut out = vec![xs[xs.len() - 1]; xs.len()];\n    for i in (0..xs.len() - 1).rev() {{\n        out[i] = xs[i].min(out[i + 1]);\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_suf}(&[5, 2, 4, 1, 3]), vec![1, 1, 1, 1, 3]); assert!({fn_suf}(&[]).is_empty()); }} }}"),
        ));
        seq += 1;

        let fn_plat = format!("longest_equal_run_{sfx}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            format!("Return the length of the longest contiguous run of equal `{ty}` values in `xs` (`0` if empty)."),
            format!("pub fn {fn_plat}(xs: &[{ty}]) -> usize"),
            format!("pub fn {fn_plat}(xs: &[{ty}]) -> usize {{\n    let mut best = 0usize;\n    let mut cur = 0usize;\n    let mut prev: Option<{ty}> = None;\n    for &x in xs {{\n        if prev == Some(x) {{ cur += 1; }} else {{ cur = 1; prev = Some(x); }}\n        if cur > best {{ best = cur; }}\n    }}\n    best\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_plat}(&[]), 0); assert_eq!({fn_plat}(&[1, 2, 2, 2, 3, 3]), 3); }} }}"),
        ));
        seq += 1;

        let fn_dedup = format!("dedup_consecutive_{sfx}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            format!("Return a new `Vec<{ty}>` with consecutive duplicate elements collapsed to a single element."),
            format!("pub fn {fn_dedup}(xs: &[{ty}]) -> Vec<{ty}>"),
            format!("pub fn {fn_dedup}(xs: &[{ty}]) -> Vec<{ty}> {{\n    let mut out = Vec::new();\n    for &x in xs {{\n        if out.last() != Some(&x) {{ out.push(x); }}\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_dedup}(&[1, 1, 2, 2, 2, 1, 3]), vec![1, 2, 1, 3]); assert!({fn_dedup}(&[]).is_empty()); }} }}"),
        ));
        seq += 1;

        let fn_nge = format!("next_greater_indices_{sfx}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            "For each index `i`, return `Some(j)` where `j > i` is the smallest index with `xs[j] > xs[i]`, or `None` if no greater element exists to the right.".to_string(),
            format!("pub fn {fn_nge}(xs: &[{ty}]) -> Vec<Option<usize>>"),
            format!("pub fn {fn_nge}(xs: &[{ty}]) -> Vec<Option<usize>> {{\n    let mut res = vec![None; xs.len()];\n    let mut stack: Vec<usize> = Vec::new();\n    for (i, &v) in xs.iter().enumerate() {{\n        while let Some(&top) = stack.last() {{\n            if xs[top] < v {{\n                res[top] = Some(i);\n                stack.pop();\n            }} else {{\n                break;\n            }}\n        }}\n        stack.push(i);\n    }}\n    res\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_nge}(&[2, 1, 3, 2]), vec![Some(2), Some(2), None, None]); }} }}"),
        ));
        seq += 1;

        let fn_pge = format!("prev_smaller_indices_{sfx}");
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            "For each index `i`, return `Some(j)` where `j < i` is the largest index with `xs[j] < xs[i]`, or `None` if no smaller element exists to the left.".to_string(),
            format!("pub fn {fn_pge}(xs: &[{ty}]) -> Vec<Option<usize>>"),
            format!("pub fn {fn_pge}(xs: &[{ty}]) -> Vec<Option<usize>> {{\n    let mut res = vec![None; xs.len()];\n    let mut stack: Vec<usize> = Vec::new();\n    for (i, &v) in xs.iter().enumerate() {{\n        while let Some(&top) = stack.last() {{\n            if xs[top] >= v {{ stack.pop(); }} else {{ break; }}\n        }}\n        res[i] = stack.last().copied();\n        stack.push(i);\n    }}\n    res\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_pge}(&[3, 1, 4, 2]), vec![None, None, Some(1), Some(1)]); }} }}"),
        ));
        seq += 1;
    }

    // 3. Hand-crafted diverse slice/window/two-pointer/binary-search tasks (36 tasks)
    let extras: &[(&str, &str, &str, &str)] = &[
        (
            "Return the length of the shortest contiguous subarray of positive `u64` integers whose sum is `>= target`, or `None` if no such subarray exists.",
            "pub fn shortest_subarray_at_least(xs: &[u64], target: u64) -> Option<usize>",
            "pub fn shortest_subarray_at_least(xs: &[u64], target: u64) -> Option<usize> {\n    if target == 0 { return if xs.is_empty() { None } else { Some(1) }; }\n    let mut left = 0usize;\n    let mut sum = 0u128;\n    let mut best: Option<usize> = None;\n    for right in 0..xs.len() {\n        sum += xs[right] as u128;\n        while sum >= target as u128 && left <= right {\n            let len = right - left + 1;\n            best = Some(best.map_or(len, |b| b.min(len)));\n            sum -= xs[left] as u128;\n            left += 1;\n        }\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(shortest_subarray_at_least(&[2, 3, 1, 2, 4, 3], 7), Some(2)); assert_eq!(shortest_subarray_at_least(&[1, 1], 10), None); } }",
        ),
        (
            "Count the number of contiguous subarrays of `xs: &[i64]` whose sum equals `target` using a prefix-sum `HashMap`.",
            "pub fn count_subarrays_with_sum(xs: &[i64], target: i64) -> usize",
            "pub fn count_subarrays_with_sum(xs: &[i64], target: i64) -> usize {\n    use std::collections::HashMap;\n    let mut counts: HashMap<i128, usize> = HashMap::new();\n    counts.insert(0, 1);\n    let mut prefix: i128 = 0;\n    let mut total = 0usize;\n    for &x in xs {\n        prefix += x as i128;\n        if let Some(&c) = counts.get(&(prefix - target as i128)) {\n            total += c;\n        }\n        *counts.entry(prefix).or_insert(0) += 1;\n    }\n    total\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_subarrays_with_sum(&[1, 1, 1], 2), 2); assert_eq!(count_subarrays_with_sum(&[1, -1, 1, -1], 0), 4); } }",
        ),
        (
            "Return the maximum sum of a non-empty contiguous subarray of `xs: &[i64]` (Kadane's algorithm), or `None` if `xs` is empty.",
            "pub fn kadane_max_subarray(xs: &[i64]) -> Option<i64>",
            "pub fn kadane_max_subarray(xs: &[i64]) -> Option<i64> {\n    let (&first, rest) = xs.split_first()?;\n    let mut cur = first;\n    let mut best = first;\n    for &x in rest {\n        cur = x.max(cur.saturating_add(x));\n        best = best.max(cur);\n    }\n    Some(best)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(kadane_max_subarray(&[]), None); assert_eq!(kadane_max_subarray(&[-2, 1, -3, 4, -1, 2, 1, -5, 4]), Some(6)); assert_eq!(kadane_max_subarray(&[-5, -2, -9]), Some(-2)); } }",
        ),
        (
            "Return the maximum product of any non-empty contiguous subarray of `xs: &[i64]`, or `None` if empty.",
            "pub fn max_product_subarray(xs: &[i64]) -> Option<i64>",
            "pub fn max_product_subarray(xs: &[i64]) -> Option<i64> {\n    let (&first, rest) = xs.split_first()?;\n    let mut hi = first;\n    let mut lo = first;\n    let mut best = first;\n    for &x in rest {\n        let a = hi.saturating_mul(x);\n        let b = lo.saturating_mul(x);\n        hi = x.max(a).max(b);\n        lo = x.min(a).min(b);\n        best = best.max(hi);\n    }\n    Some(best)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(max_product_subarray(&[2, 3, -2, 4]), Some(6)); assert_eq!(max_product_subarray(&[-2, 3, -4]), Some(24)); } }",
        ),
        (
            "Return the index of the first equilibrium pivot `i` where `sum(xs[..i]) == sum(xs[i+1..])`, or `None` if none exists.",
            "pub fn equilibrium_index(xs: &[i64]) -> Option<usize>",
            "pub fn equilibrium_index(xs: &[i64]) -> Option<usize> {\n    let total: i128 = xs.iter().map(|&x| x as i128).sum();\n    let mut left: i128 = 0;\n    for (i, &x) in xs.iter().enumerate() {\n        let right = total - left - x as i128;\n        if left == right { return Some(i); }\n        left += x as i128;\n    }\n    None\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(equilibrium_index(&[1, 7, 3, 6, 5, 6]), Some(3)); assert_eq!(equilibrium_index(&[1, 2, 3]), None); } }",
        ),
        (
            "Return the total trapped rainwater volume above elevation bars `heights: &[u64]` in `O(n)` time and `O(1)` extra space.",
            "pub fn trap_rainwater_u64(heights: &[u64]) -> u64",
            "pub fn trap_rainwater_u64(heights: &[u64]) -> u64 {\n    if heights.len() < 3 { return 0; }\n    let (mut l, mut r) = (0usize, heights.len() - 1);\n    let (mut lmax, mut rmax) = (0u64, 0u64);\n    let mut water = 0u64;\n    while l < r {\n        if heights[l] <= heights[r] {\n            lmax = lmax.max(heights[l]);\n            water += lmax - heights[l];\n            l += 1;\n        } else {\n            rmax = rmax.max(heights[r]);\n            water += rmax - heights[r];\n            r -= 1;\n        }\n    }\n    water\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(trap_rainwater_u64(&[0,1,0,2,1,0,1,3,2,1,2,1]), 6); assert_eq!(trap_rainwater_u64(&[4,2,0,3,2,5]), 9); } }",
        ),
        (
            "Return the maximum area formed by two vertical lines at indices `i < j` with heights `heights[i]` and `heights[j]`.",
            "pub fn max_container_area(heights: &[u64]) -> u64",
            "pub fn max_container_area(heights: &[u64]) -> u64 {\n    if heights.len() < 2 { return 0; }\n    let (mut l, mut r) = (0usize, heights.len() - 1);\n    let mut best = 0u64;\n    while l < r {\n        let area = heights[l].min(heights[r]) * (r - l) as u64;\n        best = best.max(area);\n        if heights[l] < heights[r] { l += 1; } else { r -= 1; }\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(max_container_area(&[1,8,6,2,5,4,8,3,7]), 49); assert_eq!(max_container_area(&[5]), 0); } }",
        ),
        (
            "Return the largest rectangle area in a histogram of bar heights `heights: &[u64]` using a monotonic stack.",
            "pub fn largest_histogram_rect(heights: &[u64]) -> u64",
            "pub fn largest_histogram_rect(heights: &[u64]) -> u64 {\n    let mut stack: Vec<usize> = Vec::new();\n    let mut best = 0u64;\n    for i in 0..=heights.len() {\n        let h = if i == heights.len() { 0 } else { heights[i] };\n        while let Some(&top) = stack.last() {\n            if heights[top] > h {\n                stack.pop();\n                let width = match stack.last() { Some(&prev) => (i - prev - 1) as u64, None => i as u64 };\n                best = best.max(heights[top] * width);\n            } else {\n                break;\n            }\n        }\n        stack.push(i);\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(largest_histogram_rect(&[2,1,5,6,2,3]), 10); assert_eq!(largest_histogram_rect(&[2,4]), 4); } }",
        ),
        (
            "Find two distinct indices `(i, j)` with `i < j` in sorted slice `xs: &[i64]` such that `xs[i] + xs[j] == target`, or `None`.",
            "pub fn two_sum_sorted(xs: &[i64], target: i64) -> Option<(usize, usize)>",
            "pub fn two_sum_sorted(xs: &[i64], target: i64) -> Option<(usize, usize)> {\n    if xs.len() < 2 { return None; }\n    let (mut l, mut r) = (0usize, xs.len() - 1);\n    while l < r {\n        let s = xs[l] as i128 + xs[r] as i128;\n        if s == target as i128 { return Some((l, r)); }\n        if s < target as i128 { l += 1; } else { r -= 1; }\n    }\n    None\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(two_sum_sorted(&[1, 3, 4, 7, 11], 11), Some((2, 3))); assert_eq!(two_sum_sorted(&[1, 2], 9), None); } }",
        ),
        (
            "Count unique pairs `(i, j)` (`i < j`) in sorted slice `xs: &[i64]` whose sum is `<= limit`.",
            "pub fn count_pairs_sum_le(xs: &[i64], limit: i64) -> usize",
            "pub fn count_pairs_sum_le(xs: &[i64], limit: i64) -> usize {\n    if xs.len() < 2 { return 0; }\n    let (mut l, mut r) = (0usize, xs.len() - 1);\n    let mut count = 0usize;\n    while l < r {\n        if (xs[l] as i128) + (xs[r] as i128) <= limit as i128 {\n            count += r - l;\n            l += 1;\n        } else {\n            r -= 1;\n        }\n    }\n    count\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_pairs_sum_le(&[1, 2, 3, 5], 5), 3); assert_eq!(count_pairs_sum_le(&[5, 6], 5), 0); } }",
        ),
        (
            "Find the index of `target` in a rotated strictly-increasing slice `xs: &[i64]`, or `None` if absent.",
            "pub fn search_rotated_unique(xs: &[i64], target: i64) -> Option<usize>",
            "pub fn search_rotated_unique(xs: &[i64], target: i64) -> Option<usize> {\n    let (mut lo, mut hi) = (0usize, xs.len());\n    while lo < hi {\n        let mid = lo + (hi - lo) / 2;\n        if xs[mid] == target { return Some(mid); }\n        if xs[lo] <= xs[mid] {\n            if xs[lo] <= target && target < xs[mid] { hi = mid; } else { lo = mid + 1; }\n        } else if xs[mid] < target && target <= xs[hi - 1] {\n            lo = mid + 1;\n        } else {\n            hi = mid;\n        }\n    }\n    None\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(search_rotated_unique(&[4,5,6,7,0,1,2], 0), Some(4)); assert_eq!(search_rotated_unique(&[4,5,6,7,0,1,2], 3), None); } }",
        ),
        (
            "Find the minimum element in a non-empty rotated strictly-increasing slice `xs: &[i64]`, or `None` if empty.",
            "pub fn min_in_rotated_sorted(xs: &[i64]) -> Option<i64>",
            "pub fn min_in_rotated_sorted(xs: &[i64]) -> Option<i64> {\n    if xs.is_empty() { return None; }\n    let (mut lo, mut hi) = (0usize, xs.len() - 1);\n    while lo < hi {\n        let mid = lo + (hi - lo) / 2;\n        if xs[mid] > xs[hi] { lo = mid + 1; } else { hi = mid; }\n    }\n    Some(xs[lo])\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_in_rotated_sorted(&[4,5,6,1,2,3]), Some(1)); assert_eq!(min_in_rotated_sorted(&[]), None); } }",
        ),
        (
            "Find any peak index `i` in `xs: &[i64]` where `xs[i]` is strictly greater than its immediate neighbors (treating out-of-bounds as `-inf`), or `None` if empty.",
            "pub fn find_peak_index(xs: &[i64]) -> Option<usize>",
            "pub fn find_peak_index(xs: &[i64]) -> Option<usize> {\n    if xs.is_empty() { return None; }\n    let (mut lo, mut hi) = (0usize, xs.len() - 1);\n    while lo < hi {\n        let mid = lo + (hi - lo) / 2;\n        if xs[mid] < xs[mid + 1] { lo = mid + 1; } else { hi = mid; }\n    }\n    Some(lo)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let p = find_peak_index(&[1,2,3,1]).unwrap(); assert_eq!(p, 2); assert_eq!(find_peak_index(&[]), None); } }",
        ),
        (
            "Return the majority element appearing strictly more than `xs.len() / 2` times using Boyer-Moore voting plus a verification pass, or `None`.",
            "pub fn majority_element_verified(xs: &[i64]) -> Option<i64>",
            "pub fn majority_element_verified(xs: &[i64]) -> Option<i64> {\n    let mut cand = 0i64;\n    let mut count = 0usize;\n    for &x in xs {\n        if count == 0 { cand = x; count = 1; } else if x == cand { count += 1; } else { count -= 1; }\n    }\n    let actual = xs.iter().filter(|&&x| x == cand).count();\n    (actual * 2 > xs.len()).then_some(cand)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(majority_element_verified(&[2,2,1,1,1,2,2]), Some(2)); assert_eq!(majority_element_verified(&[1,2,3]), None); } }",
        ),
        (
            "Merge two ascending slices `a` and `b` into a single ascending `Vec<i64>` without calling `sort`.",
            "pub fn merge_sorted_slices(a: &[i64], b: &[i64]) -> Vec<i64>",
            "pub fn merge_sorted_slices(a: &[i64], b: &[i64]) -> Vec<i64> {\n    let mut out = Vec::with_capacity(a.len() + b.len());\n    let (mut i, mut j) = (0, 0);\n    while i < a.len() && j < b.len() {\n        if a[i] <= b[j] { out.push(a[i]); i += 1; } else { out.push(b[j]); j += 1; }\n    }\n    out.extend_from_slice(&a[i..]);\n    out.extend_from_slice(&b[j..]);\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(merge_sorted_slices(&[1, 4, 7], &[2, 3, 7, 9]), vec![1, 2, 3, 4, 7, 7, 9]); } }",
        ),
        (
            "Return the sorted intersection (unique elements) of two ascending slices `a` and `b` in `O(a.len() + b.len())` time.",
            "pub fn sorted_unique_intersection(a: &[i64], b: &[i64]) -> Vec<i64>",
            "pub fn sorted_unique_intersection(a: &[i64], b: &[i64]) -> Vec<i64> {\n    let mut out = Vec::new();\n    let (mut i, mut j) = (0, 0);\n    while i < a.len() && j < b.len() {\n        match a[i].cmp(&b[j]) {\n            std::cmp::Ordering::Less => i += 1,\n            std::cmp::Ordering::Greater => j += 1,\n            std::cmp::Ordering::Equal => {\n                if out.last() != Some(&a[i]) { out.push(a[i]); }\n                i += 1; j += 1;\n            }\n        }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(sorted_unique_intersection(&[1,2,2,4,5], &[2,2,3,5,6]), vec![2, 5]); } }",
        ),
        (
            "Return the sorted symmetric difference (unique elements present in exactly one of `a` or `b`) of two ascending slices.",
            "pub fn sorted_symmetric_diff(a: &[i64], b: &[i64]) -> Vec<i64>",
            "pub fn sorted_symmetric_diff(a: &[i64], b: &[i64]) -> Vec<i64> {\n    let mut out = Vec::new();\n    let push_uniq = |out: &mut Vec<i64>, v: i64| { if out.last() != Some(&v) { out.push(v); } };\n    let (mut i, mut j) = (0, 0);\n    while i < a.len() && j < b.len() {\n        match a[i].cmp(&b[j]) {\n            std::cmp::Ordering::Less => { push_uniq(&mut out, a[i]); i += 1; }\n            std::cmp::Ordering::Greater => { push_uniq(&mut out, b[j]); j += 1; }\n            std::cmp::Ordering::Equal => {\n                let v = a[i];\n                while i < a.len() && a[i] == v { i += 1; }\n                while j < b.len() && b[j] == v { j += 1; }\n            }\n        }\n    }\n    while i < a.len() { push_uniq(&mut out, a[i]); i += 1; }\n    while j < b.len() { push_uniq(&mut out, b[j]); j += 1; }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(sorted_symmetric_diff(&[1,2,4], &[2,3,4,5]), vec![1,3,5]); } }",
        ),
        (
            "Partition `xs` in-place so all elements `< pivot` come first, then `== pivot`, then `> pivot` (Dutch National Flag), returning `(eq_start, gt_start)`.",
            "pub fn three_way_partition(xs: &mut [i64], pivot: i64) -> (usize, usize)",
            "pub fn three_way_partition(xs: &mut [i64], pivot: i64) -> (usize, usize) {\n    let (mut lt, mut i, mut gt) = (0usize, 0usize, xs.len());\n    while i < gt {\n        if xs[i] < pivot {\n            xs.swap(lt, i); lt += 1; i += 1;\n        } else if xs[i] > pivot {\n            gt -= 1; xs.swap(i, gt);\n        } else {\n            i += 1;\n        }\n    }\n    (lt, gt)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let mut v = vec![3,1,2,3,0,2,4]; let (a, b) = three_way_partition(&mut v, 2); assert!(v[..a].iter().all(|&x| x < 2)); assert!(v[a..b].iter().all(|&x| x == 2)); assert!(v[b..].iter().all(|&x| x > 2)); } }",
        ),
        (
            "Rotate `xs` right by `k` positions (modulo `xs.len()`) and return the rotated `Vec<i64>`.",
            "pub fn rotate_right_vec(xs: &[i64], k: usize) -> Vec<i64>",
            "pub fn rotate_right_vec(xs: &[i64], k: usize) -> Vec<i64> {\n    if xs.is_empty() { return Vec::new(); }\n    let r = k % xs.len();\n    let mut out = xs.to_vec();\n    out.rotate_right(r);\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(rotate_right_vec(&[1,2,3,4,5], 2), vec![4,5,1,2,3]); assert!(rotate_right_vec(&[], 3).is_empty()); } }",
        ),
        (
            "Compute the product of all elements except self for each position in `xs: &[i64]` without using division.",
            "pub fn product_except_self(xs: &[i64]) -> Vec<i64>",
            "pub fn product_except_self(xs: &[i64]) -> Vec<i64> {\n    let n = xs.len();\n    let mut out = vec![1i64; n];\n    let mut pre = 1i64;\n    for i in 0..n { out[i] = pre; pre *= xs[i]; }\n    let mut suf = 1i64;\n    for i in (0..n).rev() { out[i] *= suf; suf *= xs[i]; }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(product_except_self(&[1,2,3,4]), vec![24,12,8,6]); assert_eq!(product_except_self(&[2,0,4]), vec![0,8,0]); } }",
        ),
        (
            "Return the length of the longest contiguous subarray containing at most `k` zeros in a binary slice `bits: &[u8]`.",
            "pub fn longest_ones_with_k_flips(bits: &[u8], k: usize) -> usize",
            "pub fn longest_ones_with_k_flips(bits: &[u8], k: usize) -> usize {\n    let mut left = 0usize;\n    let mut zeros = 0usize;\n    let mut best = 0usize;\n    for (right, &b) in bits.iter().enumerate() {\n        if b == 0 { zeros += 1; }\n        while zeros > k {\n            if bits[left] == 0 { zeros -= 1; }\n            left += 1;\n        }\n        best = best.max(right + 1 - left);\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longest_ones_with_k_flips(&[1,1,0,0,1,1,1,0,1], 1), 5); assert_eq!(longest_ones_with_k_flips(&[0,0], 0), 0); } }",
        ),
        (
            "Return the length of the longest contiguous subarray where `max - min <= limit` using two monotonic deques.",
            "pub fn longest_bounded_diff_subarray(xs: &[i64], limit: i64) -> usize",
            "pub fn longest_bounded_diff_subarray(xs: &[i64], limit: i64) -> usize {\n    use std::collections::VecDeque;\n    let mut max_q: VecDeque<usize> = VecDeque::new();\n    let mut min_q: VecDeque<usize> = VecDeque::new();\n    let mut left = 0usize;\n    let mut best = 0usize;\n    for (r, &v) in xs.iter().enumerate() {\n        while let Some(&i) = max_q.back() { if xs[i] <= v { max_q.pop_back(); } else { break; } }\n        max_q.push_back(r);\n        while let Some(&i) = min_q.back() { if xs[i] >= v { min_q.pop_back(); } else { break; } }\n        min_q.push_back(r);\n        while xs[*max_q.front().unwrap()] - xs[*min_q.front().unwrap()] > limit {\n            left += 1;\n            if *max_q.front().unwrap() < left { max_q.pop_front(); }\n            if *min_q.front().unwrap() < left { min_q.pop_front(); }\n        }\n        best = best.max(r - left + 1);\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longest_bounded_diff_subarray(&[8,2,4,7], 4), 2); assert_eq!(longest_bounded_diff_subarray(&[10,1,2,4,7,2], 5), 4); } }",
        ),
        (
            "Count inversions `(i, j)` (`i < j` and `xs[i] > xs[j]`) in `xs: &[i64]` using merge sort in `O(n log n)` time.",
            "pub fn count_inversions_u64(xs: &[i64]) -> u64",
            "pub fn count_inversions_u64(xs: &[i64]) -> u64 {\n    fn sort_count(a: &mut [i64], buf: &mut [i64]) -> u64 {\n        let n = a.len();\n        if n <= 1 { return 0; }\n        let mid = n / 2;\n        let mut inv = sort_count(&mut a[..mid], &mut buf[..mid]) + sort_count(&mut a[mid..], &mut buf[mid..]);\n        let (mut i, mut j, mut k) = (0, mid, 0);\n        while i < mid && j < n {\n            if a[i] <= a[j] { buf[k] = a[i]; i += 1; } else { buf[k] = a[j]; j += 1; inv += (mid - i) as u64; }\n            k += 1;\n        }\n        while i < mid { buf[k] = a[i]; i += 1; k += 1; }\n        while j < n { buf[k] = a[j]; j += 1; k += 1; }\n        a.copy_from_slice(&buf[..n]);\n        inv\n    }\n    let mut a = xs.to_vec();\n    let mut buf = vec![0; a.len()];\n    sort_count(&mut a, &mut buf)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_inversions_u64(&[2, 4, 1, 3, 5]), 3); assert_eq!(count_inversions_u64(&[1, 2, 3]), 0); } }",
        ),
        (
            "Return the smallest missing positive integer (`>= 1`) from `xs: &[i64]`.",
            "pub fn first_missing_positive(xs: &[i64]) -> i64",
            "pub fn first_missing_positive(xs: &[i64]) -> i64 {\n    let n = xs.len();\n    let mut seen = vec![false; n + 1];\n    for &x in xs {\n        if x >= 1 && (x as usize) <= n { seen[x as usize] = true; }\n    }\n    for i in 1..=n {\n        if !seen[i] { return i as i64; }\n    }\n    (n + 1) as i64\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(first_missing_positive(&[3,4,-1,1]), 2); assert_eq!(first_missing_positive(&[1,2,3]), 4); } }",
        ),
        (
            "Return the length of the longest strictly alternating-sign contiguous subarray (`a * b < 0`) in `xs: &[i64]`, ignoring zeros.",
            "pub fn longest_alternating_sign(xs: &[i64]) -> usize",
            "pub fn longest_alternating_sign(xs: &[i64]) -> usize {\n    let mut best = 0usize;\n    let mut cur = 0usize;\n    let mut prev_sign = 0i8;\n    for &x in xs {\n        let s = if x > 0 { 1 } else if x < 0 { -1 } else { 0 };\n        if s == 0 {\n            cur = 0; prev_sign = 0;\n        } else if s == -prev_sign {\n            cur += 1; prev_sign = s;\n        } else {\n            cur = 1; prev_sign = s;\n        }\n        best = best.max(cur);\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longest_alternating_sign(&[1,-2,3,-4,-5,6,-7]), 4); assert_eq!(longest_alternating_sign(&[0, 0]), 0); } }",
        ),
        (
            "Return the minimum number of elements to remove from `xs` so that no two adjacent elements have the same parity.",
            "pub fn min_removals_alternating_parity(xs: &[i64]) -> usize",
            "pub fn min_removals_alternating_parity(xs: &[i64]) -> usize {\n    if xs.is_empty() { return 0; }\n    let mut kept = 1usize;\n    let mut last_odd = xs[0].rem_euclid(2) == 1;\n    for &x in &xs[1..] {\n        let odd = x.rem_euclid(2) == 1;\n        if odd != last_odd { kept += 1; last_odd = odd; }\n    }\n    xs.len() - kept\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_removals_alternating_parity(&[1, 3, 2, 4, 5]), 2); assert_eq!(min_removals_alternating_parity(&[]), 0); } }",
        ),
        (
            "Return the maximum difference `xs[j] - xs[i]` with `i < j`, or `None` if `xs.len() < 2`.",
            "pub fn max_ordered_diff(xs: &[i64]) -> Option<i64>",
            "pub fn max_ordered_diff(xs: &[i64]) -> Option<i64> {\n    if xs.len() < 2 { return None; }\n    let mut min_so_far = xs[0];\n    let mut best = xs[1] - xs[0];\n    for &x in &xs[1..] {\n        best = best.max(x - min_so_far);\n        min_so_far = min_so_far.min(x);\n    }\n    Some(best)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(max_ordered_diff(&[7,1,5,3,6,4]), Some(5)); assert_eq!(max_ordered_diff(&[5,4,3]), Some(-1)); assert_eq!(max_ordered_diff(&[1]), None); } }",
        ),
        (
            "Return `true` iff `xs` is a valid mountain array (`len >= 3`, strictly increasing to a peak `0 < p < len - 1`, then strictly decreasing).",
            "pub fn is_valid_mountain(xs: &[i64]) -> bool",
            "pub fn is_valid_mountain(xs: &[i64]) -> bool {\n    let n = xs.len();\n    if n < 3 { return false; }\n    let mut i = 0;\n    while i + 1 < n && xs[i] < xs[i + 1] { i += 1; }\n    if i == 0 || i == n - 1 { return false; }\n    while i + 1 < n && xs[i] > xs[i + 1] { i += 1; }\n    i == n - 1\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(is_valid_mountain(&[0, 3, 2, 1])); assert!(!is_valid_mountain(&[0, 2, 2, 1])); assert!(!is_valid_mountain(&[1, 2, 3])); } }",
        ),
        (
            "Return the length of the longest mountain subarray in `xs: &[i64]` (`0` if none).",
            "pub fn longest_mountain_subarray(xs: &[i64]) -> usize",
            "pub fn longest_mountain_subarray(xs: &[i64]) -> usize {\n    let n = xs.len();\n    let mut best = 0usize;\n    let mut i = 1usize;\n    while i + 1 < n {\n        if xs[i - 1] < xs[i] && xs[i] > xs[i + 1] {\n            let mut l = i - 1;\n            while l > 0 && xs[l - 1] < xs[l] { l -= 1; }\n            let mut r = i + 1;\n            while r + 1 < n && xs[r] > xs[r + 1] { r += 1; }\n            best = best.max(r - l + 1);\n            i = r;\n        } else {\n            i += 1;\n        }\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longest_mountain_subarray(&[2,1,4,7,3,2,5]), 5); assert_eq!(longest_mountain_subarray(&[2,2,2]), 0); } }",
        ),
        (
            "Return the `k`-th smallest element (`0`-indexed) of `xs: &[i64]` without mutating the input, or `None` if `k >= xs.len()`.",
            "pub fn kth_smallest_copy(xs: &[i64], k: usize) -> Option<i64>",
            "pub fn kth_smallest_copy(xs: &[i64], k: usize) -> Option<i64> {\n    if k >= xs.len() { return None; }\n    let mut v = xs.to_vec();\n    let (_, nth, _) = v.select_nth_unstable(k);\n    Some(*nth)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(kth_smallest_copy(&[7, 2, 9, 1, 5], 2), Some(5)); assert_eq!(kth_smallest_copy(&[1], 1), None); } }",
        ),
        (
            "Return the index of the first element `>= target` in ascending `xs: &[i64]` (`xs.len()` if all elements are smaller).",
            "pub fn lower_bound_i64(xs: &[i64], target: i64) -> usize",
            "pub fn lower_bound_i64(xs: &[i64], target: i64) -> usize {\n    xs.partition_point(|&x| x < target)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(lower_bound_i64(&[1, 3, 3, 5], 3), 1); assert_eq!(lower_bound_i64(&[1, 3, 5], 6), 3); } }",
        ),
        (
            "Return the index of the first element `> target` in ascending `xs: &[i64]` (`xs.len()` if none).",
            "pub fn upper_bound_i64(xs: &[i64], target: i64) -> usize",
            "pub fn upper_bound_i64(xs: &[i64], target: i64) -> usize {\n    xs.partition_point(|&x| x <= target)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(upper_bound_i64(&[1, 3, 3, 5], 3), 3); assert_eq!(upper_bound_i64(&[1, 3, 5], 0), 0); } }",
        ),
        (
            "Count how many elements in ascending `xs: &[i64]` fall within the inclusive range `[lo, hi]` using binary search (`0` if `lo > hi`).",
            "pub fn count_in_sorted_range(xs: &[i64], lo: i64, hi: i64) -> usize",
            "pub fn count_in_sorted_range(xs: &[i64], lo: i64, hi: i64) -> usize {\n    if lo > hi { return 0; }\n    let a = xs.partition_point(|&x| x < lo);\n    let b = xs.partition_point(|&x| x <= hi);\n    b.saturating_sub(a)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_in_sorted_range(&[1,2,4,4,7,9], 2, 7), 4); assert_eq!(count_in_sorted_range(&[1,2,3], 5, 2), 0); } }",
        ),
        (
            "Return the length of the longest contiguous subarray with at most `2` distinct values in `xs: &[i64]`.",
            "pub fn longest_at_most_two_distinct(xs: &[i64]) -> usize",
            "pub fn longest_at_most_two_distinct(xs: &[i64]) -> usize {\n    use std::collections::HashMap;\n    let mut freq: HashMap<i64, usize> = HashMap::new();\n    let mut left = 0usize;\n    let mut best = 0usize;\n    for (r, &v) in xs.iter().enumerate() {\n        *freq.entry(v).or_insert(0) += 1;\n        while freq.len() > 2 {\n            let lv = xs[left];\n            let c = freq.get_mut(&lv).unwrap();\n            *c -= 1;\n            if *c == 0 { freq.remove(&lv); }\n            left += 1;\n        }\n        best = best.max(r - left + 1);\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longest_at_most_two_distinct(&[1,2,1,2,3,2,2]), 4); assert_eq!(longest_at_most_two_distinct(&[]), 0); } }",
        ),
        (
            "Split `xs: &[i64]` into maximal non-decreasing contiguous runs and return them as `Vec<Vec<i64>>`.",
            "pub fn split_non_decreasing_runs(xs: &[i64]) -> Vec<Vec<i64>>",
            "pub fn split_non_decreasing_runs(xs: &[i64]) -> Vec<Vec<i64>> {\n    let mut out: Vec<Vec<i64>> = Vec::new();\n    for &x in xs {\n        if let Some(last) = out.last_mut() {\n            if *last.last().unwrap() <= x { last.push(x); continue; }\n        }\n        out.push(vec![x]);\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(split_non_decreasing_runs(&[1,2,2,1,3,0]), vec![vec![1,2,2], vec![1,3], vec![0]]); } }",
        ),
        (
            "Return the minimum capacity needed to ship all `weights: &[u64]` in order within `days: u64` days (`None` if `days == 0`).",
            "pub fn min_ship_capacity(weights: &[u64], days: u64) -> Option<u64>",
            "pub fn min_ship_capacity(weights: &[u64], days: u64) -> Option<u64> {\n    if days == 0 { return None; }\n    if weights.is_empty() { return Some(0); }\n    let mut lo = *weights.iter().max().unwrap();\n    let mut hi: u64 = weights.iter().copied().sum();\n    while lo < hi {\n        let mid = lo + (hi - lo) / 2;\n        let mut used = 1u64;\n        let mut cur = 0u64;\n        for &w in weights {\n            if cur + w > mid { used += 1; cur = w; } else { cur += w; }\n        }\n        if used <= days { hi = mid; } else { lo = mid + 1; }\n    }\n    Some(lo)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_ship_capacity(&[1,2,3,4,5,6,7,8,9,10], 5), Some(15)); assert_eq!(min_ship_capacity(&[5], 0), None); } }",
        ),
    ];
    for &(prompt, sig, code, tests) in extras {
        out.push(cand(
            format!("rv113_slw_{seq:03}"),
            "v113_slices_windows",
            prompt,
            sig,
            code,
            tests,
        ));
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
