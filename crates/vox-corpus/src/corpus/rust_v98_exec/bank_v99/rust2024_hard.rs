//! Milestone v9.9 hard algorithmic & Rust 2024 type/borrow hygiene task bank (64 tasks).
//!
//! Focuses on 30-60 line multi-step algorithms where 4B models fail:
//! - Strict integer width conversions and checked arithmetic (`E0308`)
//! - Explicit collection annotations (`BTreeMap`, `HashMap`, `BinaryHeap<Reverse<...>>`)
//! - Ownership/borrow-clean slice/UTF-8 string parsing & enum state machines
//! - Disjoint graph, DP, sweep-line, interval, bitwise, and parser tasks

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

/// Return all net-new hard Rust 2024 tasks added for training set optimization.
pub fn tasks() -> Vec<CuratedRustTask> {
    let mut v = Vec::with_capacity(64);
    v.extend_from_slice(NUMERIC_AND_PARSER_HARD);
    v.extend_from_slice(GRAPH_DP_AND_FSM_HARD);
    v
}

const NUMERIC_AND_PARSER_HARD: &[CuratedRustTask] = &[
    task!(
        "rv99h_001_mod_inverse_extgcd",
        "numeric_precision",
        "Compute the modular multiplicative inverse `x` in `0..modulus` such that `(a * x) % modulus == 1`, returning `None` if `modulus <= 1` or `gcd(a, modulus) != 1`.",
        "pub fn mod_inverse(a: u64, modulus: u64) -> Option<u64>",
        r#"pub fn mod_inverse(a: u64, modulus: u64) -> Option<u64> {
    if modulus <= 1 {
        return None;
    }
    let m: i128 = i128::from(modulus);
    let mut old_r: i128 = i128::from(a % modulus);
    let mut r: i128 = m;
    let mut old_s: i128 = 1;
    let mut s: i128 = 0;

    while r != 0 {
        let q: i128 = old_r / r;
        let next_r: i128 = old_r - q * r;
        old_r = r;
        r = next_r;
        let next_s: i128 = old_s - q * s;
        old_s = s;
        s = next_s;
    }

    if old_r != 1 {
        return None;
    }
    let normalized: i128 = ((old_s % m) + m) % m;
    u64::try_from(normalized).ok()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(mod_inverse(3, 11), Some(4)); assert_eq!(mod_inverse(6, 9), None); assert_eq!(mod_inverse(1, 1), None); } }"#
    ),
    task!(
        "rv99h_002_crt_two_congruences",
        "numeric_precision",
        "Solve `x ≡ a (mod m)` and `x ≡ b (mod n)` returning `(x_min, lcm)` with `0 <= x_min < lcm`, or `None` when inconsistent or overflowing `u64`.",
        "pub fn crt_pair(a: u64, m: u64, b: u64, n: u64) -> Option<(u64, u64)>",
        r#"pub fn crt_pair(a: u64, m: u64, b: u64, n: u64) -> Option<(u64, u64)> {
    if m == 0 || n == 0 {
        return None;
    }
    let mut old_r: i128 = i128::from(m);
    let mut r: i128 = i128::from(n);
    let mut old_s: i128 = 1;
    let mut s: i128 = 0;
    while r != 0 {
        let q: i128 = old_r / r;
        let nr: i128 = old_r - q * r;
        old_r = r;
        r = nr;
        let ns: i128 = old_s - q * s;
        old_s = s;
        s = ns;
    }
    let g: i128 = old_r;
    let rem_a: i128 = i128::from(a % m);
    let rem_b: i128 = i128::from(b % n);
    if (rem_b - rem_a) % g != 0 {
        return None;
    }
    let lcm_128: i128 = (i128::from(m) / g).checked_mul(i128::from(n))?;
    let lcm: u64 = u64::try_from(lcm_128).ok()?;
    let n_div_g: i128 = i128::from(n) / g;
    let diff_div_g: i128 = (rem_b - rem_a) / g;
    let k: i128 = ((diff_div_g * old_s) % n_div_g + n_div_g) % n_div_g;
    let x: i128 = (rem_a + i128::from(m) * k).rem_euclid(lcm_128);
    Some((u64::try_from(x).ok()?, lcm))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(crt_pair(2, 3, 3, 5), Some((8, 15))); assert_eq!(crt_pair(1, 4, 2, 6), None); } }"#
    ),
    task!(
        "rv99h_003_matrix_pow_mod",
        "numeric_precision",
        "Raise a square `n x n` matrix `mat` to `exp` modulo `modulus` (`modulus >= 2`) using `u128` accumulation.",
        "pub fn mat_pow_mod(mat: &[Vec<u64>], exp: u64, modulus: u64) -> Option<Vec<Vec<u64>>>",
        r#"pub fn mat_pow_mod(mat: &[Vec<u64>], exp: u64, modulus: u64) -> Option<Vec<Vec<u64>>> {
    let n: usize = mat.len();
    if n == 0 || modulus < 2 || mat.iter().any(|row| row.len() != n) {
        return None;
    }
    let mut base: Vec<Vec<u64>> = vec![vec![0; n]; n];
    let mut res: Vec<Vec<u64>> = vec![vec![0; n]; n];
    for i in 0..n {
        res[i][i] = 1;
        for j in 0..n {
            base[i][j] = mat[i][j] % modulus;
        }
    }
    let mut e: u64 = exp;
    while e > 0 {
        if e & 1 == 1 {
            res = mul_mod(&res, &base, modulus);
        }
        base = mul_mod(&base, &base, modulus);
        e >>= 1;
    }
    Some(res)
}

fn mul_mod(a: &[Vec<u64>], b: &[Vec<u64>], modulus: u64) -> Vec<Vec<u64>> {
    let n: usize = a.len();
    let m128: u128 = u128::from(modulus);
    let mut out: Vec<Vec<u64>> = vec![vec![0; n]; n];
    for i in 0..n {
        for k in 0..n {
            let aik: u128 = u128::from(a[i][k]);
            if aik == 0 {
                continue;
            }
            for j in 0..n {
                let prod: u128 = (u128::from(out[i][j]) + aik * u128::from(b[k][j])) % m128;
                out[i][j] = prod as u64;
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let fib = vec![vec![1, 1], vec![1, 0]]; let p = mat_pow_mod(&fib, 10, 1000).unwrap(); assert_eq!(p[0][1], 55); } }"#
    ),
    task!(
        "rv99h_004_checked_fraction_add",
        "numeric_precision",
        "Add two fractions `(n1, d1)` and `(n2, d2)` in lowest terms with positive denominator, returning `None` if a denominator is zero or arithmetic overflows `i64`.",
        "pub fn checked_add_fraction(a: (i64, i64), b: (i64, i64)) -> Option<(i64, i64)>",
        r#"pub fn checked_add_fraction(a: (i64, i64), b: (i64, i64)) -> Option<(i64, i64)> {
    if a.1 == 0 || b.1 == 0 {
        return None;
    }
    let na: i128 = i128::from(a.0);
    let da: i128 = i128::from(a.1);
    let nb: i128 = i128::from(b.0);
    let db: i128 = i128::from(b.1);
    let mut num: i128 = na.checked_mul(db)?.checked_add(nb.checked_mul(da)?)?;
    let mut den: i128 = da.checked_mul(db)?;
    if den < 0 {
        num = num.checked_neg()?;
        den = den.checked_neg()?;
    }
    let g: i128 = gcd_i128(num.unsigned_abs(), den.unsigned_abs()) as i128;
    let out_n: i64 = i64::try_from(num / g).ok()?;
    let out_d: i64 = i64::try_from(den / g).ok()?;
    Some((out_n, out_d))
}

fn gcd_i128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t: u128 = b;
        b = a % b;
        a = t;
    }
    a.max(1)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(checked_add_fraction((1, 6), (1, 3)), Some((1, 2))); assert_eq!(checked_add_fraction((1, -2), (1, 2)), Some((0, 1))); assert_eq!(checked_add_fraction((1, 0), (1, 2)), None); } }"#
    ),
    task!(
        "rv99h_005_median_and_mad_f64",
        "numeric_precision",
        "Return `(median, mad)` (median absolute deviation) for finite `values`, returning `None` if `values` is empty or contains non-finite floats.",
        "pub fn median_and_mad(values: &[f64]) -> Option<(f64, f64)>",
        r#"pub fn median_and_mad(values: &[f64]) -> Option<(f64, f64)> {
    if values.is_empty() || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut sorted: Vec<f64> = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let med: f64 = median_sorted(&sorted);
    let mut devs: Vec<f64> = sorted.iter().map(|&x| (x - med).abs()).collect();
    devs.sort_by(f64::total_cmp);
    Some((med, median_sorted(&devs)))
}

fn median_sorted(xs: &[f64]) -> f64 {
    let n: usize = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let (m, mad) = median_and_mad(&[1.0, 1.0, 2.0, 2.0, 4.0, 6.0, 9.0]).unwrap(); assert!((m - 2.0).abs() < 1e-12); assert!((mad - 1.0).abs() < 1e-12); assert!(median_and_mad(&[f64::NAN]).is_none()); } }"#
    ),
    task!(
        "rv99h_006_kahan_compensated_sum",
        "numeric_precision",
        "Compute the Kahan-Neumaier compensated sum over `values` so cancellation (e.g., `[1e16, 1.0, -1e16, 2.0]`) preserves small terms; return `None` if any value is non-finite.",
        "pub fn kahan_sum(values: &[f64]) -> Option<f64>",
        r#"pub fn kahan_sum(values: &[f64]) -> Option<f64> {
    let mut sum: f64 = 0.0;
    let mut c: f64 = 0.0;
    for &x in values {
        if !x.is_finite() {
            return None;
        }
        let t: f64 = sum + x;
        if sum.abs() >= x.abs() {
            c += (sum - t) + x;
        } else {
            c += (x - t) + sum;
        }
        sum = t;
    }
    let out = sum + c;
    if out.is_finite() { Some(out) } else { None }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let s = kahan_sum(&[1e16, 1.0, -1e16, 2.0]).unwrap(); assert!((s - 3.0).abs() < 1e-9); assert!(kahan_sum(&[1.0, f64::INFINITY]).is_none()); } }"#
    ),
    task!(
        "rv99h_007_integer_sqrt_bounds",
        "numeric_precision",
        "Return exact integer `(floor_sqrt, ceil_sqrt)` of `n` without floating-point inaccuracy.",
        "pub fn isqrt_bounds(n: u64) -> (u64, u64)",
        r#"pub fn isqrt_bounds(n: u64) -> (u64, u64) {
    if n == 0 {
        return (0, 0);
    }
    let mut lo: u64 = 1;
    let mut hi: u64 = n.min(u64::from(u32::MAX));
    let mut floor_sq: u64 = 1;
    while lo <= hi {
        let mid: u64 = lo + (hi - lo) / 2;
        let sq: u128 = u128::from(mid) * u128::from(mid);
        if sq <= u128::from(n) {
            floor_sq = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    let ceil_sq: u64 = if u128::from(floor_sq) * u128::from(floor_sq) == u128::from(n) {
        floor_sq
    } else {
        floor_sq + 1
    };
    (floor_sq, ceil_sq)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(isqrt_bounds(16), (4, 4)); assert_eq!(isqrt_bounds(17), (4, 5)); assert_eq!(isqrt_bounds(0), (0, 0)); } }"#
    ),
    task!(
        "rv99h_008_weighted_quantile_total_cmp",
        "numeric_precision",
        "Given `(value, weight)` pairs with `weight > 0.0`, return the smallest value where cumulative weight reaches `q * total_weight` (`0.0 <= q <= 1.0`). Return `None` on invalid weights, empty input, or invalid `q`.",
        "pub fn weighted_quantile(samples: &[(f64, f64)], q: f64) -> Option<f64>",
        r#"pub fn weighted_quantile(samples: &[(f64, f64)], q: f64) -> Option<f64> {
    if samples.is_empty() || !q.is_finite() || !(0.0..=1.0).contains(&q) {
        return None;
    }
    let mut items: Vec<(f64, f64)> = Vec::with_capacity(samples.len());
    let mut total_w: f64 = 0.0;
    for &(v, w) in samples {
        if !v.is_finite() || !w.is_finite() || w <= 0.0 {
            return None;
        }
        total_w += w;
        items.push((v, w));
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    let target: f64 = q * total_w;
    let mut cum: f64 = 0.0;
    for &(v, w) in &items {
        cum += w;
        if cum >= target {
            return Some(v);
        }
    }
    items.last().map(|&(v, _)| v)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let s = [(30.0, 1.0), (10.0, 2.0), (20.0, 1.0)]; assert_eq!(weighted_quantile(&s, 0.5), Some(10.0)); assert_eq!(weighted_quantile(&s, 0.75), Some(20.0)); } }"#
    ),
    task!(
        "rv99h_009_base58_decode_checked",
        "parsing_bits",
        "Decode a Bitcoin Base58 string preserving leading `'1'` characters as leading zero bytes; return `None` on invalid characters.",
        "pub fn decode_base58(input: &str) -> Option<Vec<u8>>",
        r#"pub fn decode_base58(input: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let mut table: [i8; 128] = [-1; 128];
    for (idx, &ch) in ALPHABET.iter().enumerate() {
        table[usize::from(ch)] = idx as i8;
    }
    let bytes: &[u8] = input.as_bytes();
    let leading_zeros: usize = bytes.iter().take_while(|&&b| b == b'1').count();
    let mut acc: Vec<u8> = Vec::new();
    for &b in bytes {
        if b >= 128 || table[usize::from(b)] < 0 {
            return None;
        }
        let mut carry: u32 = table[usize::from(b)] as u32;
        for slot in acc.iter_mut() {
            carry += u32::from(*slot) * 58;
            *slot = (carry & 0xFF) as u8;
            carry >>= 8;
        }
        while carry > 0 {
            acc.push((carry & 0xFF) as u8);
            carry >>= 8;
        }
    }
    let mut out: Vec<u8> = vec![0u8; leading_zeros];
    for &byte in acc.iter().rev() {
        out.push(byte);
    }
    Some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(decode_base58("112"), Some(vec![0, 0, 1])); assert!(decode_base58("0OIl").is_none()); } }"#
    ),
    task!(
        "rv99h_010_toml_array_split",
        "parsing_bits",
        "Split top-level comma-separated elements inside `[ ... ]`, respecting nested brackets and double-quoted strings with `\\\"` escapes.",
        "pub fn split_nested_items(input: &str) -> Result<Vec<String>, String>",
        r#"pub fn split_nested_items(input: &str) -> Result<Vec<String>, String> {
    let mut depth: usize = 0;
    let mut in_str: bool = false;
    let mut escaped: bool = false;
    let mut out: Vec<String> = Vec::new();
    let mut start: usize = 0;

    for (idx, ch) in input.char_indices() {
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
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => {
                if depth == 0 {
                    return Err("unmatched closing delimiter".to_string());
                }
                depth -= 1;
            }
            ',' if depth == 0 => {
                let piece = input[start..idx].trim();
                if !piece.is_empty() {
                    out.push(piece.to_string());
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if in_str || depth != 0 {
        return Err("unclosed quote or delimiter".to_string());
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    Ok(out)
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let items = split_nested_items(r#"1, [2, 3], "a,b", {k: [4]}"#).unwrap(); assert_eq!(items, vec!["1", "[2, 3]", r#""a,b""#, "{k: [4]}"]); assert!(split_nested_items("[1, 2").is_err()); } }"##
    ),
    task!(
        "rv99h_011_unescape_json_str",
        "parsing_bits",
        "Decode a JSON string interior (without surrounding quotes) handling `\\\\`, `\\\"`, `\\n`, `\\r`, `\\t`, and `\\uXXXX` escapes including UTF-16 surrogate pairs.",
        "pub fn unescape_json_body(raw: &str) -> Result<String, String>",
        r#"pub fn unescape_json_body(raw: &str) -> Result<String, String> {
    let mut chars = raw.chars();
    let mut out: String = String::with_capacity(raw.len());
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next().ok_or_else(|| "trailing backslash".to_string())? {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            '/' => out.push('/'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'u' => {
                let hi: u16 = take_hex4(&mut chars)?;
                if (0xD800..=0xDBFF).contains(&hi) {
                    if chars.next() != Some('\\') || chars.next() != Some('u') {
                        return Err("missing low surrogate".to_string());
                    }
                    let lo: u16 = take_hex4(&mut chars)?;
                    if !(0xDC00..=0xDFFF).contains(&lo) {
                        return Err("invalid low surrogate".to_string());
                    }
                    let cp: u32 = 0x10000 + (((u32::from(hi) - 0xD800) << 10) | (u32::from(lo) - 0xDC00));
                    let ch = char::from_u32(cp).ok_or_else(|| "invalid codepoint".to_string())?;
                    out.push(ch);
                } else {
                    let ch = char::from_u32(u32::from(hi)).ok_or_else(|| "invalid bmp codepoint".to_string())?;
                    out.push(ch);
                }
            }
            other => return Err(format!("unsupported escape \\{other}")),
        }
    }
    Ok(out)
}

fn take_hex4(chars: &mut std::str::Chars<'_>) -> Result<u16, String> {
    let mut buf: String = String::with_capacity(4);
    for _ in 0..4 {
        buf.push(chars.next().ok_or_else(|| "short \\u escape".to_string())?);
    }
    u16::from_str_radix(&buf, 16).map_err(|_| format!("bad hex {buf}"))
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(unescape_json_body(r#"hi\n\uD83D\uDE00"#).unwrap(), "hi\n😀"); assert!(unescape_json_body(r#"\q"#).is_err()); } }"##
    ),
    task!(
        "rv99h_012_longest_k_distinct_chars",
        "string_lex",
        "Return the length (in Unicode `char`s) of the longest contiguous substring of `s` with at most `k` distinct characters.",
        "pub fn longest_k_distinct_chars(s: &str, k: usize) -> usize",
        r#"use std::collections::HashMap;

pub fn longest_k_distinct_chars(s: &str, k: usize) -> usize {
    if k == 0 {
        return 0;
    }
    let chars: Vec<char> = s.chars().collect();
    let mut counts: HashMap<char, usize> = HashMap::new();
    let mut left: usize = 0;
    let mut best: usize = 0;

    for right in 0..chars.len() {
        *counts.entry(chars[right]).or_insert(0) += 1;
        while counts.len() > k {
            let lc: char = chars[left];
            if let Some(cnt) = counts.get_mut(&lc) {
                *cnt -= 1;
                if *cnt == 0 {
                    counts.remove(&lc);
                }
            }
            left += 1;
        }
        best = best.max(right - left + 1);
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(longest_k_distinct_chars("abcbba", 2), 4); assert_eq!(longest_k_distinct_chars("αββαα", 2), 5); } }"#
    ),
    task!(
        "rv99h_013_parse_integer_ranges",
        "parsing_bits",
        "Parse comma-separated `u32` integers and closed ranges like `\"3,1-2,7-8\"` into a sorted deduplicated `Vec<u32>`. Reject empty, reversed, or malformed spans.",
        "pub fn parse_id_ranges(spec: &str) -> Result<Vec<u32>, String>",
        r#"use std::collections::BTreeSet;

pub fn parse_id_ranges(spec: &str) -> Result<Vec<u32>, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("empty range spec".to_string());
    }
    let mut out: BTreeSet<u32> = BTreeSet::new();
    for part in trimmed.split(',') {
        let p = part.trim();
        if let Some((a_s, b_s)) = p.split_once('-') {
            let a: u32 = a_s.trim().parse().map_err(|_| format!("bad start: {p}"))?;
            let b: u32 = b_s.trim().parse().map_err(|_| format!("bad end: {p}"))?;
            if a > b || b - a > 10_000 {
                return Err(format!("invalid bounds: {p}"));
            }
            for x in a..=b {
                out.insert(x);
            }
        } else {
            let x: u32 = p.parse().map_err(|_| format!("bad item: {p}"))?;
            out.insert(x);
        }
    }
    Ok(out.into_iter().collect())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_id_ranges("5, 1-3, 3").unwrap(), vec![1, 2, 3, 5]); assert!(parse_id_ranges("5-2").is_err()); } }"#
    ),
    task!(
        "rv99h_014_indent_tree_validate",
        "parsing_bits",
        "Parse space-indented lines (multiples of `indent_step`) ignoring blank lines, rejecting non-multiples or jumps exceeding `+1` level relative to the previous line.",
        "pub fn parse_indented_lines(src: &str, indent_step: usize) -> Result<Vec<(usize, String)>, String>",
        r#"pub fn parse_indented_lines(src: &str, indent_step: usize) -> Result<Vec<(usize, String)>, String> {
    if indent_step == 0 {
        return Err("indent_step must be positive".to_string());
    }
    let mut nodes: Vec<(usize, String)> = Vec::new();
    let mut prev_level: usize = 0;
    for (line_no, line) in src.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with('\t') {
            return Err(format!("tab indent on line {}", line_no + 1));
        }
        let spaces: usize = line.chars().take_while(|&c| c == ' ').count();
        if spaces % indent_step != 0 {
            return Err(format!("misaligned indent on line {}", line_no + 1));
        }
        let level: usize = spaces / indent_step;
        if nodes.is_empty() && level != 0 {
            return Err("first node must start at level 0".to_string());
        }
        if level > prev_level + 1 {
            return Err(format!("indent jump on line {}", line_no + 1));
        }
        prev_level = level;
        nodes.push((level, line[spaces..].trim_end().to_string()));
    }
    Ok(nodes)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let r = parse_indented_lines("root\n  child\n    leaf\nnext", 2).unwrap(); assert_eq!(r, vec![(0, "root".into()), (1, "child".into()), (2, "leaf".into()), (0, "next".into())]); assert!(parse_indented_lines("root\n    skip", 2).is_err()); } }"#
    ),
    task!(
        "rv99h_015_camel_to_snake_unicode",
        "string_lex",
        "Convert `camelCase` or `PascalCase` text into `snake_case` preserving acronym runs cleanly (e.g. `\"HTTPServerError\" -> \"http_server_error\"`, `\"v2Api\" -> \"v2_api\"`).",
        "pub fn camel_to_snake(input: &str) -> String",
        r#"pub fn camel_to_snake(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out: String = String::with_capacity(input.len() + 8);
    for i in 0..chars.len() {
        let ch: char = chars[i];
        if ch.is_uppercase() {
            if i > 0 {
                let prev: char = chars[i - 1];
                let next_lower: bool = chars.get(i + 1).is_some_and(|c| c.is_lowercase());
                if prev.is_lowercase() || prev.is_ascii_digit() || (prev.is_uppercase() && next_lower) {
                    out.push('_');
                }
            }
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        } else {
            out.push(ch);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(camel_to_snake("HTTPServerError"), "http_server_error"); assert_eq!(camel_to_snake("parseV2Url"), "parse_v2_url"); } }"#
    ),
    task!(
        "rv99h_016_posix_path_clean",
        "string_lex",
        "Normalize a POSIX path resolving `.`, `..`, and repeated slashes while preserving whether it starts with `/`.",
        "pub fn clean_posix_path(path: &str) -> String",
        r#"pub fn clean_posix_path(path: &str) -> String {
    let abs: bool = path.starts_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(&top) = stack.last() {
                    if top != ".." {
                        stack.pop();
                    } else if !abs {
                        stack.push("..");
                    }
                } else if !abs {
                    stack.push("..");
                }
            }
            other => stack.push(other),
        }
    }
    if abs {
        format!("/{}", stack.join("/"))
    } else if stack.is_empty() {
        ".".to_string()
    } else {
        stack.join("/")
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(clean_posix_path("/a/b/../c/./"), "/a/c"); assert_eq!(clean_posix_path("a/../../b"), "../b"); assert_eq!(clean_posix_path("./"), "."); } }"#
    ),
    task!(
        "rv99h_017_brace_expand_single",
        "parsing_bits",
        "Expand a single non-nested `prefix{a,b,c}suffix` brace expression into ordered strings, or return `Err` on malformed braces.",
        "pub fn expand_braces_once(pattern: &str) -> Result<Vec<String>, String>",
        r#"pub fn expand_braces_once(pattern: &str) -> Result<Vec<String>, String> {
    let Some(open) = pattern.find('{') else {
        if pattern.contains('}') {
            return Err("unmatched '}'".to_string());
        }
        return Ok(vec![pattern.to_string()]);
    };
    let rest = &pattern[open + 1..];
    let close_rel = rest.find('}').ok_or_else(|| "unclosed '{'".to_string())?;
    let inner = &rest[..close_rel];
    if inner.contains('{') || rest[close_rel + 1..].contains('{') || rest[close_rel + 1..].contains('}') {
        return Err("nested or multiple braces unsupported".to_string());
    }
    let pre = &pattern[..open];
    let suf = &rest[close_rel + 1..];
    let alts: Vec<&str> = inner.split(',').collect();
    let mut out: Vec<String> = Vec::with_capacity(alts.len());
    for alt in alts {
        out.push(format!("{pre}{alt}{suf}"));
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(expand_braces_once("src/{a,b}.rs").unwrap(), vec!["src/a.rs", "src/b.rs"]); assert!(expand_braces_once("src/{a").is_err()); } }"#
    ),
    task!(
        "rv99h_018_word_wrap_width",
        "string_lex",
        "Wrap whitespace-delimited words into lines of at most `width` Unicode `char`s; words longer than `width` are split across lines by character chunks.",
        "pub fn wrap_words(text: &str, width: usize) -> Vec<String>",
        r#"pub fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let cap: usize = width.max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut cur: String = String::new();
    let mut cur_len: usize = 0;

    for word in text.split_whitespace() {
        let wlen: usize = word.chars().count();
        if wlen > cap {
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur_len = 0;
            }
            let chars: Vec<char> = word.chars().collect();
            for chunk in chars.chunks(cap) {
                let piece: String = chunk.iter().collect();
                if chunk.len() == cap {
                    lines.push(piece);
                } else {
                    cur_len = chunk.len();
                    cur = piece;
                }
            }
            continue;
        }
        if cur.is_empty() {
            cur.push_str(word);
            cur_len = wlen;
        } else if cur_len + 1 + wlen <= cap {
            cur.push(' ');
            cur.push_str(word);
            cur_len += 1 + wlen;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur.push_str(word);
            cur_len = wlen;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(wrap_words("hello world from rust", 11), vec!["hello world", "from rust"]); assert_eq!(wrap_words("abcdef", 2), vec!["ab", "cd", "ef"]); } }"#
    ),
    task!(
        "rv99h_019_parse_numeric_grid",
        "parsing_bits",
        "Parse lines of whitespace-separated `i64` tokens into a non-empty rectangular matrix, returning `Err` if empty, non-numeric, or ragged.",
        "pub fn parse_rect_i64(src: &str) -> Result<Vec<Vec<i64>>, String>",
        r#"pub fn parse_rect_i64(src: &str) -> Result<Vec<Vec<i64>>, String> {
    let mut rows: Vec<Vec<i64>> = Vec::new();
    let mut expected_cols: Option<usize> = None;
    for (idx, line) in src.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let mut row: Vec<i64> = Vec::new();
        for tok in t.split_whitespace() {
            let v: i64 = tok.parse().map_err(|_| format!("line {}: bad int {tok}", idx + 1))?;
            row.push(v);
        }
        match expected_cols {
            None => expected_cols = Some(row.len()),
            Some(cols) if cols != row.len() => {
                return Err(format!("line {}: expected {cols} cols, got {}", idx + 1, row.len()));
            }
            _ => {}
        }
        rows.push(row);
    }
    if rows.is_empty() {
        return Err("empty grid".to_string());
    }
    Ok(rows)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(parse_rect_i64("1 2\n3 4").unwrap(), vec![vec![1, 2], vec![3, 4]]); assert!(parse_rect_i64("1 2\n3").is_err()); } }"#
    ),
    task!(
        "rv99h_020_infix_arith_checked",
        "parsing_bits",
        "Evaluate an integer arithmetic expression with `+`, `-`, `*`, `/`, unary `-`, and parentheses using checked `i64` math.",
        "pub fn eval_infix_i64(expr: &str) -> Result<i64, String>",
        r#"pub fn eval_infix_i64(expr: &str) -> Result<i64, String> {
    let bytes: &[u8] = expr.as_bytes();
    let mut pos: usize = 0;
    let val: i64 = parse_expr(bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err("unexpected trailing tokens".to_string());
    }
    Ok(val)
}

fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && b[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn parse_expr(b: &[u8], pos: &mut usize) -> Result<i64, String> {
    let mut lhs: i64 = parse_term(b, pos)?;
    loop {
        skip_ws(b, pos);
        match b.get(*pos) {
            Some(b'+') => {
                *pos += 1;
                let rhs: i64 = parse_term(b, pos)?;
                lhs = lhs.checked_add(rhs).ok_or_else(|| "overflow".to_string())?;
            }
            Some(b'-') => {
                *pos += 1;
                let rhs: i64 = parse_term(b, pos)?;
                lhs = lhs.checked_sub(rhs).ok_or_else(|| "overflow".to_string())?;
            }
            _ => return Ok(lhs),
        }
    }
}

fn parse_term(b: &[u8], pos: &mut usize) -> Result<i64, String> {
    let mut lhs: i64 = parse_factor(b, pos)?;
    loop {
        skip_ws(b, pos);
        match b.get(*pos) {
            Some(b'*') => {
                *pos += 1;
                let rhs: i64 = parse_factor(b, pos)?;
                lhs = lhs.checked_mul(rhs).ok_or_else(|| "overflow".to_string())?;
            }
            Some(b'/') => {
                *pos += 1;
                let rhs: i64 = parse_factor(b, pos)?;
                if rhs == 0 {
                    return Err("division by zero".to_string());
                }
                lhs = lhs.checked_div(rhs).ok_or_else(|| "overflow".to_string())?;
            }
            _ => return Ok(lhs),
        }
    }
}

fn parse_factor(b: &[u8], pos: &mut usize) -> Result<i64, String> {
    skip_ws(b, pos);
    match b.get(*pos) {
        Some(b'-') => {
            *pos += 1;
            let v: i64 = parse_factor(b, pos)?;
            v.checked_neg().ok_or_else(|| "overflow".to_string())
        }
        Some(b'(') => {
            *pos += 1;
            let v: i64 = parse_expr(b, pos)?;
            skip_ws(b, pos);
            if b.get(*pos) != Some(&b')') {
                return Err("missing ')'".to_string());
            }
            *pos += 1;
            Ok(v)
        }
        Some(&d) if d.is_ascii_digit() => {
            let start: usize = *pos;
            while *pos < b.len() && b[*pos].is_ascii_digit() {
                *pos += 1;
            }
            let s: &str = std::str::from_utf8(&b[start..*pos]).map_err(|e| e.to_string())?;
            s.parse::<i64>().map_err(|_| "bad integer literal".to_string())
        }
        _ => Err("expected factor".to_string()),
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(eval_infix_i64("2 + 3 * (4 - 1) - -2").unwrap(), 13); assert!(eval_infix_i64("1 / 0").is_err()); } }"#
    ),
    task!(
        "rv99h_021_var_record_pack_unpack",
        "bit_bytes",
        "Encode a slice of strings as length-prefixed `[tag_u32_be, byte_len_u32_be, utf8_bytes...]` frames and decode `(u32, String)` records with strict truncation/UTF-8 error reporting.",
        "pub fn pack_tagged_records(records: &[(u32, &str)]) -> Vec<u8>\npub fn unpack_tagged_records(buf: &[u8]) -> Result<Vec<(u32, String)>, String>",
        r#"pub fn pack_tagged_records(records: &[(u32, &str)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for &(tag, s) in records {
        out.extend_from_slice(&tag.to_be_bytes());
        out.extend_from_slice(&(s.len() as u32).to_be_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    out
}

pub fn unpack_tagged_records(buf: &[u8]) -> Result<Vec<(u32, String)>, String> {
    let mut pos: usize = 0;
    let mut out: Vec<(u32, String)> = Vec::new();
    while pos < buf.len() {
        if buf.len() - pos < 8 {
            return Err("truncated record header".to_string());
        }
        let tag: u32 = u32::from_be_bytes(buf[pos..pos + 4].try_into().unwrap());
        let len: usize = u32::from_be_bytes(buf[pos + 4..pos + 8].try_into().unwrap()) as usize;
        pos += 8;
        if buf.len() - pos < len {
            return Err("truncated record payload".to_string());
        }
        let text: String = std::str::from_utf8(&buf[pos..pos + len])
            .map_err(|_| "invalid utf-8 payload".to_string())?
            .to_string();
        pos += len;
        out.push((tag, text));
    }
    Ok(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let raw = pack_tagged_records(&[(7, "alpha"), (9, "β")]); assert_eq!(unpack_tagged_records(&raw).unwrap(), vec![(7, "alpha".into()), (9, "β".into())]); assert!(unpack_tagged_records(&raw[..raw.len()-1]).is_err()); } }"#
    ),
    task!(
        "rv99h_022_msb_bitstream_packer",
        "bit_bytes",
        "Pack `(value, bit_width)` items (`1 <= bit_width <= 32`) MSB-first into a byte vector and unpack exact `bit_widths` back.",
        "pub fn pack_bits_msb(items: &[(u32, u8)]) -> Option<Vec<u8>>\npub fn unpack_bits_msb(bytes: &[u8], widths: &[u8]) -> Option<Vec<u32>>",
        r#"pub fn pack_bits_msb(items: &[(u32, u8)]) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    let mut cur: u8 = 0;
    let mut used: u8 = 0;
    for &(val, w) in items {
        if w == 0 || w > 32 {
            return None;
        }
        for shift in (0..w).rev() {
            let bit: u8 = ((val >> shift) & 1) as u8;
            cur = (cur << 1) | bit;
            used += 1;
            if used == 8 {
                out.push(cur);
                cur = 0;
                used = 0;
            }
        }
    }
    if used > 0 {
        out.push(cur << (8 - used));
    }
    Some(out)
}

pub fn unpack_bits_msb(bytes: &[u8], widths: &[u8]) -> Option<Vec<u32>> {
    let total_bits: usize = widths.iter().map(|&w| usize::from(w)).sum();
    if widths.iter().any(|&w| w == 0 || w > 32) || bytes.len() * 8 < total_bits {
        return None;
    }
    let mut bit_idx: usize = 0;
    let mut out: Vec<u32> = Vec::with_capacity(widths.len());
    for &w in widths {
        let mut v: u32 = 0;
        for _ in 0..w {
            let b: u8 = (bytes[bit_idx / 8] >> (7 - (bit_idx % 8))) & 1;
            v = (v << 1) | u32::from(b);
            bit_idx += 1;
        }
        out.push(v);
    }
    Some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let packed = pack_bits_msb(&[(5, 3), (12, 4), (3, 2)]).unwrap(); assert_eq!(unpack_bits_msb(&packed, &[3, 4, 2]), Some(vec![5, 12, 3])); } }"#
    ),
    task!(
        "rv99h_023_gray_code_gen_rank",
        "bit_bytes",
        "Generate the `n`-bit reflected Gray code sequence (`0 <= n <= 16`) and invert a Gray code word back to its ordinal index.",
        "pub fn gray_sequence(bits: u8) -> Vec<u32>\npub fn gray_to_binary(gray: u32) -> u32",
        r#"pub fn gray_sequence(bits: u8) -> Vec<u32> {
    if bits > 16 {
        return Vec::new();
    }
    let count: usize = 1usize << usize::from(bits);
    (0..count).map(|i| {
        let x: u32 = i as u32;
        x ^ (x >> 1)
    }).collect()
}

pub fn gray_to_binary(mut gray: u32) -> u32 {
    let mut mask: u32 = gray >> 1;
    while mask != 0 {
        gray ^= mask;
        mask >>= 1;
    }
    gray
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let seq = gray_sequence(3); assert_eq!(seq, vec![0, 1, 3, 2, 6, 7, 5, 4]); for (i, &g) in seq.iter().enumerate() { assert_eq!(gray_to_binary(g), i as u32); } } }"#
    ),
    task!(
        "rv99h_024_hamming_7_4_codec",
        "bit_bytes",
        "Encode a 4-bit nibble (`0..=15`) into a 7-bit Hamming(7,4) codeword (bits 1..=7 in LSB..MSB positions 0..=6) and decode with single-bit error correction returning `(nibble, corrected_pos_1_based)`.",
        "pub fn hamming74_encode(nibble: u8) -> u8\npub fn hamming74_decode(code: u8) -> (u8, Option<u8>)",
        r#"pub fn hamming74_encode(nibble: u8) -> u8 {
    let d1: u8 = nibble & 1;
    let d2: u8 = (nibble >> 1) & 1;
    let d3: u8 = (nibble >> 2) & 1;
    let d4: u8 = (nibble >> 3) & 1;
    let p1: u8 = d1 ^ d2 ^ d4;
    let p2: u8 = d1 ^ d3 ^ d4;
    let p4: u8 = d2 ^ d3 ^ d4;
    p1 | (p2 << 1) | (d1 << 2) | (p4 << 3) | (d2 << 4) | (d3 << 5) | (d4 << 6)
}

pub fn hamming74_decode(mut code: u8) -> (u8, Option<u8>) {
    code &= 0x7F;
    let bit = |b: u8, idx: u8| -> u8 { (b >> (idx - 1)) & 1 };
    let s1: u8 = bit(code, 1) ^ bit(code, 3) ^ bit(code, 5) ^ bit(code, 7);
    let s2: u8 = bit(code, 2) ^ bit(code, 3) ^ bit(code, 6) ^ bit(code, 7);
    let s4: u8 = bit(code, 4) ^ bit(code, 5) ^ bit(code, 6) ^ bit(code, 7);
    let syndrome: u8 = s1 | (s2 << 1) | (s4 << 2);
    let fixed: Option<u8> = if syndrome != 0 {
        code ^= 1 << (syndrome - 1);
        Some(syndrome)
    } else {
        None
    };
    let nibble: u8 = bit(code, 3) | (bit(code, 5) << 1) | (bit(code, 6) << 2) | (bit(code, 7) << 3);
    (nibble, fixed)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let enc = hamming74_encode(0b1011); assert_eq!(hamming74_decode(enc), (0b1011, None)); assert_eq!(hamming74_decode(enc ^ (1 << 4)), (0b1011, Some(5))); } }"#
    ),
    task!(
        "rv99h_025_kmp_find_all",
        "string_lex",
        "Find all starting byte offsets where non-empty `needle` occurs in `haystack` (including overlapping occurrences) in O(N + M) time using KMP.",
        "pub fn kmp_search_bytes(haystack: &[u8], needle: &[u8]) -> Vec<usize>",
        r#"pub fn kmp_search_bytes(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return Vec::new();
    }
    let mut lps: Vec<usize> = vec![0; needle.len()];
    let mut len: usize = 0;
    for i in 1..needle.len() {
        while len > 0 && needle[i] != needle[len] {
            len = lps[len - 1];
        }
        if needle[i] == needle[len] {
            len += 1;
            lps[i] = len;
        }
    }
    let mut hits: Vec<usize> = Vec::new();
    let mut j: usize = 0;
    for i in 0..haystack.len() {
        while j > 0 && haystack[i] != needle[j] {
            j = lps[j - 1];
        }
        if haystack[i] == needle[j] {
            j += 1;
            if j == needle.len() {
                hits.push(i + 1 - needle.len());
                j = lps[j - 1];
            }
        }
    }
    hits
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(kmp_search_bytes(b"ababa", b"aba"), vec![0, 2]); assert!(kmp_search_bytes(b"abc", b"").is_empty()); } }"#
    ),
    task!(
        "rv99h_026_z_array_bytes",
        "string_lex",
        "Compute the Z-array for `s` where `z[0] = 0` and `z[i]` is the longest common prefix of `s` and `s[i..]`.",
        "pub fn z_array(s: &[u8]) -> Vec<usize>",
        r#"pub fn z_array(s: &[u8]) -> Vec<usize> {
    let n: usize = s.len();
    let mut z: Vec<usize> = vec![0; n];
    let mut l: usize = 0;
    let mut r: usize = 0;
    for i in 1..n {
        if i <= r {
            z[i] = (r - i + 1).min(z[i - l]);
        }
        while i + z[i] < n && s[z[i]] == s[i + z[i]] {
            z[i] += 1;
        }
        if i + z[i] > r + 1 {
            l = i;
            r = i + z[i] - 1;
        }
    }
    z
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(z_array(b"aabcaabxaaaz"), vec![0, 1, 0, 0, 3, 1, 0, 0, 2, 2, 1, 0]); } }"#
    ),
    task!(
        "rv99h_027_manacher_span",
        "string_lex",
        "Return `(start_char_idx, char_len)` of the longest palindromic substring of `s` (earliest tie-breaker) using Manacher's O(N) algorithm.",
        "pub fn longest_palindromic_span(s: &str) -> (usize, usize)",
        r#"pub fn longest_palindromic_span(s: &str) -> (usize, usize) {
    let chars: Vec<char> = s.chars().collect();
    if chars.is_empty() {
        return (0, 0);
    }
    let mut t: Vec<char> = Vec::with_capacity(chars.len() * 2 + 3);
    t.push('^');
    t.push('#');
    for &c in &chars {
        t.push(c);
        t.push('#');
    }
    t.push('$');

    let mut p: Vec<usize> = vec![0; t.len()];
    let mut center: usize = 0;
    let mut right: usize = 0;
    let mut best_center: usize = 0;
    let mut best_rad: usize = 0;

    for i in 1..t.len() - 1 {
        if i < right {
            let mirror: usize = 2 * center - i;
            p[i] = p[mirror].min(right - i);
        }
        while t[i + p[i] + 1] == t[i - p[i] - 1] {
            p[i] += 1;
        }
        if i + p[i] > right {
            center = i;
            right = i + p[i];
        }
        if p[i] > best_rad {
            best_rad = p[i];
            best_center = i;
        }
    }
    let start: usize = (best_center - best_rad) / 2;
    (start, best_rad)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(longest_palindromic_span("babad"), (0, 3)); assert_eq!(longest_palindromic_span("cbbd"), (1, 2)); } }"#
    ),
    task!(
        "rv99h_028_sudoku_mask_valid",
        "bit_bytes",
        "Validate whether a partially filled `9x9` Sudoku board (0 for empty, 1..=9 for clues) has no duplicates in any row, column, or 3x3 sub-grid.",
        "pub fn is_valid_sudoku(board: &[[u8; 9]; 9]) -> bool",
        r#"pub fn is_valid_sudoku(board: &[[u8; 9]; 9]) -> bool {
    let mut rows: [u16; 9] = [0; 9];
    let mut cols: [u16; 9] = [0; 9];
    let mut boxes: [u16; 9] = [0; 9];

    for r in 0..9 {
        for c in 0..9 {
            let v: u8 = board[r][c];
            if v == 0 {
                continue;
            }
            if v > 9 {
                return false;
            }
            let bit: u16 = 1u16 << u16::from(v - 1);
            let b: usize = (r / 3) * 3 + (c / 3);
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
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut b = [[0u8; 9]; 9]; b[0][0] = 5; b[0][1] = 3; assert!(is_valid_sudoku(&b)); b[2][2] = 5; assert!(!is_valid_sudoku(&b)); } }"#
    ),
    task!(
        "rv99h_029_n_queens_bitmask",
        "combinatorics_num",
        "Count all distinct solutions to the `n`-Queens problem (`n <= 12`) using bitmask backtracking.",
        "pub fn count_n_queens(n: u8) -> u64",
        r#"pub fn count_n_queens(n: u8) -> u64 {
    if n == 0 {
        return 1;
    }
    if n > 14 {
        return 0;
    }
    let all: u32 = (1u32 << n) - 1;
    fn dfs(cols: u32, d1: u32, d2: u32, all: u32) -> u64 {
        if cols == all {
            return 1;
        }
        let mut avail: u32 = all & !(cols | d1 | d2);
        let mut total: u64 = 0;
        while avail != 0 {
            let pick: u32 = avail & avail.wrapping_neg();
            avail ^= pick;
            total += dfs(cols | pick, (d1 | pick) << 1, (d2 | pick) >> 1, all);
        }
        total
    }
    dfs(0, 0, 0, all)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_n_queens(4), 2); assert_eq!(count_n_queens(8), 92); } }"#
    ),
    task!(
        "rv99h_030_next_permutation",
        "collections_order",
        "Advance `nums` in-place to the next lexicographical permutation; return `false` (leaving `nums` reversed ascending) if already at the last permutation.",
        "pub fn next_permutation(nums: &mut [i32]) -> bool",
        r#"pub fn next_permutation(nums: &mut [i32]) -> bool {
    if nums.len() < 2 {
        return false;
    }
    let mut i: usize = nums.len() - 2;
    while nums[i] >= nums[i + 1] {
        if i == 0 {
            nums.reverse();
            return false;
        }
        i -= 1;
    }
    let mut j: usize = nums.len() - 1;
    while nums[j] <= nums[i] {
        j -= 1;
    }
    nums.swap(i, j);
    nums[i + 1..].reverse();
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let mut v = vec![1, 2, 3]; assert!(next_permutation(&mut v)); assert_eq!(v, vec![1, 3, 2]); let mut last = vec![3, 2, 1]; assert!(!next_permutation(&mut last)); assert_eq!(last, vec![1, 2, 3]); } }"#
    ),
    task!(
        "rv99h_031_wildcard_dp_escaped",
        "parsing_bits",
        "Match `text` completely against `pattern` where `?` matches one char, `*` matches zero or more chars, and `\\` escapes the next char literally.",
        "pub fn match_escaped_wildcard(text: &str, pattern: &str) -> bool",
        r#"pub fn match_escaped_wildcard(text: &str, pattern: &str) -> bool {
    #[derive(Clone, Copy)]
    enum PatTok { AnyOne, AnyStar, Lit(char) }
    let mut toks: Vec<PatTok> = Vec::new();
    let mut pc = pattern.chars();
    while let Some(c) = pc.next() {
        match c {
            '\\' => {
                let Some(lit) = pc.next() else { return false; };
                toks.push(PatTok::Lit(lit));
            }
            '?' => toks.push(PatTok::AnyOne),
            '*' => {
                if !matches!(toks.last(), Some(PatTok::AnyStar)) {
                    toks.push(PatTok::AnyStar);
                }
            }
            other => toks.push(PatTok::Lit(other)),
        }
    }
    let s: Vec<char> = text.chars().collect();
    let mut dp: Vec<bool> = vec![false; toks.len() + 1];
    dp[0] = true;
    for j in 1..=toks.len() {
        if matches!(toks[j - 1], PatTok::AnyStar) {
            dp[j] = dp[j - 1];
        }
    }
    for &ch in &s {
        let mut next: Vec<bool> = vec![false; toks.len() + 1];
        for j in 1..=toks.len() {
            next[j] = match toks[j - 1] {
                PatTok::Lit(c) => ch == c && dp[j - 1],
                PatTok::AnyOne => dp[j - 1],
                PatTok::AnyStar => dp[j] || next[j - 1],
            };
        }
        dp = next;
    }
    dp[toks.len()]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert!(match_escaped_wildcard("foo*bar.rs", r"foo\*bar.*")); assert!(!match_escaped_wildcard("fooxbar.rs", r"foo\*bar.*")); } }"#
    ),
    task!(
        "rv99h_032_bloom_filter_sim",
        "bit_bytes",
        "Build a deterministic `m`-bit Bloom filter (`m >= 64`) with `k` SplitMix64 hash functions on byte slices, returning membership booleans for each query.",
        "pub fn bloom_query_batch(bits_len: usize, hashes: usize, inserts: &[&[u8]], queries: &[&[u8]]) -> Vec<bool>",
        r#"pub fn bloom_query_batch(
    bits_len: usize,
    hashes: usize,
    inserts: &[&[u8]],
    queries: &[&[u8]],
) -> Vec<bool> {
    let m: usize = bits_len.max(64);
    let k: usize = hashes.clamp(1, 16);
    let words: usize = m.div_ceil(64);
    let mut filter: Vec<u64> = vec![0; words];

    for &item in inserts {
        let (h1, h2) = hash_pair(item);
        for i in 0..k {
            let idx: usize = ((h1.wrapping_add((i as u64).wrapping_mul(h2))) % (m as u64)) as usize;
            filter[idx / 64] |= 1u64 << (idx % 64);
        }
    }
    queries.iter().map(|&q| {
        let (h1, h2) = hash_pair(q);
        (0..k).all(|i| {
            let idx: usize = ((h1.wrapping_add((i as u64).wrapping_mul(h2))) % (m as u64)) as usize;
            (filter[idx / 64] & (1u64 << (idx % 64))) != 0
        })
    }).collect()
}

fn hash_pair(bytes: &[u8]) -> (u64, u64) {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x9e3779b97f4a7c15;
    for &b in bytes {
        h1 ^= u64::from(b);
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 = h2.wrapping_add(u64::from(b)).wrapping_mul(0xbf58476d1ce4e5b9);
    }
    (h1, h2 | 1)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let res = bloom_query_batch(512, 4, &[b"alpha", b"beta"], &[b"alpha", b"gamma"]); assert!(res[0]); assert!(!res[1]); } }"#
    ),
];

const GRAPH_DP_AND_FSM_HARD: &[CuratedRustTask] = &[
    task!(
        "rv99h_033_kruskal_mst_dsu",
        "graph_algos",
        "Compute the minimum spanning tree total weight for an undirected weighted graph with `n` vertices and edges `(u, v, weight)`. Return `None` if disconnected.",
        "pub fn kruskal_mst_weight(n: usize, edges: &[(usize, usize, i64)]) -> Option<i64>",
        r#"pub fn kruskal_mst_weight(n: usize, edges: &[(usize, usize, i64)]) -> Option<i64> {
    if n == 0 {
        return Some(0);
    }
    let mut sorted: Vec<(i64, usize, usize)> = edges
        .iter()
        .filter(|&&(u, v, _)| u < n && v < n && u != v)
        .map(|&(u, v, w)| (w, u, v))
        .collect();
    sorted.sort_unstable();

    let mut parent: Vec<usize> = (0..n).collect();
    let mut rank: Vec<u8> = vec![0; n];
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }

    let mut total: i64 = 0;
    let mut used: usize = 0;
    for (w, u, v) in sorted {
        let ru: usize = find(&mut parent, u);
        let rv: usize = find(&mut parent, v);
        if ru == rv {
            continue;
        }
        if rank[ru] < rank[rv] {
            parent[ru] = rv;
        } else if rank[ru] > rank[rv] {
            parent[rv] = ru;
        } else {
            parent[rv] = ru;
            rank[ru] += 1;
        }
        total += w;
        used += 1;
        if used + 1 == n {
            break;
        }
    }
    if used + 1 == n { Some(total) } else { None }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(kruskal_mst_weight(4, &[(0,1,1),(1,2,2),(0,2,5),(2,3,3)]), Some(6)); assert_eq!(kruskal_mst_weight(3, &[(0,1,1)]), None); } }"#
    ),
    task!(
        "rv99h_034_tarjan_scc_sorted",
        "graph_algos",
        "Find all strongly connected components of a directed graph `(n, edges)` using Tarjan's algorithm; sort vertices within each SCC ascending and sort SCCs by their minimum vertex.",
        "pub fn tarjan_scc(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>>",
        r#"pub fn tarjan_scc(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n {
            adj[u].push(v);
        }
    }
    struct State {
        index: usize,
        indices: Vec<Option<usize>>,
        lowlink: Vec<usize>,
        on_stack: Vec<bool>,
        stack: Vec<usize>,
        sccs: Vec<Vec<usize>>,
    }
    fn strongconnect(v: usize, adj: &[Vec<usize>], st: &mut State) {
        let v_idx: usize = st.index;
        st.indices[v] = Some(v_idx);
        st.lowlink[v] = v_idx;
        st.index += 1;
        st.stack.push(v);
        st.on_stack[v] = true;

        for &w in &adj[v] {
            if st.indices[w].is_none() {
                strongconnect(w, adj, st);
                st.lowlink[v] = st.lowlink[v].min(st.lowlink[w]);
            } else if st.on_stack[w] {
                st.lowlink[v] = st.lowlink[v].min(st.indices[w].unwrap());
            }
        }
        if st.lowlink[v] == v_idx {
            let mut comp: Vec<usize> = Vec::new();
            while let Some(w) = st.stack.pop() {
                st.on_stack[w] = false;
                comp.push(w);
                if w == v {
                    break;
                }
            }
            comp.sort_unstable();
            st.sccs.push(comp);
        }
    }
    let mut st = State {
        index: 0,
        indices: vec![None; n],
        lowlink: vec![0; n],
        on_stack: vec![false; n],
        stack: Vec::new(),
        sccs: Vec::new(),
    };
    for v in 0..n {
        if st.indices[v].is_none() {
            strongconnect(v, &adj, &mut st);
        }
    }
    st.sccs.sort_by_key(|c| c[0]);
    st.sccs
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(tarjan_scc(4, &[(0,1),(1,2),(2,0),(2,3)]), vec![vec![0,1,2], vec![3]]); } }"#
    ),
    task!(
        "rv99h_035_bellman_ford_checked",
        "graph_algos",
        "Run Bellman-Ford from `src` over `n` vertices and signed `(u, v, w)` edges. Return `None` if a reachable negative cycle exists, else `Some(dists)` with `None` for unreachable vertices.",
        "pub fn bellman_ford(n: usize, edges: &[(usize, usize, i64)], src: usize) -> Option<Vec<Option<i64>>>",
        r#"pub fn bellman_ford(n: usize, edges: &[(usize, usize, i64)], src: usize) -> Option<Vec<Option<i64>>> {
    if src >= n {
        return Some(vec![None; n]);
    }
    let mut dist: Vec<Option<i64>> = vec![None; n];
    dist[src] = Some(0);
    for _ in 0..n.saturating_sub(1) {
        let mut changed: bool = false;
        for &(u, v, w) in edges {
            if u >= n || v >= n {
                continue;
            }
            if let Some(du) = dist[u]
                && let Some(cand) = du.checked_add(w)
                && dist[v].is_none_or(|dv| cand < dv)
            {
                dist[v] = Some(cand);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for &(u, v, w) in edges {
        if u >= n || v >= n {
            continue;
        }
        if let Some(du) = dist[u]
            && let Some(cand) = du.checked_add(w)
            && dist[v].is_none_or(|dv| cand < dv)
        {
            return None;
        }
    }
    Some(dist)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(bellman_ford(3, &[(0,1,4),(0,2,5),(2,1,-3)], 0), Some(vec![Some(0), Some(2), Some(5)])); assert_eq!(bellman_ford(2, &[(0,1,1),(1,0,-2)], 0), None); } }"#
    ),
    task!(
        "rv99h_036_graph_bridges",
        "graph_algos",
        "Find all bridge edges in an undirected graph `(n, edges)` returning `(u, v)` normalized `u < v` in sorted ascending order.",
        "pub fn find_bridges(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)>",
        r#"pub fn find_bridges(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (eid, &(u, v)) in edges.iter().enumerate() {
        if u < n && v < n && u != v {
            adj[u].push((v, eid));
            adj[v].push((u, eid));
        }
    }
    struct DfsState {
        timer: usize,
        tin: Vec<Option<usize>>,
        low: Vec<usize>,
        bridges: Vec<(usize, usize)>,
    }
    fn dfs(u: usize, peid: Option<usize>, adj: &[Vec<(usize, usize)>], st: &mut DfsState) {
        let t: usize = st.timer;
        st.tin[u] = Some(t);
        st.low[u] = t;
        st.timer += 1;
        for &(v, eid) in &adj[u] {
            if Some(eid) == peid {
                continue;
            }
            if let Some(tv) = st.tin[v] {
                st.low[u] = st.low[u].min(tv);
            } else {
                dfs(v, Some(eid), adj, st);
                st.low[u] = st.low[u].min(st.low[v]);
                if st.low[v] > t {
                    st.bridges.push(if u < v { (u, v) } else { (v, u) });
                }
            }
        }
    }
    let mut st = DfsState {
        timer: 0,
        tin: vec![None; n],
        low: vec![0; n],
        bridges: Vec::new(),
    };
    for u in 0..n {
        if st.tin[u].is_none() {
            dfs(u, None, &adj, &mut st);
        }
    }
    st.bridges.sort_unstable();
    st.bridges
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(find_bridges(4, &[(0,1),(1,2),(2,0),(2,3)]), vec![(2,3)]); } }"#
    ),
    task!(
        "rv99h_037_dag_parallel_batches",
        "graph_algos",
        "Group a DAG of `n` tasks and dependency edges `(prereq, task)` into earliest parallel execution batches (each sorted ascending), returning `None` if a cycle exists.",
        "pub fn dag_execution_batches(n: usize, deps: &[(usize, usize)]) -> Option<Vec<Vec<usize>>>",
        r#"pub fn dag_execution_batches(n: usize, deps: &[(usize, usize)]) -> Option<Vec<Vec<usize>>> {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut indeg: Vec<usize> = vec![0; n];
    for &(u, v) in deps {
        if u >= n || v >= n {
            return None;
        }
        adj[u].push(v);
        indeg[v] += 1;
    }
    let mut frontier: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut batches: Vec<Vec<usize>> = Vec::new();
    let mut done: usize = 0;

    while !frontier.is_empty() {
        frontier.sort_unstable();
        done += frontier.len();
        let mut next: Vec<usize> = Vec::new();
        for &u in &frontier {
            for &v in &adj[u] {
                indeg[v] -= 1;
                if indeg[v] == 0 {
                    next.push(v);
                }
            }
        }
        batches.push(frontier);
        frontier = next;
    }
    if done == n { Some(batches) } else { None }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(dag_execution_batches(4, &[(0,2),(1,2),(2,3)]), Some(vec![vec![0,1], vec![2], vec![3]])); assert_eq!(dag_execution_batches(2, &[(0,1),(1,0)]), None); } }"#
    ),
    task!(
        "rv99h_038_zero_one_bfs",
        "graph_algos",
        "Find shortest distance from `src` to every node in a directed graph with edge weights restricted to `{0, 1}` using a `VecDeque`.",
        "pub fn zero_one_bfs(n: usize, edges: &[(usize, usize, u8)], src: usize) -> Vec<Option<usize>>",
        r#"use std::collections::VecDeque;

pub fn zero_one_bfs(n: usize, edges: &[(usize, usize, u8)], src: usize) -> Vec<Option<usize>> {
    let mut dist: Vec<Option<usize>> = vec![None; n];
    if src >= n {
        return dist;
    }
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for &(u, v, w) in edges {
        if u < n && v < n && w <= 1 {
            adj[u].push((v, usize::from(w)));
        }
    }
    let mut dq: VecDeque<usize> = VecDeque::new();
    dist[src] = Some(0);
    dq.push_front(src);

    while let Some(u) = dq.pop_front() {
        let du: usize = dist[u].unwrap();
        for &(v, w) in &adj[u] {
            let cand: usize = du + w;
            if dist[v].is_none_or(|dv| cand < dv) {
                dist[v] = Some(cand);
                if w == 0 {
                    dq.push_front(v);
                } else {
                    dq.push_back(v);
                }
            }
        }
    }
    dist
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(zero_one_bfs(4, &[(0,1,1),(1,2,0),(0,3,1),(3,2,1)], 0), vec![Some(0), Some(1), Some(1), Some(1)]); } }"#
    ),
    task!(
        "rv99h_039_multi_source_grid_bfs",
        "graph_algos",
        "On a rectangular grid of `b'.'` passable, `b'#'` wall, and `b'S'` source cells, compute the minimum Manhattan step distance to any `S` (`None` if unreachable or wall) using `checked_add_signed`.",
        "pub fn multi_source_grid_dist(grid: &[&[u8]]) -> Vec<Vec<Option<usize>>>",
        r#"use std::collections::VecDeque;

pub fn multi_source_grid_dist(grid: &[&[u8]]) -> Vec<Vec<Option<usize>>> {
    let h: usize = grid.len();
    if h == 0 {
        return Vec::new();
    }
    let w: usize = grid[0].len();
    let mut dist: Vec<Vec<Option<usize>>> = vec![vec![None; w]; h];
    let mut q: VecDeque<(usize, usize)> = VecDeque::new();
    for r in 0..h {
        for c in 0..w {
            if grid[r].get(c).copied() == Some(b'S') {
                dist[r][c] = Some(0);
                q.push_back((r, c));
            }
        }
    }
    const DIRS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    while let Some((r, c)) = q.pop_front() {
        let d: usize = dist[r][c].unwrap();
        for (dr, dc) in DIRS {
            let Some(nr) = r.checked_add_signed(dr) else { continue };
            let Some(nc) = c.checked_add_signed(dc) else { continue };
            if nr < h && nc < w && grid[nr][nc] != b'#' && dist[nr][nc].is_none() {
                dist[nr][nc] = Some(d + 1);
                q.push_back((nr, nc));
            }
        }
    }
    dist
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let g: &[&[u8]] = &[b"S.#", b"...", b"#.."]; let d = multi_source_grid_dist(g); assert_eq!(d[0][2], None); assert_eq!(d[1][2], Some(3)); assert_eq!(d[2][0], None); } }"##
    ),
    task!(
        "rv99h_040_edmonds_karp_flow",
        "graph_algos",
        "Compute maximum `source`-to-`sink` flow on a directed capacity network `(u, v, cap)` with `n` vertices using Edmonds-Karp.",
        "pub fn max_flow(n: usize, edges: &[(usize, usize, u64)], source: usize, sink: usize) -> u64",
        r#"use std::collections::VecDeque;

pub fn max_flow(n: usize, edges: &[(usize, usize, u64)], source: usize, sink: usize) -> u64 {
    if source >= n || sink >= n || source == sink {
        return 0;
    }
    let mut cap: Vec<Vec<u64>> = vec![vec![0; n]; n];
    for &(u, v, c) in edges {
        if u < n && v < n {
            cap[u][v] += c;
        }
    }
    let mut flow: u64 = 0;
    loop {
        let mut parent: Vec<Option<usize>> = vec![None; n];
        let mut q: VecDeque<usize> = VecDeque::new();
        parent[source] = Some(source);
        q.push_back(source);
        while let Some(u) = q.pop_front() {
            if u == sink {
                break;
            }
            for v in 0..n {
                if parent[v].is_none() && cap[u][v] > 0 {
                    parent[v] = Some(u);
                    q.push_back(v);
                }
            }
        }
        if parent[sink].is_none() {
            break;
        }
        let mut push: u64 = u64::MAX;
        let mut v: usize = sink;
        while v != source {
            let u: usize = parent[v].unwrap();
            push = push.min(cap[u][v]);
            v = u;
        }
        let mut cur: usize = sink;
        while cur != source {
            let u: usize = parent[cur].unwrap();
            cap[u][cur] -= push;
            cap[cur][u] += push;
            cur = u;
        }
        flow += push;
    }
    flow
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_flow(4, &[(0,1,3),(0,2,2),(1,2,1),(1,3,2),(2,3,4)], 0, 3), 5); } }"#
    ),
    task!(
        "rv99h_041_two_heap_streaming_median",
        "collections_order",
        "After inserting each value in `stream`, emit the running lower-median (`(n - 1) / 2`-th smallest element) using a max-heap and a `Reverse` min-heap.",
        "pub fn streaming_lower_medians(stream: &[i64]) -> Vec<i64>",
        r#"use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub fn streaming_lower_medians(stream: &[i64]) -> Vec<i64> {
    let mut lo: BinaryHeap<i64> = BinaryHeap::new();
    let mut hi: BinaryHeap<Reverse<i64>> = BinaryHeap::new();
    let mut out: Vec<i64> = Vec::with_capacity(stream.len());

    for &x in stream {
        if lo.peek().is_none_or(|&top| x <= top) {
            lo.push(x);
        } else {
            hi.push(Reverse(x));
        }
        if lo.len() > hi.len() + 1 {
            if let Some(v) = lo.pop() {
                hi.push(Reverse(v));
            }
        } else if hi.len() > lo.len() {
            if let Some(Reverse(v)) = hi.pop() {
                lo.push(v);
            }
        }
        if let Some(&med) = lo.peek() {
            out.push(med);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(streaming_lower_medians(&[5, 15, 1, 3, 8]), vec![5, 5, 5, 3, 5]); } }"#
    ),
    task!(
        "rv99h_042_task_cooldown_heap",
        "collections_order",
        "Given task labels and identical-task cooldown `cooldown`, return the minimum total intervals required to complete every task using a max-heap.",
        "pub fn min_cooldown_slots(tasks: &[char], cooldown: usize) -> usize",
        r#"use std::collections::{BinaryHeap, HashMap};

pub fn min_cooldown_slots(tasks: &[char], cooldown: usize) -> usize {
    if tasks.is_empty() {
        return 0;
    }
    let mut counts: HashMap<char, usize> = HashMap::new();
    for &t in tasks {
        *counts.entry(t).or_insert(0) += 1;
    }
    let mut heap: BinaryHeap<usize> = counts.into_values().collect();
    let mut time: usize = 0;
    while !heap.is_empty() {
        let mut next: Vec<usize> = Vec::new();
        let cycle: usize = cooldown + 1;
        let mut ran: usize = 0;
        for _ in 0..cycle {
            if let Some(c) = heap.pop() {
                if c > 1 {
                    next.push(c - 1);
                }
                ran += 1;
            }
        }
        for c in next {
            heap.push(c);
        }
        time += if heap.is_empty() { ran } else { cycle };
    }
    time
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(min_cooldown_slots(&['A','A','A','B','B','B'], 2), 8); assert_eq!(min_cooldown_slots(&['A','A','B'], 0), 3); } }"#
    ),
    task!(
        "rv99h_043_fenwick_bit_ops",
        "collections_order",
        "Execute point-add (`(true, idx, delta, 0)`) and inclusive range-sum queries (`(false, l, r, 0)`) over an `n`-element Fenwick Tree initialized to zeros.",
        "pub fn run_fenwick_queries(n: usize, ops: &[(bool, usize, i64, usize)]) -> Vec<i64>",
        r#"pub fn run_fenwick_queries(n: usize, ops: &[(bool, usize, i64, usize)]) -> Vec<i64> {
    let mut bit: Vec<i64> = vec![0; n + 1];
    let add = |tree: &mut [i64], mut i: usize, delta: i64| {
        if i >= n {
            return;
        }
        i += 1;
        while i < tree.len() {
            tree[i] += delta;
            i += i & i.wrapping_neg();
        }
    };
    let prefix = |tree: &[i64], mut i: usize| -> i64 {
        let mut s: i64 = 0;
        i = i.min(n);
        while i > 0 {
            s += tree[i];
            i -= i & i.wrapping_neg();
        }
        s
    };
    let mut out: Vec<i64> = Vec::new();
    for &(is_add, a, b, c) in ops {
        if is_add {
            add(&mut bit, a, b);
        } else {
            let r: usize = c.min(n.saturating_sub(1));
            if a <= r && n > 0 {
                out.push(prefix(&bit, r + 1) - prefix(&bit, a));
            } else {
                out.push(0);
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let res = run_fenwick_queries(5, &[(true, 1, 10, 0), (true, 3, 5, 0), (false, 0, 0, 3), (false, 2, 0, 4)]); assert_eq!(res, vec![15, 5]); } }"#
    ),
    task!(
        "rv99h_044_segtree_range_min",
        "collections_order",
        "Execute point updates (`Err((idx, val))`) and half-open `[l, r)` range minimum queries (`Ok((l, r))`) over initial values `init`.",
        "pub fn run_rmq_ops(init: &[i64], ops: &[Result<(usize, usize), (usize, i64)>]) -> Vec<Option<i64>>",
        r#"pub fn run_rmq_ops(
    init: &[i64],
    ops: &[Result<(usize, usize), (usize, i64)>],
) -> Vec<Option<i64>> {
    let n: usize = init.len();
    let mut tree: Vec<i64> = vec![i64::MAX; 2 * n];
    if n > 0 {
        tree[n..2 * n].copy_from_slice(init);
        for i in (1..n).rev() {
            tree[i] = tree[2 * i].min(tree[2 * i + 1]);
        }
    }
    let mut out: Vec<Option<i64>> = Vec::new();
    for op in ops {
        match *op {
            Err((idx, val)) => {
                if idx < n {
                    let mut p: usize = idx + n;
                    tree[p] = val;
                    while p > 1 {
                        p >>= 1;
                        tree[p] = tree[2 * p].min(tree[2 * p + 1]);
                    }
                }
            }
            Ok((mut l, mut r)) => {
                r = r.min(n);
                if l >= r || n == 0 {
                    out.push(None);
                    continue;
                }
                l += n;
                r += n;
                let mut best: i64 = i64::MAX;
                while l < r {
                    if l & 1 == 1 {
                        best = best.min(tree[l]);
                        l += 1;
                    }
                    if r & 1 == 1 {
                        r -= 1;
                        best = best.min(tree[r]);
                    }
                    l >>= 1;
                    r >>= 1;
                }
                out.push(Some(best));
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let res = run_rmq_ops(&[5, 2, 8, 1], &[Ok((0, 3)), Err((1, 10)), Ok((0, 3))]); assert_eq!(res, vec![Some(2), Some(5)]); } }"#
    ),
    task!(
        "rv99h_045_histogram_largest_rect",
        "collections_order",
        "Compute the maximum rectangular area inside a histogram of bar heights using a monotonic increasing stack and `u64` multiplication.",
        "pub fn largest_histogram_rect(heights: &[u64]) -> u64",
        r#"pub fn largest_histogram_rect(heights: &[u64]) -> u64 {
    let mut stack: Vec<usize> = Vec::new();
    let mut best: u64 = 0;
    for i in 0..=heights.len() {
        let cur: u64 = if i == heights.len() { 0 } else { heights[i] };
        while let Some(&top) = stack.last() {
            if heights[top] < cur {
                break;
            }
            stack.pop();
            let h: u64 = heights[top];
            let width: u64 = match stack.last() {
                Some(&prev) => (i - prev - 1) as u64,
                None => i as u64,
            };
            best = best.max(h * width);
        }
        stack.push(i);
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(largest_histogram_rect(&[2, 1, 5, 6, 2, 3]), 10); assert_eq!(largest_histogram_rect(&[]), 0); } }"#
    ),
    task!(
        "rv99h_046_trapping_rain_2p",
        "collections_order",
        "Calculate total rainwater trapped between elevation bars in O(N) time and O(1) extra space.",
        "pub fn trapped_rainwater(heights: &[u64]) -> u64",
        r#"pub fn trapped_rainwater(heights: &[u64]) -> u64 {
    if heights.len() < 3 {
        return 0;
    }
    let mut l: usize = 0;
    let mut r: usize = heights.len() - 1;
    let mut lmax: u64 = 0;
    let mut rmax: u64 = 0;
    let mut water: u64 = 0;
    while l < r {
        if heights[l] <= heights[r] {
            lmax = lmax.max(heights[l]);
            water += lmax - heights[l];
            l += 1;
        } else {
            rmax = rmax.max(heights[r]);
            water += rmax - heights[r];
            r -= 1;
        }
    }
    water
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(trapped_rainwater(&[0,1,0,2,1,0,1,3,2,1,2,1]), 6); } }"#
    ),
    task!(
        "rv99h_047_knapsack_01_items",
        "dynamic_programming",
        "Solve 0/1 knapsack for `(weight, value)` items within `cap` returning `(max_value, selected_indices_ascending)`.",
        "pub fn knapsack_01_reconstruct(items: &[(usize, u64)], cap: usize) -> (u64, Vec<usize>)",
        r#"pub fn knapsack_01_reconstruct(items: &[(usize, u64)], cap: usize) -> (u64, Vec<usize>) {
    let n: usize = items.len();
    let mut dp: Vec<Vec<u64>> = vec![vec![0; cap + 1]; n + 1];
    for i in 1..=n {
        let (w, v) = items[i - 1];
        for c in 0..=cap {
            dp[i][c] = dp[i - 1][c];
            if w <= c {
                dp[i][c] = dp[i][c].max(dp[i - 1][c - w] + v);
            }
        }
    }
    let mut chosen: Vec<usize> = Vec::new();
    let mut c: usize = cap;
    for i in (1..=n).rev() {
        if dp[i][c] != dp[i - 1][c] {
            chosen.push(i - 1);
            c -= items[i - 1].0;
        }
    }
    chosen.reverse();
    (dp[n][cap], chosen)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let (val, ids) = knapsack_01_reconstruct(&[(2, 3), (3, 4), (4, 5), (5, 8)], 5); assert_eq!(val, 8); assert_eq!(ids, vec![3]); } }"#
    ),
    task!(
        "rv99h_048_lis_nlogn_values",
        "dynamic_programming",
        "Return a longest strictly increasing subsequence of `nums` in O(N log N) time.",
        "pub fn longest_increasing_subseq(nums: &[i64]) -> Vec<i64>",
        r#"pub fn longest_increasing_subseq(nums: &[i64]) -> Vec<i64> {
    if nums.is_empty() {
        return Vec::new();
    }
    let mut tails: Vec<usize> = Vec::new();
    let mut prev: Vec<Option<usize>> = vec![None; nums.len()];
    for (i, &x) in nums.iter().enumerate() {
        let pos: usize = tails.partition_point(|&idx| nums[idx] < x);
        if pos > 0 {
            prev[i] = Some(tails[pos - 1]);
        }
        if pos == tails.len() {
            tails.push(i);
        } else {
            tails[pos] = i;
        }
    }
    let mut out: Vec<i64> = Vec::new();
    let mut cur: Option<usize> = tails.last().copied();
    while let Some(idx) = cur {
        out.push(nums[idx]);
        cur = prev[idx];
    }
    out.reverse();
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let sub = longest_increasing_subseq(&[10, 9, 2, 5, 3, 7, 101, 18]); assert_eq!(sub.len(), 4); assert!(sub.windows(2).all(|w| w[0] < w[1])); } }"#
    ),
    task!(
        "rv99h_049_lcs_reconstruct_chars",
        "dynamic_programming",
        "Return a longest common subsequence `String` of `a` and `b` over Unicode `char`s.",
        "pub fn lcs_string(a: &str, b: &str) -> String",
        r#"pub fn lcs_string(a: &str, b: &str) -> String {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let m: usize = ac.len();
    let n: usize = bc.len();
    let mut dp: Vec<Vec<usize>> = vec![vec![0; n + 1]; m + 1];
    for i in 1..=m {
        for j in 1..=n {
            dp[i][j] = if ac[i - 1] == bc[j - 1] {
                dp[i - 1][j - 1] + 1
            } else {
                dp[i - 1][j].max(dp[i][j - 1])
            };
        }
    }
    let mut rev: Vec<char> = Vec::with_capacity(dp[m][n]);
    let (mut i, mut j) = (m, n);
    while i > 0 && j > 0 {
        if ac[i - 1] == bc[j - 1] {
            rev.push(ac[i - 1]);
            i -= 1;
            j -= 1;
        } else if dp[i - 1][j] >= dp[i][j - 1] {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    rev.into_iter().rev().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(lcs_string("ABCBDAB", "BDCABA").len(), 4); assert_eq!(lcs_string("αβγ", "αγ"), "αγ"); } }"#
    ),
    task!(
        "rv99h_050_word_break_space",
        "dynamic_programming",
        "Segment `s` into space-separated dictionary words from `dict` if possible; return `None` otherwise.",
        "pub fn segment_into_words(s: &str, dict: &[&str]) -> Option<String>",
        r#"use std::collections::HashSet;

pub fn segment_into_words(s: &str, dict: &[&str]) -> Option<String> {
    let words: HashSet<&str> = dict.iter().copied().collect();
    let n: usize = s.len();
    let mut prev_cut: Vec<Option<usize>> = vec![None; n + 1];
    for end in 1..=n {
        if !s.is_char_boundary(end) {
            continue;
        }
        for start in 0..end {
            if !s.is_char_boundary(start) {
                continue;
            }
            if (start == 0 || prev_cut[start].is_some()) && words.contains(&s[start..end]) {
                prev_cut[end] = Some(start);
                break;
            }
        }
    }
    let mut parts: Vec<&str> = Vec::new();
    let mut cur: usize = n;
    while cur > 0 {
        let start: usize = prev_cut[cur]?;
        parts.push(&s[start..cur]);
        cur = start;
    }
    parts.reverse();
    Some(parts.join(" "))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(segment_into_words("rustlangfast", &["rust", "lang", "fast"]), Some("rust lang fast".into())); assert_eq!(segment_into_words("rustxyz", &["rust"]), None); } }"#
    ),
    task!(
        "rv99h_051_held_karp_tsp",
        "dynamic_programming",
        "Find the minimum round-trip tour cost visiting all `n` nodes starting at node `0` (`cost[u][v] = None` if absent; `1 <= n <= 14`).",
        "pub fn min_tsp_tour(cost: &[Vec<Option<u64>>]) -> Option<u64>",
        r#"pub fn min_tsp_tour(cost: &[Vec<Option<u64>>]) -> Option<u64> {
    let n: usize = cost.len();
    if n == 0 || n > 14 {
        return None;
    }
    if n == 1 {
        return cost[0][0].or(Some(0));
    }
    let full: usize = (1usize << n) - 1;
    let mut dp: Vec<Vec<Option<u64>>> = vec![vec![None; n]; 1usize << n];
    dp[1][0] = Some(0);
    for mask in 1..=full {
        for u in 0..n {
            let Some(cur) = dp[mask][u] else { continue };
            for v in 0..n {
                if (mask & (1usize << v)) != 0 {
                    continue;
                }
                let Some(w) = cost[u][v] else { continue };
                let nmask: usize = mask | (1usize << v);
                let cand: u64 = cur + w;
                if dp[nmask][v].is_none_or(|old| cand < old) {
                    dp[nmask][v] = Some(cand);
                }
            }
        }
    }
    let mut best: Option<u64> = None;
    for u in 1..n {
        if let (Some(d), Some(back)) = (dp[full][u], cost[u][0]) {
            let cand: u64 = d + back;
            if best.is_none_or(|b| cand < b) {
                best = Some(cand);
            }
        }
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let c = vec![vec![Some(0), Some(10), Some(15), Some(20)], vec![Some(10), Some(0), Some(35), Some(25)], vec![Some(15), Some(35), Some(0), Some(30)], vec![Some(20), Some(25), Some(30), Some(0)]]; assert_eq!(min_tsp_tour(&c), Some(80)); } }"#
    ),
    task!(
        "rv99h_052_weighted_job_schedule",
        "dynamic_programming",
        "Given half-open jobs `(start, end, profit)`, return the maximum non-overlapping total profit using binary search DP.",
        "pub fn max_job_profit(jobs: &[(u64, u64, u64)]) -> u64",
        r#"pub fn max_job_profit(jobs: &[(u64, u64, u64)]) -> u64 {
    let mut sorted: Vec<(u64, u64, u64)> = jobs
        .iter()
        .copied()
        .filter(|&(s, e, _)| s < e)
        .collect();
    sorted.sort_by_key(|&(_, e, _)| e);
    let n: usize = sorted.len();
    if n == 0 {
        return 0;
    }
    let mut dp: Vec<u64> = vec![0; n + 1];
    for i in 0..n {
        let (s, _e, p) = sorted[i];
        let prev_cnt: usize = sorted[..i].partition_point(|&(_, pe, _)| pe <= s);
        dp[i + 1] = dp[i].max(dp[prev_cnt] + p);
    }
    dp[n]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(max_job_profit(&[(1,3,50),(2,4,10),(3,5,40),(3,6,70)]), 120); } }"#
    ),
    task!(
        "rv99h_053_min_meeting_rooms",
        "intervals",
        "Given half-open intervals `(start, end)`, return the minimum number of rooms needed simultaneously.",
        "pub fn min_concurrent_rooms(intervals: &[(i64, i64)]) -> usize",
        r#"pub fn min_concurrent_rooms(intervals: &[(i64, i64)]) -> usize {
    let mut events: Vec<(i64, i8)> = Vec::with_capacity(intervals.len() * 2);
    for &(s, e) in intervals {
        if s < e {
            events.push((s, 1));
            events.push((e, -1));
        }
    }
    // End events (-1) sort before start events (+1) at equal timestamps.
    events.sort_unstable();
    let mut active: i64 = 0;
    let mut peak: i64 = 0;
    for (_, delta) in events {
        active += i64::from(delta);
        peak = peak.max(active);
    }
    peak as usize
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(min_concurrent_rooms(&[(0, 30), (5, 10), (15, 20)]), 2); assert_eq!(min_concurrent_rooms(&[(0, 5), (5, 10)]), 1); } }"#
    ),
    task!(
        "rv99h_054_skyline_contour",
        "intervals",
        "Compute key points `(x, height)` of the 2D skyline formed by buildings `(left, right, height)`.",
        "pub fn skyline_keypoints(buildings: &[(i64, i64, u64)]) -> Vec<(i64, u64)>",
        r#"use std::collections::BTreeMap;

pub fn skyline_keypoints(buildings: &[(i64, i64, u64)]) -> Vec<(i64, u64)> {
    let mut events: Vec<(i64, i8, u64)> = Vec::new();
    for &(l, r, h) in buildings {
        if l < r && h > 0 {
            events.push((l, 0, h));
            events.push((r, 1, h));
        }
    }
    events.sort_by(|a, b| {
        a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| {
            if a.1 == 0 { b.2.cmp(&a.2) } else { a.2.cmp(&b.2) }
        })
    });
    let mut active: BTreeMap<u64, usize> = BTreeMap::new();
    active.insert(0, 1);
    let mut out: Vec<(i64, u64)> = Vec::new();
    let mut prev_h: u64 = 0;
    for (x, kind, h) in events {
        if kind == 0 {
            *active.entry(h).or_insert(0) += 1;
        } else if let Some(cnt) = active.get_mut(&h) {
            *cnt -= 1;
            if *cnt == 0 {
                active.remove(&h);
            }
        }
        let max_h: u64 = *active.keys().next_back().unwrap_or(&0);
        if max_h != prev_h {
            if let Some(last) = out.last_mut()
                && last.0 == x
            {
                last.1 = max_h;
            } else {
                out.push((x, max_h));
            }
            prev_h = max_h;
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(skyline_keypoints(&[(2,9,10),(3,7,15),(5,12,12)]), vec![(2,10),(3,15),(7,12),(12,0)]); } }"#
    ),
    task!(
        "rv99h_055_split_array_min_max_sum",
        "collections_order",
        "Split positive weights into at most `k` contiguous non-empty subarrays minimizing the largest subarray sum.",
        "pub fn min_max_partition_sum(weights: &[u64], k: usize) -> Option<u64>",
        r#"pub fn min_max_partition_sum(weights: &[u64], k: usize) -> Option<u64> {
    if weights.is_empty() || k == 0 {
        return None;
    }
    let mut lo: u64 = *weights.iter().max()?;
    let mut hi: u64 = weights.iter().try_fold(0u64, |acc, &w| acc.checked_add(w))?;
    let mut ans: u64 = hi;
    while lo <= hi {
        let mid: u64 = lo + (hi - lo) / 2;
        let mut parts: usize = 1;
        let mut cur: u64 = 0;
        for &w in weights {
            if cur + w > mid {
                parts += 1;
                cur = w;
            } else {
                cur += w;
            }
        }
        if parts <= k {
            ans = mid;
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }
    Some(ans)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(min_max_partition_sum(&[7,2,5,10,8], 2), Some(18)); } }"#
    ),
    task!(
        "rv99h_056_count_inversions_u64",
        "collections_order",
        "Count the exact number of inversions `i < j` with `nums[i] > nums[j]` in O(N log N) time.",
        "pub fn count_inversions(nums: &[i64]) -> u64",
        r#"pub fn count_inversions(nums: &[i64]) -> u64 {
    let mut work: Vec<i64> = nums.to_vec();
    let mut scratch: Vec<i64> = vec![0; nums.len()];
    fn sort_count(arr: &mut [i64], buf: &mut [i64]) -> u64 {
        let n: usize = arr.len();
        if n <= 1 {
            return 0;
        }
        let mid: usize = n / 2;
        let mut inv: u64 = sort_count(&mut arr[..mid], &mut buf[..mid])
            + sort_count(&mut arr[mid..], &mut buf[mid..]);
        let (mut i, mut j, mut k) = (0usize, mid, 0usize);
        while i < mid && j < n {
            if arr[i] <= arr[j] {
                buf[k] = arr[i];
                i += 1;
            } else {
                buf[k] = arr[j];
                inv += (mid - i) as u64;
                j += 1;
            }
            k += 1;
        }
        while i < mid {
            buf[k] = arr[i];
            i += 1;
            k += 1;
        }
        while j < n {
            buf[k] = arr[j];
            j += 1;
            k += 1;
        }
        arr.copy_from_slice(&buf[..n]);
        inv
    }
    sort_count(&mut work, &mut scratch)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(count_inversions(&[2, 4, 1, 3, 5]), 3); assert_eq!(count_inversions(&[5, 4, 3, 2, 1]), 10); } }"#
    ),
    task!(
        "rv99h_057_lfu_cache_sim",
        "collections_order",
        "Simulate an LFU cache (`Put(k, v)`, `Get(k) -> Option<i64>`) of capacity `cap`, evicting least-frequently-used (tie-breaking by least-recently-used).",
        "#[derive(Clone, Copy)]\npub enum LfuOp { Put(u64, i64), Get(u64) }\npub fn simulate_lfu(cap: usize, ops: &[LfuOp]) -> Vec<Option<i64>>",
        r#"use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy)]
pub enum LfuOp { Put(u64, i64), Get(u64) }

pub fn simulate_lfu(cap: usize, ops: &[LfuOp]) -> Vec<Option<i64>> {
    let mut vals: HashMap<u64, (i64, usize)> = HashMap::new();
    let mut buckets: HashMap<usize, VecDeque<u64>> = HashMap::new();
    let mut min_freq: usize = 0;
    let mut out: Vec<Option<i64>> = Vec::new();

    let touch = |k: u64,
                 vals: &mut HashMap<u64, (i64, usize)>,
                 buckets: &mut HashMap<usize, VecDeque<u64>>,
                 min_freq: &mut usize| {
        if let Some((_, freq)) = vals.get_mut(&k) {
            let old_f: usize = *freq;
            if let Some(q) = buckets.get_mut(&old_f) {
                if let Some(pos) = q.iter().position(|&x| x == k) {
                    q.remove(pos);
                }
                if q.is_empty() && *min_freq == old_f {
                    *min_freq += 1;
                }
            }
            *freq += 1;
            buckets.entry(*freq).or_default().push_back(k);
        }
    };

    for &op in ops {
        match op {
            LfuOp::Get(k) => {
                if let Some(&(v, _)) = vals.get(&k) {
                    touch(k, &mut vals, &mut buckets, &mut min_freq);
                    out.push(Some(v));
                } else {
                    out.push(None);
                }
            }
            LfuOp::Put(k, v) => {
                if cap == 0 {
                    continue;
                }
                if let Some((slot, _)) = vals.get_mut(&k) {
                    *slot = v;
                    touch(k, &mut vals, &mut buckets, &mut min_freq);
                    continue;
                }
                if vals.len() == cap
                    && let Some(q) = buckets.get_mut(&min_freq)
                    && let Some(evict) = q.pop_front()
                {
                    vals.remove(&evict);
                }
                vals.insert(k, (v, 1));
                buckets.entry(1).or_default().push_back(k);
                min_freq = 1;
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let res = simulate_lfu(2, &[LfuOp::Put(1,10), LfuOp::Put(2,20), LfuOp::Get(1), LfuOp::Put(3,30), LfuOp::Get(2), LfuOp::Get(3)]); assert_eq!(res, vec![Some(10), None, Some(30)]); } }"#
    ),
    task!(
        "rv99h_058_circuit_breaker_fsm",
        "state_machine",
        "Drive a deterministic circuit breaker FSM (`Closed`, `Open`, `HalfOpen`) through `Success`, `Failure`, and `AdvanceTime(dt_ms)` events.",
        "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum BreakerState { Closed, Open, HalfOpen }\n#[derive(Debug, Clone, Copy)]\npub enum BreakerEvent { Success, Failure, Tick(u64) }\npub fn reduce_breaker(failure_threshold: u32, cooldown_ms: u64, events: &[BreakerEvent]) -> Vec<BreakerState>",
        r#"#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakerState { Closed, Open, HalfOpen }

#[derive(Debug, Clone, Copy)]
pub enum BreakerEvent { Success, Failure, Tick(u64) }

pub fn reduce_breaker(
    failure_threshold: u32,
    cooldown_ms: u64,
    events: &[BreakerEvent],
) -> Vec<BreakerState> {
    let thresh: u32 = failure_threshold.max(1);
    let mut state: BreakerState = BreakerState::Closed;
    let mut fails: u32 = 0;
    let mut elapsed_open: u64 = 0;
    let mut trace: Vec<BreakerState> = Vec::with_capacity(events.len());

    for &ev in events {
        match (state, ev) {
            (BreakerState::Closed, BreakerEvent::Success) => fails = 0,
            (BreakerState::Closed, BreakerEvent::Failure) => {
                fails += 1;
                if fails >= thresh {
                    state = BreakerState::Open;
                    elapsed_open = 0;
                }
            }
            (BreakerState::Open, BreakerEvent::Tick(dt)) => {
                elapsed_open = elapsed_open.saturating_add(dt);
                if elapsed_open >= cooldown_ms {
                    state = BreakerState::HalfOpen;
                }
            }
            (BreakerState::HalfOpen, BreakerEvent::Success) => {
                state = BreakerState::Closed;
                fails = 0;
            }
            (BreakerState::HalfOpen, BreakerEvent::Failure) => {
                state = BreakerState::Open;
                elapsed_open = 0;
            }
            _ => {}
        }
        trace.push(state);
    }
    trace
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let tr = reduce_breaker(2, 100, &[BreakerEvent::Failure, BreakerEvent::Failure, BreakerEvent::Tick(100), BreakerEvent::Success]); assert_eq!(tr, vec![BreakerState::Closed, BreakerState::Open, BreakerState::HalfOpen, BreakerState::Closed]); } }"#
    ),
    task!(
        "rv99h_059_tx_lock_manager_fsm",
        "state_machine",
        "Simulate lock acquisition/release (`AcquireShared(tx, key)`, `AcquireExclusive(tx, key)`, `ReleaseAll(tx)`) returning `true` when granted and `false` on conflict.",
        "#[derive(Clone, Copy)]\npub enum LockOp { AcquireShared(u32, u32), AcquireExclusive(u32, u32), ReleaseAll(u32) }\npub fn simulate_locks(ops: &[LockOp]) -> Vec<bool>",
        r#"use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy)]
pub enum LockOp { AcquireShared(u32, u32), AcquireExclusive(u32, u32), ReleaseAll(u32) }

enum LockHold {
    Shared(BTreeSet<u32>),
    Exclusive(u32),
}

pub fn simulate_locks(ops: &[LockOp]) -> Vec<bool> {
    let mut locks: HashMap<u32, LockHold> = HashMap::new();
    let mut out: Vec<bool> = Vec::new();
    for &op in ops {
        match op {
            LockOp::AcquireShared(tx, key) => {
                let ok: bool = match locks.get_mut(&key) {
                    None => {
                        let mut set: BTreeSet<u32> = BTreeSet::new();
                        set.insert(tx);
                        locks.insert(key, LockHold::Shared(set));
                        true
                    }
                    Some(LockHold::Shared(set)) => {
                        set.insert(tx);
                        true
                    }
                    Some(LockHold::Exclusive(owner)) => *owner == tx,
                };
                out.push(ok);
            }
            LockOp::AcquireExclusive(tx, key) => {
                let ok: bool = match locks.get(&key) {
                    None => {
                        locks.insert(key, LockHold::Exclusive(tx));
                        true
                    }
                    Some(LockHold::Exclusive(owner)) => *owner == tx,
                    Some(LockHold::Shared(set)) => {
                        if set.len() == 1 && set.contains(&tx) {
                            locks.insert(key, LockHold::Exclusive(tx));
                            true
                        } else {
                            false
                        }
                    }
                };
                out.push(ok);
            }
            LockOp::ReleaseAll(tx) => {
                locks.retain(|_, hold| match hold {
                    LockHold::Exclusive(owner) => *owner != tx,
                    LockHold::Shared(set) => {
                        set.remove(&tx);
                        !set.is_empty()
                    }
                });
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let res = simulate_locks(&[LockOp::AcquireShared(1, 9), LockOp::AcquireExclusive(2, 9), LockOp::AcquireExclusive(1, 9), LockOp::ReleaseAll(1), LockOp::AcquireExclusive(2, 9)]); assert_eq!(res, vec![true, false, true, true]); } }"#
    ),
    task!(
        "rv99h_060_undo_redo_editor",
        "state_machine",
        "Apply `Append(String)`, `Undo`, and `Redo` operations over an initially empty buffer; any `Append` after `Undo` clears the redo branch.",
        "pub enum EditCmd { Append(String), Undo, Redo }\npub fn apply_edit_history(cmds: &[EditCmd]) -> String",
        r#"pub enum EditCmd { Append(String), Undo, Redo }

pub fn apply_edit_history(cmds: &[EditCmd]) -> String {
    let mut history: Vec<String> = vec![String::new()];
    let mut cursor: usize = 0;
    for cmd in cmds {
        match cmd {
            EditCmd::Append(text) => {
                history.truncate(cursor + 1);
                let mut next: String = history[cursor].clone();
                next.push_str(text);
                history.push(next);
                cursor += 1;
            }
            EditCmd::Undo => {
                cursor = cursor.saturating_sub(1);
            }
            EditCmd::Redo => {
                if cursor + 1 < history.len() {
                    cursor += 1;
                }
            }
        }
    }
    history[cursor].clone()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let cmds = [EditCmd::Append("a".into()), EditCmd::Append("b".into()), EditCmd::Undo, EditCmd::Append("c".into()), EditCmd::Redo]; assert_eq!(apply_edit_history(&cmds), "ac"); } }"#
    ),
    task!(
        "rv99h_061_a_star_grid",
        "graph_algos",
        "Find minimum movement cost from `(0, 0)` to `(h-1, w-1)` across non-negative cell entry costs (`None` = obstacle) using A* with 4-way steps.",
        "pub fn astar_grid_cost(grid: &[Vec<Option<u64>>]) -> Option<u64>",
        r#"use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub fn astar_grid_cost(grid: &[Vec<Option<u64>>]) -> Option<u64> {
    let h: usize = grid.len();
    if h == 0 || grid[0].is_empty() {
        return None;
    }
    let w: usize = grid[0].len();
    let start_cost: u64 = grid[0][0]?;
    let mut best: Vec<Vec<Option<u64>>> = vec![vec![None; w]; h];
    best[0][0] = Some(start_cost);
    let heur = |r: usize, c: usize| -> u64 { ((h - 1 - r) + (w - 1 - c)) as u64 };
    let mut pq: BinaryHeap<Reverse<(u64, u64, usize, usize)>> = BinaryHeap::new();
    pq.push(Reverse((start_cost + heur(0, 0), start_cost, 0, 0)));

    const DIRS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    while let Some(Reverse((_f, g, r, c))) = pq.pop() {
        if r + 1 == h && c + 1 == w {
            return Some(g);
        }
        if best[r][c].is_some_and(|cur| g > cur) {
            continue;
        }
        for (dr, dc) in DIRS {
            let Some(nr) = r.checked_add_signed(dr) else { continue };
            let Some(nc) = c.checked_add_signed(dc) else { continue };
            if nr >= h || nc >= w {
                continue;
            }
            let Some(step_cost) = grid[nr][nc] else { continue };
            let ng: u64 = g + step_cost;
            if best[nr][nc].is_none_or(|cur| ng < cur) {
                best[nr][nc] = Some(ng);
                pq.push(Reverse((ng + heur(nr, nc), ng, nr, nc)));
            }
        }
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let g = vec![vec![Some(1), None, Some(1)], vec![Some(2), Some(1), Some(3)], vec![None, Some(4), Some(1)]]; assert_eq!(astar_grid_cost(&g), Some(8)); } }"#
    ),
    task!(
        "rv99h_062_k_smallest_sum_pairs",
        "collections_order",
        "Return the `k` smallest pairs `(a[i], b[j])` ordered by ascending `a[i] + b[j]` from two ascending sorted slices `a` and `b`.",
        "pub fn k_smallest_sum_pairs(a: &[i64], b: &[i64], k: usize) -> Vec<(i64, i64)>",
        r#"use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub fn k_smallest_sum_pairs(a: &[i64], b: &[i64], k: usize) -> Vec<(i64, i64)> {
    if a.is_empty() || b.is_empty() || k == 0 {
        return Vec::new();
    }
    let mut heap: BinaryHeap<Reverse<(i64, usize, usize)>> = BinaryHeap::new();
    for (i, &va) in a.iter().take(k).enumerate() {
        heap.push(Reverse((va + b[0], i, 0)));
    }
    let mut out: Vec<(i64, i64)> = Vec::with_capacity(k.min(a.len() * b.len()));
    while out.len() < k
        && let Some(Reverse((_, i, j))) = heap.pop()
    {
        out.push((a[i], b[j]));
        if j + 1 < b.len() {
            heap.push(Reverse((a[i] + b[j + 1], i, j + 1)));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(k_smallest_sum_pairs(&[1, 7, 11], &[2, 4, 6], 3), vec![(1, 2), (1, 4), (1, 6)]); } }"#
    ),
    task!(
        "rv99h_063_blocked_grid_paths_mod",
        "dynamic_programming",
        "Count paths from `(0, 0)` to `(h-1, w-1)` moving only down or right, avoiding `true` blocked cells, modulo `1_000_000_007`.",
        "pub fn count_grid_paths_mod(blocked: &[Vec<bool>]) -> u64",
        r#"pub fn count_grid_paths_mod(blocked: &[Vec<bool>]) -> u64 {
    const MOD: u64 = 1_000_000_007;
    let h: usize = blocked.len();
    if h == 0 || blocked[0].is_empty() {
        return 0;
    }
    let w: usize = blocked[0].len();
    let mut dp: Vec<u64> = vec![0; w];
    for r in 0..h {
        for c in 0..w {
            if blocked[r][c] {
                dp[c] = 0;
            } else if r == 0 && c == 0 {
                dp[0] = 1;
            } else if c > 0 {
                dp[c] = (dp[c] + dp[c - 1]) % MOD;
            }
        }
    }
    dp[w - 1]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { let g = vec![vec![false, false, false], vec![false, true, false], vec![false, false, false]]; assert_eq!(count_grid_paths_mod(&g), 2); } }"#
    ),
    task!(
        "rv99h_064_sparse_table_gcd",
        "numeric_precision",
        "Preprocess `nums` into a sparse table and answer inclusive `[l, r]` range GCD queries in O(1) time per query (`None` if out of bounds).",
        "pub fn range_gcd_queries(nums: &[u64], queries: &[(usize, usize)]) -> Vec<Option<u64>>",
        r#"fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t: u64 = b;
        b = a % b;
        a = t;
    }
    a
}

pub fn range_gcd_queries(nums: &[u64], queries: &[(usize, usize)]) -> Vec<Option<u64>> {
    let n: usize = nums.len();
    if n == 0 {
        return vec![None; queries.len()];
    }
    let logs: usize = (usize::BITS - n.leading_zeros()) as usize;
    let mut st: Vec<Vec<u64>> = Vec::with_capacity(logs);
    st.push(nums.to_vec());
    for k in 1..logs {
        let step: usize = 1usize << (k - 1);
        let len: usize = n + 1 - (1usize << k);
        let mut row: Vec<u64> = Vec::with_capacity(len);
        for i in 0..len {
            row.push(gcd(st[k - 1][i], st[k - 1][i + step]));
        }
        st.push(row);
    }
    queries.iter().map(|&(l, r)| {
        if l > r || r >= n {
            return None;
        }
        let span: usize = r - l + 1;
        let k: usize = (usize::BITS - span.leading_zeros() - 1) as usize;
        Some(gcd(st[k][l], st[k][r + 1 - (1usize << k)]))
    }).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(range_gcd_queries(&[12, 18, 24, 9], &[(0, 2), (1, 3), (3, 1)]), vec![Some(6), Some(3), None]); } }"#
    ),
];
