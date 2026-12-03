//! Curated >=120 self-contained `std`-only Rust 2024 programming tasks with unit tests (`RUST-05`).
//! Strictly disjoint from the frozen 80-item `mens/data/rust_bench/items.v1.jsonl` held-out suite.

/// One curated standalone Rust 2024 problem + verified implementation + unit tests.
#[derive(Debug, Clone, Copy)]
pub struct CuratedRustTask {
    pub id: &'static str,
    pub family: &'static str,
    pub prompt: &'static str,
    pub signature: &'static str,
    pub impl_code: &'static str,
    pub test_code: &'static str,
}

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

/// Return all curated standalone Rust 2024 tasks (`>= 120` items across 12 domains).
pub fn curated_rust_2024_tasks() -> Vec<CuratedRustTask> {
    let mut all = Vec::with_capacity(128);
    all.extend_from_slice(MATH_AND_NUMBER_THEORY);
    all.extend_from_slice(SLICE_AND_WINDOW);
    all.extend_from_slice(STRING_AND_LEXING);
    all.extend_from_slice(INTERVAL_AND_RANGE);
    all.extend_from_slice(MAP_AND_GROUPING);
    all.extend_from_slice(STACK_AND_QUEUE);
    all.extend_from_slice(GRAPH_ALGORITHMS);
    all.extend_from_slice(DYNAMIC_PROGRAMMING);
    all.extend_from_slice(BIT_AND_ENCODING);
    all.extend_from_slice(ITERATOR_AND_TRAITS);
    all.extend_from_slice(ERROR_AND_VALIDATION);
    all.extend_from_slice(FORMAT_AND_PARSER);
    all
}

const MATH_AND_NUMBER_THEORY: &[CuratedRustTask] = &[
    task!(
        "rv98_001_lcm",
        "math_num",
        "Compute the least common multiple of two `u64` values using checked arithmetic, returning `None` on overflow. Define `lcm(0, _) == Some(0)` and `lcm(_, 0) == Some(0)`.",
        "pub fn checked_lcm(a: u64, b: u64) -> Option<u64>",
        r#"pub fn checked_lcm(a: u64, b: u64) -> Option<u64> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    let mut x = a;
    let mut y = b;
    while y != 0 {
        let r = x % y;
        x = y;
        y = r;
    }
    (a / x).checked_mul(b)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_lcm() { assert_eq!(checked_lcm(12, 18), Some(36)); assert_eq!(checked_lcm(0, 9), Some(0)); assert_eq!(checked_lcm(u64::MAX, 2), None); } }"#
    ),
    task!(
        "rv98_002_is_prime",
        "math_num",
        "Return `true` iff `n >= 2` is a prime integer using deterministic trial division.",
        "pub fn is_prime_u64(n: u64) -> bool",
        r#"pub fn is_prime_u64(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n % 2 == 0 || n % 3 == 0 {
        return false;
    }
    let mut i = 5u64;
    while i <= n / i {
        if n % i == 0 || n % (i + 2) == 0 {
            return false;
        }
        i += 6;
    }
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_prime() { assert!(!is_prime_u64(1)); assert!(is_prime_u64(2)); assert!(is_prime_u64(97)); assert!(!is_prime_u64(121)); } }"#
    ),
    task!(
        "rv98_003_prime_factors",
        "math_num",
        "Factorize `n` (`n >= 2`) into ascending `(prime, exponent)` pairs. Return an empty `Vec` for `n < 2`.",
        "pub fn prime_factorization(mut n: u64) -> Vec<(u64, u32)>",
        r#"pub fn prime_factorization(mut n: u64) -> Vec<(u64, u32)> {
    let mut factors = Vec::new();
    if n < 2 {
        return factors;
    }
    let mut d = 2u64;
    while d <= n / d {
        if n % d == 0 {
            let mut exp = 0u32;
            while n % d == 0 {
                n /= d;
                exp += 1;
            }
            factors.push((d, exp));
        }
        d += if d == 2 { 1 } else { 2 };
    }
    if n > 1 {
        factors.push((n, 1));
    }
    factors
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_pf() { assert_eq!(prime_factorization(360), vec![(2, 3), (3, 2), (5, 1)]); assert!(prime_factorization(1).is_empty()); } }"#
    ),
    task!(
        "rv98_004_sieve_primes",
        "math_num",
        "Return all prime numbers `<= limit` in ascending order using the Sieve of Eratosthenes.",
        "pub fn sieve_primes_up_to(limit: usize) -> Vec<usize>",
        r#"pub fn sieve_primes_up_to(limit: usize) -> Vec<usize> {
    if limit < 2 {
        return Vec::new();
    }
    let mut is_prime = vec![true; limit + 1];
    is_prime[0] = false;
    is_prime[1] = false;
    let mut p = 2usize;
    while p * p <= limit {
        if is_prime[p] {
            let mut m = p * p;
            while m <= limit {
                is_prime[m] = false;
                m += p;
            }
        }
        p += 1;
    }
    is_prime
        .into_iter()
        .enumerate()
        .filter_map(|(i, ok)| ok.then_some(i))
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_sieve() { assert_eq!(sieve_primes_up_to(20), vec![2, 3, 5, 7, 11, 13, 17, 19]); assert!(sieve_primes_up_to(1).is_empty()); } }"#
    ),
    task!(
        "rv98_005_mod_pow",
        "math_num",
        "Compute `(base^exp) mod modulus` using `u128` widening binary exponentiation. Return `0` when `modulus <= 1`.",
        "pub fn mod_pow(mut base: u64, mut exp: u64, modulus: u64) -> u64",
        r#"pub fn mod_pow(mut base: u64, mut exp: u64, modulus: u64) -> u64 {
    if modulus <= 1 {
        return 0;
    }
    let m = u128::from(modulus);
    let mut b = u128::from(base) % m;
    let mut acc = 1u128;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = (acc * b) % m;
        }
        b = (b * b) % m;
        exp >>= 1;
    }
    let _ = base;
    base = acc as u64;
    base
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mp() { assert_eq!(mod_pow(2, 10, 1000), 24); assert_eq!(mod_pow(7, 0, 13), 1); assert_eq!(mod_pow(5, 3, 1), 0); } }"#
    ),
    task!(
        "rv98_006_int_sqrt",
        "math_num",
        "Compute `floor(sqrt(n))` for any `u64` exactly without floating-point rounding error.",
        "pub fn floor_sqrt_u64(n: u64) -> u64",
        r#"pub fn floor_sqrt_u64(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut lo = 1u64;
    let mut hi = n.min(u32::MAX as u64);
    let mut ans = 1u64;
    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        if mid <= n / mid {
            ans = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    ans
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_sqrt() { assert_eq!(floor_sqrt_u64(0), 0); assert_eq!(floor_sqrt_u64(u64::MAX), u32::MAX as u64); assert_eq!(floor_sqrt_u64(15), 3); } }"#
    ),
    task!(
        "rv98_007_nck_checked",
        "math_num",
        "Compute the binomial coefficient `C(n, k)` returning `None` on overflow. Return `Some(0)` if `k > n`.",
        "pub fn checked_binomial(n: u64, k: u64) -> Option<u64>",
        r#"pub fn checked_binomial(n: u64, k: u64) -> Option<u64> {
    if k > n {
        return Some(0);
    }
    let k = k.min(n - k);
    let mut res = 1u128;
    for i in 1..=k {
        res = res.checked_mul(u128::from(n - k + i))? / u128::from(i);
    }
    u64::try_from(res).ok()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_bin() { assert_eq!(checked_binomial(10, 3), Some(120)); assert_eq!(checked_binomial(5, 7), Some(0)); assert_eq!(checked_binomial(100, 50), None); } }"#
    ),
    task!(
        "rv98_008_digit_root",
        "math_num",
        "Compute the repeated digital sum (digital root) of a non-negative `u64` integer in base 10.",
        "pub fn digital_root(n: u64) -> u64",
        r#"pub fn digital_root(n: u64) -> u64 {
    if n == 0 {
        0
    } else {
        1 + (n - 1) % 9
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_dr() { assert_eq!(digital_root(0), 0); assert_eq!(digital_root(9875), 2); assert_eq!(digital_root(18), 9); } }"#
    ),
    task!(
        "rv98_009_ext_gcd",
        "math_num",
        "Compute the extended Euclidean algorithm `(g, x, y)` such that `a * x + b * y == g` with `g >= 0`.",
        "pub fn extended_gcd(a: i64, b: i64) -> (i64, i64, i64)",
        r#"pub fn extended_gcd(a: i64, b: i64) -> (i64, i64, i64) {
    let (mut old_r, mut r) = (a, b);
    let (mut old_s, mut s) = (1i64, 0i64);
    let (mut old_t, mut t) = (0i64, 1i64);
    while r != 0 {
        let q = old_r.div_euclid(r);
        let nr = old_r - q * r;
        old_r = r;
        r = nr;
        let ns = old_s - q * s;
        old_s = s;
        s = ns;
        let nt = old_t - q * t;
        old_t = t;
        t = nt;
    }
    if old_r < 0 {
        (-old_r, -old_s, -old_t)
    } else {
        (old_r, old_s, old_t)
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_egcd() { let (g, x, y) = extended_gcd(240, 46); assert_eq!(g, 2); assert_eq!(240 * x + 46 * y, g); } }"#
    ),
    task!(
        "rv98_010_next_pow2",
        "math_num",
        "Round `x` up to the smallest power of two `>= x`, clamping at `None` if it exceeds `u64::MAX` (`x > 1 << 63`). Treat `0` as `Some(1)`.",
        "pub fn checked_ceil_pow2(x: u64) -> Option<u64>",
        r#"pub fn checked_ceil_pow2(x: u64) -> Option<u64> {
    if x == 0 {
        Some(1)
    } else {
        x.checked_next_power_of_two()
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_cp2() { assert_eq!(checked_ceil_pow2(0), Some(1)); assert_eq!(checked_ceil_pow2(9), Some(16)); assert_eq!(checked_ceil_pow2((1 << 63) + 1), None); } }"#
    ),
];

const SLICE_AND_WINDOW: &[CuratedRustTask] = &[
    task!(
        "rv98_011_kadane",
        "slice_window",
        "Return the maximum sum of any non-empty contiguous subarray of `nums`, returning `None` if `nums` is empty.",
        "pub fn max_subarray_sum(nums: &[i64]) -> Option<i64>",
        r#"pub fn max_subarray_sum(nums: &[i64]) -> Option<i64> {
    let first = *nums.first()?;
    let mut cur = first;
    let mut best = first;
    for &x in &nums[1..] {
        cur = x.max(cur.saturating_add(x));
        best = best.max(cur);
    }
    Some(best)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_kadane() { assert_eq!(max_subarray_sum(&[-2, 1, -3, 4, -1, 2, 1, -5, 4]), Some(6)); assert_eq!(max_subarray_sum(&[]), None); assert_eq!(max_subarray_sum(&[-5, -2, -9]), Some(-2)); } }"#
    ),
    task!(
        "rv98_012_two_sum_sorted",
        "slice_window",
        "Given a sorted non-decreasing slice `nums` and a `target`, return the earliest 0-based index pair `(i, j)` with `i < j` summing to `target`, or `None`.",
        "pub fn two_sum_sorted(nums: &[i64], target: i64) -> Option<(usize, usize)>",
        r#"pub fn two_sum_sorted(nums: &[i64], target: i64) -> Option<(usize, usize)> {
    if nums.len() < 2 {
        return None;
    }
    let mut l = 0usize;
    let mut r = nums.len() - 1;
    while l < r {
        let sum = nums[l].checked_add(nums[r]);
        match sum {
            Some(s) if s == target => return Some((l, r)),
            Some(s) if s < target => l += 1,
            _ => r -= 1,
        }
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_2sum() { assert_eq!(two_sum_sorted(&[2, 7, 11, 15], 9), Some((0, 1))); assert_eq!(two_sum_sorted(&[1, 2, 3], 10), None); } }"#
    ),
    task!(
        "rv98_013_rotate_right",
        "slice_window",
        "Return a new `Vec<T>` with `items` rotated right by `k` positions without panicking on empty or `k > len`.",
        "pub fn rotated_right<T: Clone>(items: &[T], k: usize) -> Vec<T>",
        r#"pub fn rotated_right<T: Clone>(items: &[T], k: usize) -> Vec<T> {
    let mut out = items.to_vec();
    if !out.is_empty() {
        let shift = k % out.len();
        out.rotate_right(shift);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_rot() { assert_eq!(rotated_right(&[1, 2, 3, 4, 5], 7), vec![4, 5, 1, 2, 3]); assert!(rotated_right::<i32>(&[], 3).is_empty()); } }"#
    ),
    task!(
        "rv98_014_longest_run",
        "slice_window",
        "Return `(value, count)` of the longest contiguous run of equal items in `items` (breaking ties by earliest occurrence), or `None` if empty.",
        "pub fn longest_equal_run<T: PartialEq + Clone>(items: &[T]) -> Option<(T, usize)>",
        r#"pub fn longest_equal_run<T: PartialEq + Clone>(items: &[T]) -> Option<(T, usize)> {
    let mut best: Option<(T, usize)> = None;
    let mut i = 0usize;
    while i < items.len() {
        let mut j = i + 1;
        while j < items.len() && items[j] == items[i] {
            j += 1;
        }
        let len = j - i;
        if best.as_ref().is_none_or(|(_, b_len)| len > *b_len) {
            best = Some((items[i].clone(), len));
        }
        i = j;
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_run() { assert_eq!(longest_equal_run(&[1, 1, 2, 2, 2, 3, 3, 3]), Some((2, 3))); assert_eq!(longest_equal_run::<i32>(&[]), None); } }"#
    ),
    task!(
        "rv98_015_min_len_subarray",
        "slice_window",
        "Given positive integers `nums` and threshold `target`, return the minimal length of a contiguous subarray whose sum is `>= target`, or `None`.",
        "pub fn min_subarray_len_at_least(nums: &[u64], target: u64) -> Option<usize>",
        r#"pub fn min_subarray_len_at_least(nums: &[u64], target: u64) -> Option<usize> {
    if target == 0 {
        return (!nums.is_empty()).then_some(1);
    }
    let mut left = 0usize;
    let mut sum = 0u128;
    let mut best: Option<usize> = None;
    for (right, &val) in nums.iter().enumerate() {
        sum += u128::from(val);
        while sum >= u128::from(target) {
            let len = right - left + 1;
            best = Some(best.map_or(len, |b| b.min(len)));
            sum -= u128::from(nums[left]);
            left += 1;
        }
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_msl() { assert_eq!(min_subarray_len_at_least(&[2, 3, 1, 2, 4, 3], 7), Some(2)); assert_eq!(min_subarray_len_at_least(&[1, 1], 5), None); } }"#
    ),
    task!(
        "rv98_016_prefix_products_excl",
        "slice_window",
        "Return a vector where index `i` holds the product of all elements of `nums` except `nums[i]`, using checked `i64` arithmetic via prefix and suffix products (or `None` on overflow).",
        "pub fn product_except_self(nums: &[i64]) -> Option<Vec<i64>>",
        r#"pub fn product_except_self(nums: &[i64]) -> Option<Vec<i64>> {
    let n = nums.len();
    let mut out = vec![1i64; n];
    let mut prefix = 1i64;
    for i in 0..n {
        out[i] = prefix;
        prefix = prefix.checked_mul(nums[i])?;
    }
    let mut suffix = 1i64;
    for i in (0..n).rev() {
        out[i] = out[i].checked_mul(suffix)?;
        suffix = suffix.checked_mul(nums[i])?;
    }
    Some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_pes() { assert_eq!(product_except_self(&[1, 2, 3, 4]), Some(vec![24, 12, 8, 6])); assert_eq!(product_except_self(&[0, 5, 2]), Some(vec![10, 0, 0])); } }"#
    ),
    task!(
        "rv98_017_inversion_count",
        "slice_window",
        "Count inversions `(i < j && nums[i] > nums[j])` in `O(n log n)` via merge sort.",
        "pub fn count_inversions(nums: &[i64]) -> u64",
        r#"pub fn count_inversions(nums: &[i64]) -> u64 {
    fn merge_sort(buf: &mut [i64], tmp: &mut [i64]) -> u64 {
        let n = buf.len();
        if n <= 1 {
            return 0;
        }
        let mid = n / 2;
        let mut inv = merge_sort(&mut buf[..mid], &mut tmp[..mid])
            + merge_sort(&mut buf[mid..], &mut tmp[mid..]);
        let (mut i, mut j, mut k) = (0usize, mid, 0usize);
        while i < mid && j < n {
            if buf[i] <= buf[j] {
                tmp[k] = buf[i];
                i += 1;
            } else {
                inv += (mid - i) as u64;
                tmp[k] = buf[j];
                j += 1;
            }
            k += 1;
        }
        while i < mid {
            tmp[k] = buf[i];
            i += 1;
            k += 1;
        }
        while j < n {
            tmp[k] = buf[j];
            j += 1;
            k += 1;
        }
        buf.copy_from_slice(tmp);
        inv
    }
    let mut work = nums.to_vec();
    let mut tmp = vec![0i64; nums.len()];
    merge_sort(&mut work, &mut tmp)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_inv() { assert_eq!(count_inversions(&[2, 4, 1, 3, 5]), 3); assert_eq!(count_inversions(&[1, 2, 3]), 0); } }"#
    ),
    task!(
        "rv98_018_median_sorted",
        "slice_window",
        "Compute the median of a non-empty `i64` slice by copying and sorting, returning `None` if empty.",
        "pub fn median_f64(nums: &[i64]) -> Option<f64>",
        r#"pub fn median_f64(nums: &[i64]) -> Option<f64> {
    if nums.is_empty() {
        return None;
    }
    let mut v = nums.to_vec();
    v.sort_unstable();
    let mid = v.len() / 2;
    if v.len() % 2 == 1 {
        Some(v[mid] as f64)
    } else {
        Some((v[mid - 1] as f64 + v[mid] as f64) / 2.0)
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_med() { assert_eq!(median_f64(&[5, 1, 9]), Some(5.0)); assert_eq!(median_f64(&[1, 4, 2, 3]), Some(2.5)); assert_eq!(median_f64(&[]), None); } }"#
    ),
    task!(
        "rv98_019_dutch_flag",
        "slice_window",
        "Partition `nums` in-place relative to `pivot` so `< pivot` precede `== pivot` precede `> pivot`.",
        "pub fn three_way_partition(nums: &mut [i64], pivot: i64)",
        r#"pub fn three_way_partition(nums: &mut [i64], pivot: i64) {
    let (mut lo, mut mid, mut hi) = (0usize, 0usize, nums.len());
    while mid < hi {
        if nums[mid] < pivot {
            nums.swap(lo, mid);
            lo += 1;
            mid += 1;
        } else if nums[mid] > pivot {
            hi -= 1;
            nums.swap(mid, hi);
        } else {
            mid += 1;
        }
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_3way() { let mut a = vec![3, 1, 2, 2, 0, 5, 2]; three_way_partition(&mut a, 2); assert!(a[..2].iter().all(|&x| x < 2)); assert_eq!(&a[2..5], &[2, 2, 2]); assert!(a[5..].iter().all(|&x| x > 2)); } }"#
    ),
    task!(
        "rv98_020_next_perm",
        "slice_window",
        "Transform `nums` in-place into its next lexicographical permutation, returning `true` if one existed or `false` if wrapped back to ascending order.",
        "pub fn next_permutation<T: Ord>(nums: &mut [T]) -> bool",
        r#"pub fn next_permutation<T: Ord>(nums: &mut [T]) -> bool {
    if nums.len() < 2 {
        return false;
    }
    let Some(pivot) = (0..nums.len() - 1).rfind(|&i| nums[i] < nums[i + 1]) else {
        nums.reverse();
        return false;
    };
    let swap_idx = (pivot + 1..nums.len())
        .rfind(|&j| nums[j] > nums[pivot])
        .expect("pivot guarantees suffix greater element");
    nums.swap(pivot, swap_idx);
    nums[pivot + 1..].reverse();
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_np() { let mut v = vec![1, 2, 3]; assert!(next_permutation(&mut v)); assert_eq!(v, vec![1, 3, 2]); let mut last = vec![3, 2, 1]; assert!(!next_permutation(&mut last)); assert_eq!(last, vec![1, 2, 3]); } }"#
    ),
];

const STRING_AND_LEXING: &[CuratedRustTask] = &[
    task!(
        "rv98_021_camel_to_snake",
        "string_lex",
        "Convert a camelCase or PascalCase ASCII identifier into `snake_case`, handling acronym boundaries like `HTTPServer -> http_server` cleanly.",
        "pub fn camel_to_snake(input: &str) -> String",
        r#"pub fn camel_to_snake(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            let prev_lower = i > 0 && (chars[i - 1].is_ascii_lowercase() || chars[i - 1].is_ascii_digit());
            let next_lower = i + 1 < chars.len() && chars[i + 1].is_ascii_lowercase();
            if i > 0 && (prev_lower || (chars[i - 1].is_ascii_uppercase() && next_lower)) && !out.ends_with('_') {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_c2s() { assert_eq!(camel_to_snake("HTTPServerConfig"), "http_server_config"); assert_eq!(camel_to_snake("getUserId2"), "get_user_id2"); } }"#
    ),
    task!(
        "rv98_022_snake_to_pascal",
        "string_lex",
        "Convert a `snake_case` string (skipping empty segments from leading/repeated underscores) into `PascalCase`.",
        "pub fn snake_to_pascal(input: &str) -> String",
        r#"pub fn snake_to_pascal(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for part in input.split('_').filter(|p| !p.is_empty()) {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            for uc in first.to_uppercase() {
                out.push(uc);
            }
            for rest in chars {
                for lc in rest.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_s2p() { assert_eq!(snake_to_pascal("_vox_ml_cli_"), "VoxMlCli"); } }"#
    ),
    task!(
        "rv98_023_anagram",
        "string_lex",
        "Return `true` iff `a` and `b` are case-insensitive anagrams considering ASCII alphanumeric characters only.",
        "pub fn are_anagrams_alnum(a: &str, b: &str) -> bool",
        r#"pub fn are_anagrams_alnum(a: &str, b: &str) -> bool {
    let mut counts = [0i32; 256];
    for byte in a.bytes().filter(u8::is_ascii_alphanumeric) {
        counts[usize::from(byte.to_ascii_lowercase())] += 1;
    }
    for byte in b.bytes().filter(u8::is_ascii_alphanumeric) {
        counts[usize::from(byte.to_ascii_lowercase())] -= 1;
    }
    counts.iter().all(|&c| c == 0)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ana() { assert!(are_anagrams_alnum("Dormitory!", "Dirty room.")); assert!(!are_anagrams_alnum("rust", "trust")); } }"#
    ),
    task!(
        "rv98_024_caesar_ascii",
        "string_lex",
        "Apply an ASCII alphabetic Caesar cipher shifting letters by `shift` (supporting negative shifts) while preserving case and non-letters.",
        "pub fn caesar_ascii(input: &str, shift: i32) -> String",
        r#"pub fn caesar_ascii(input: &str, shift: i32) -> String {
    let s = shift.rem_euclid(26) as u8;
    input
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() {
                let off = (c as u8 - b'a' + s) % 26;
                (b'a' + off) as char
            } else if c.is_ascii_uppercase() {
                let off = (c as u8 - b'A' + s) % 26;
                (b'A' + off) as char
            } else {
                c
            }
        })
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_caesar() { assert_eq!(caesar_ascii("Hello, Vox!", 3), "Khoor, Yra!"); assert_eq!(caesar_ascii("Khoor, Yra!", -3), "Hello, Vox!"); } }"#
    ),
    task!(
        "rv98_025_longest_unique_substr",
        "string_lex",
        "Return the length (in Unicode scalar values) of the longest substring of `s` without duplicate characters.",
        "pub fn longest_unique_char_window(s: &str) -> usize",
        r#"pub fn longest_unique_char_window(s: &str) -> usize {
    use std::collections::HashMap;
    let mut last_seen: HashMap<char, usize> = HashMap::new();
    let mut start = 0usize;
    let mut best = 0usize;
    for (idx, ch) in s.chars().enumerate() {
        if let Some(&prev) = last_seen.get(&ch)
            && prev >= start
        {
            start = prev + 1;
        }
        last_seen.insert(ch, idx);
        best = best.max(idx - start + 1);
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_luw() { assert_eq!(longest_unique_char_window("abcabcbb"), 3); assert_eq!(longest_unique_char_window("pwwkew"), 3); assert_eq!(longest_unique_char_window(""), 0); } }"#
    ),
    task!(
        "rv98_026_json_escape",
        "string_lex",
        "Escape a Rust string slice into a valid JSON string literal contents (without outer quotes), escaping control chars `\"` and `\\`.",
        "pub fn escape_json_str(input: &str) -> String",
        r#"pub fn escape_json_str(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_j() { assert_eq!(escape_json_str("a\"b\nc\x01"), "a\\\"b\\nc\\u0001"); } }"#
    ),
    task!(
        "rv98_027_wrap_words",
        "string_lex",
        "Greedy word-wrap whitespace-separated words from `text` so each line has length `<= width` when possible (single long words stay unbroken on their own line).",
        "pub fn word_wrap(text: &str, width: usize) -> Vec<String>",
        r#"pub fn word_wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if cur.is_empty() {
            cur.push_str(word);
        } else if cur.chars().count() + 1 + word.chars().count() <= width {
            cur.push(' ');
            cur.push_str(word);
        } else {
            lines.push(cur);
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ww() { assert_eq!(word_wrap("one two three four", 7), vec!["one two", "three", "four"]); } }"#
    ),
    task!(
        "rv98_028_strip_line_comments",
        "string_lex",
        "Strip `//` line comments outside double-quoted string literals (`\"...\"` with `\\\"` escapes) line by line.",
        "pub fn strip_double_slash_comments(src: &str) -> String",
        r#"pub fn strip_double_slash_comments(src: &str) -> String {
    let mut out = Vec::new();
    for line in src.lines() {
        let bytes = line.as_bytes();
        let mut in_str = false;
        let mut escaped = false;
        let mut cut = bytes.len();
        let mut i = 0usize;
        while i < bytes.len() {
            if in_str {
                if escaped {
                    escaped = false;
                } else if bytes[i] == b'\\' {
                    escaped = true;
                } else if bytes[i] == b'"' {
                    in_str = false;
                }
            } else if bytes[i] == b'"' {
                in_str = true;
            } else if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                cut = i;
                break;
            }
            i += 1;
        }
        out.push(line[..cut].trim_end().to_string());
    }
    out.join("\n")
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_sc() { let s = "let u = \"https://x\"; // keep url\nlet v = 1;"; assert_eq!(strip_double_slash_comments(s), "let u = \"https://x\";\nlet v = 1;"); } }"#
    ),
    task!(
        "rv98_029_utf8_char_subslice",
        "string_lex",
        "Extract a substring bounded by character indices `[start, end)` safely in `O(n)` without byte-offset panics.",
        "pub fn char_subslice(s: &str, start: usize, end: usize) -> &str",
        r#"pub fn char_subslice(s: &str, start: usize, end: usize) -> &str {
    if start >= end {
        return "";
    }
    let mut byte_start = None;
    let mut byte_end = s.len();
    for (ci, (bi, _)) in s.char_indices().enumerate() {
        if ci == start {
            byte_start = Some(bi);
        }
        if ci == end {
            byte_end = bi;
            break;
        }
    }
    match byte_start {
        Some(bs) if bs < byte_end => &s[bs..byte_end],
        _ => "",
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_cs() { assert_eq!(char_subslice("αβγδ", 1, 3), "βγ"); assert_eq!(char_subslice("abc", 5, 8), ""); } }"#
    ),
    task!(
        "rv98_030_is_subsequence",
        "string_lex",
        "Return `true` iff `needle` is a character subsequence of `haystack`.",
        "pub fn is_char_subsequence(needle: &str, haystack: &str) -> bool",
        r#"pub fn is_char_subsequence(needle: &str, haystack: &str) -> bool {
    let mut hay = haystack.chars();
    for nc in needle.chars() {
        if !hay.any(|hc| hc == nc) {
            return false;
        }
    }
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_sub() { assert!(is_char_subsequence("ace", "abcde")); assert!(!is_char_subsequence("aec", "abcde")); } }"#
    ),
];

const INTERVAL_AND_RANGE: &[CuratedRustTask] = &[
    task!(
        "rv98_031_insert_interval",
        "intervals",
        "Insert `new_iv = (start, end)` into a list of sorted disjoint closed intervals and merge any overlaps.",
        "pub fn insert_and_merge_interval(intervals: &[(i64, i64)], new_iv: (i64, i64)) -> Vec<(i64, i64)>",
        r#"pub fn insert_and_merge_interval(intervals: &[(i64, i64)], new_iv: (i64, i64)) -> Vec<(i64, i64)> {
    let mut out = Vec::with_capacity(intervals.len() + 1);
    let mut merged = new_iv;
    let mut pushed = false;
    for &(s, e) in intervals {
        if e < merged.0 {
            out.push((s, e));
        } else if s > merged.1 {
            if !pushed {
                out.push(merged);
                pushed = true;
            }
            out.push((s, e));
        } else {
            merged.0 = merged.0.min(s);
            merged.1 = merged.1.max(e);
        }
    }
    if !pushed {
        out.push(merged);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ins() { assert_eq!(insert_and_merge_interval(&[(1, 2), (3, 5), (6, 7), (8, 10)], (4, 8)), vec![(1, 2), (3, 10)]); } }"#
    ),
    task!(
        "rv98_032_min_meeting_rooms",
        "intervals",
        "Given half-open intervals `[start, end)`, return the minimum number of concurrent rooms needed so no overlapping intervals share a room.",
        "pub fn min_concurrent_rooms(intervals: &[(i64, i64)]) -> usize",
        r#"pub fn min_concurrent_rooms(intervals: &[(i64, i64)]) -> usize {
    let mut events = Vec::with_capacity(intervals.len() * 2);
    for &(s, e) in intervals {
        if s < e {
            events.push((s, 1isize));
            events.push((e, -1isize));
        }
    }
    // End events (-1) before start events (+1) at the same timestamp since half-open.
    events.sort_unstable();
    let mut cur = 0isize;
    let mut peak = 0isize;
    for (_, delta) in events {
        cur += delta;
        peak = peak.max(cur);
    }
    peak as usize
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_rooms() { assert_eq!(min_concurrent_rooms(&[(0, 30), (5, 10), (15, 20)]), 2); assert_eq!(min_concurrent_rooms(&[(0, 5), (5, 10)]), 1); } }"#
    ),
    task!(
        "rv98_033_covered_length",
        "intervals",
        "Compute the total union length covered by possibly overlapping half-open intervals `[start, end)`.",
        "pub fn interval_union_length(intervals: &[(i64, i64)]) -> i64",
        r#"pub fn interval_union_length(intervals: &[(i64, i64)]) -> i64 {
    let mut valid: Vec<(i64, i64)> = intervals.iter().copied().filter(|&(s, e)| s < e).collect();
    if valid.is_empty() {
        return 0;
    }
    valid.sort_unstable();
    let mut total = 0i64;
    let (mut cur_s, mut cur_e) = valid[0];
    for &(s, e) in &valid[1..] {
        if s <= cur_e {
            cur_e = cur_e.max(e);
        } else {
            total += cur_e - cur_s;
            cur_s = s;
            cur_e = e;
        }
    }
    total + (cur_e - cur_s)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_len() { assert_eq!(interval_union_length(&[(1, 4), (2, 6), (8, 10)]), 7); assert_eq!(interval_union_length(&[(5, 3)]), 0); } }"#
    ),
    task!(
        "rv98_034_subtract_intervals",
        "intervals",
        "Subtract half-open interval `cut = (cs, ce)` from sorted disjoint half-open intervals `base`.",
        "pub fn subtract_interval(base: &[(i64, i64)], cut: (i64, i64)) -> Vec<(i64, i64)>",
        r#"pub fn subtract_interval(base: &[(i64, i64)], cut: (i64, i64)) -> Vec<(i64, i64)> {
    let (cs, ce) = cut;
    if cs >= ce {
        return base.to_vec();
    }
    let mut out = Vec::with_capacity(base.len() + 1);
    for &(s, e) in base {
        if e <= cs || s >= ce {
            out.push((s, e));
        } else {
            if s < cs {
                out.push((s, cs));
            }
            if ce < e {
                out.push((ce, e));
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_sub() { assert_eq!(subtract_interval(&[(0, 10)], (3, 7)), vec![(0, 3), (7, 10)]); } }"#
    ),
    task!(
        "rv98_035_missing_ranges",
        "intervals",
        "Given sorted integers `nums` inside `[lower, upper]`, format missing inclusive integer ranges as `\"a\"` or `\"a->b\"`.",
        "pub fn format_missing_ranges(nums: &[i64], lower: i64, upper: i64) -> Vec<String>",
        r#"pub fn format_missing_ranges(nums: &[i64], lower: i64, upper: i64) -> Vec<String> {
    let mut out = Vec::new();
    let push_range = |out: &mut Vec<String>, lo: i64, hi: i64| {
        if lo == hi {
            out.push(lo.to_string());
        } else if lo < hi {
            out.push(format!("{lo}->{hi}"));
        }
    };
    let mut next = lower;
    for &x in nums {
        if x < next {
            continue;
        }
        if x > upper {
            break;
        }
        if x > next {
            push_range(&mut out, next, x - 1);
        }
        next = x.saturating_add(1);
    }
    if next <= upper {
        push_range(&mut out, next, upper);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mr() { assert_eq!(format_missing_ranges(&[0, 1, 3, 50, 75], 0, 99), vec!["2", "4->49", "51->74", "76->99"]); } }"#
    ),
    task!(
        "rv98_036_summary_ranges",
        "intervals",
        "Group sorted unique `i64` values into inclusive `(start, end)` runs.",
        "pub fn summarize_consecutive_runs(nums: &[i64]) -> Vec<(i64, i64)>",
        r#"pub fn summarize_consecutive_runs(nums: &[i64]) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    let mut iter = nums.iter().copied();
    let Some(mut start) = iter.next() else {
        return out;
    };
    let mut end = start;
    for x in iter {
        if x == end.saturating_add(1) {
            end = x;
        } else {
            out.push((start, end));
            start = x;
            end = x;
        }
    }
    out.push((start, end));
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_sr() { assert_eq!(summarize_consecutive_runs(&[0, 1, 2, 4, 5, 7]), vec![(0, 2), (4, 5), (7, 7)]); } }"#
    ),
    task!(
        "rv98_037_point_coverage_max",
        "intervals",
        "Return `(point, count)` of an integer coordinate covered by the maximum number of closed intervals `(s, e)` (earliest point on ties), or `None` if empty.",
        "pub fn max_overlap_point(intervals: &[(i64, i64)]) -> Option<(i64, usize)>",
        r#"pub fn max_overlap_point(intervals: &[(i64, i64)]) -> Option<(i64, usize)> {
    if intervals.is_empty() {
        return None;
    }
    let mut deltas = Vec::with_capacity(intervals.len() * 2);
    for &(s, e) in intervals {
        let (lo, hi) = if s <= e { (s, e) } else { (e, s) };
        deltas.push((lo, -1isize)); // process starts first at tie
        deltas.push((hi, 1isize));
    }
    deltas.sort_unstable();
    let mut cur = 0isize;
    let mut best_pt = deltas[0].0;
    let mut best_cnt = 0usize;
    for (pt, neg_delta) in deltas {
        cur -= neg_delta;
        if (cur as usize) > best_cnt {
            best_cnt = cur as usize;
            best_pt = pt;
        }
    }
    Some((best_pt, best_cnt))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mop() { assert_eq!(max_overlap_point(&[(1, 5), (2, 4), (4, 8)]), Some((4, 3))); assert_eq!(max_overlap_point(&[]), None); } }"#
    ),
    task!(
        "rv98_038_min_arrows_burst",
        "intervals",
        "Compute the minimum number of vertical points needed to pierce every closed interval `[s, e]` at least once.",
        "pub fn min_piercing_points(intervals: &[(i64, i64)]) -> usize",
        r#"pub fn min_piercing_points(intervals: &[(i64, i64)]) -> usize {
    if intervals.is_empty() {
        return 0;
    }
    let mut ivs: Vec<(i64, i64)> = intervals
        .iter()
        .map(|&(s, e)| if s <= e { (s, e) } else { (e, s) })
        .collect();
    ivs.sort_unstable_by_key(|&(_, e)| e);
    let mut shots = 1usize;
    let mut cur_x = ivs[0].1;
    for &(s, e) in &ivs[1..] {
        if s > cur_x {
            shots += 1;
            cur_x = e;
        }
    }
    shots
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mpp() { assert_eq!(min_piercing_points(&[(10, 16), (2, 8), (1, 6), (7, 12)]), 2); } }"#
    ),
    task!(
        "rv98_039_merge_free_slots",
        "intervals",
        "Given busy half-open intervals within `[day_start, day_end)`, return sorted free intervals inside `[day_start, day_end)`.",
        "pub fn free_slots(busy: &[(i64, i64)], day_start: i64, day_end: i64) -> Vec<(i64, i64)>",
        r#"pub fn free_slots(busy: &[(i64, i64)], day_start: i64, day_end: i64) -> Vec<(i64, i64)> {
    if day_start >= day_end {
        return Vec::new();
    }
    let mut clipped: Vec<(i64, i64)> = busy
        .iter()
        .filter_map(|&(s, e)| {
            let cs = s.max(day_start);
            let ce = e.min(day_end);
            (cs < ce).then_some((cs, ce))
        })
        .collect();
    clipped.sort_unstable();
    let mut out = Vec::new();
    let mut cursor = day_start;
    for (s, e) in clipped {
        if s > cursor {
            out.push((cursor, s));
        }
        cursor = cursor.max(e);
    }
    if cursor < day_end {
        out.push((cursor, day_end));
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_fs() { assert_eq!(free_slots(&[(9, 10), (12, 14)], 8, 17), vec![(8, 9), (10, 12), (14, 17)]); } }"#
    ),
    task!(
        "rv98_040_interval_binary_search",
        "intervals",
        "Given sorted disjoint half-open intervals `[start, end)`, return the index of the interval containing `x`, or `None`.",
        "pub fn find_containing_interval(intervals: &[(i64, i64)], x: i64) -> Option<usize>",
        r#"pub fn find_containing_interval(intervals: &[(i64, i64)], x: i64) -> Option<usize> {
    let pos = intervals.partition_point(|&(s, _)| s <= x);
    if pos == 0 {
        return None;
    }
    let idx = pos - 1;
    let (s, e) = intervals[idx];
    (s <= x && x < e).then_some(idx)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_fci() { let ivs = [(1, 3), (5, 9), (12, 15)]; assert_eq!(find_containing_interval(&ivs, 5), Some(1)); assert_eq!(find_containing_interval(&ivs, 9), None); } }"#
    ),
];

const MAP_AND_GROUPING: &[CuratedRustTask] = &[
    task!(
        "rv98_041_group_anagrams",
        "grouping_map",
        "Group strings into sorted buckets of anagrams ordered by their canonical sorted lowercase form.",
        "pub fn group_anagrams(words: &[&str]) -> Vec<Vec<String>>",
        r#"pub fn group_anagrams(words: &[&str]) -> Vec<Vec<String>> {
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<Vec<char>, Vec<String>> = BTreeMap::new();
    for &w in words {
        let mut sig: Vec<char> = w.chars().flat_map(char::to_lowercase).collect();
        sig.sort_unstable();
        groups.entry(sig).or_default().push(w.to_string());
    }
    groups.into_values().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ga() { let g = group_anagrams(&["eat", "tea", "tan", "ate"]); assert_eq!(g.len(), 2); } }"#
    ),
    task!(
        "rv98_042_majority_element",
        "grouping_map",
        "Find an element occurring strictly more than `items.len() / 2` times (verified after Boyer-Moore voting), or `None`.",
        "pub fn strict_majority<T: Eq + Clone>(items: &[T]) -> Option<T>",
        r#"pub fn strict_majority<T: Eq + Clone>(items: &[T]) -> Option<T> {
    let mut cand: Option<&T> = None;
    let mut count = 0usize;
    for item in items {
        if count == 0 {
            cand = Some(item);
            count = 1;
        } else if cand == Some(item) {
            count += 1;
        } else {
            count -= 1;
        }
    }
    let c = cand?;
    let freq = items.iter().filter(|&x| x == c).count();
    (freq > items.len() / 2).then(|| c.clone())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_maj() { assert_eq!(strict_majority(&[2, 2, 1, 1, 1, 2, 2]), Some(2)); assert_eq!(strict_majority(&[1, 2, 3]), None); } }"#
    ),
    task!(
        "rv98_043_two_sum_unsorted",
        "grouping_map",
        "Given an unsorted `i64` slice and `target`, return indices `(i, j)` with `i < j` and `nums[i] + nums[j] == target` (preferring smallest `j`), or `None`.",
        "pub fn two_sum_indices(nums: &[i64], target: i64) -> Option<(usize, usize)>",
        r#"pub fn two_sum_indices(nums: &[i64], target: i64) -> Option<(usize, usize)> {
    use std::collections::HashMap;
    let mut seen: HashMap<i64, usize> = HashMap::with_capacity(nums.len());
    for (j, &val) in nums.iter().enumerate() {
        if let Some(comp) = target.checked_sub(val)
            && let Some(&i) = seen.get(&comp)
        {
            return Some((i, j));
        }
        seen.entry(val).or_insert(j);
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_2si() { assert_eq!(two_sum_indices(&[3, 2, 4], 6), Some((1, 2))); assert_eq!(two_sum_indices(&[1, 1], 3), None); } }"#
    ),
    task!(
        "rv98_044_subarray_sum_k",
        "grouping_map",
        "Count the number of contiguous subarrays in `nums` whose exact sum equals `k`.",
        "pub fn count_subarrays_with_sum(nums: &[i64], k: i64) -> usize",
        r#"pub fn count_subarrays_with_sum(nums: &[i64], k: i64) -> usize {
    use std::collections::HashMap;
    let mut prefix_counts: HashMap<i128, usize> = HashMap::new();
    prefix_counts.insert(0, 1);
    let mut acc = 0i128;
    let mut total = 0usize;
    let target = i128::from(k);
    for &x in nums {
        acc += i128::from(x);
        if let Some(&cnt) = prefix_counts.get(&(acc - target)) {
            total += cnt;
        }
        *prefix_counts.entry(acc).or_insert(0) += 1;
    }
    total
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_csk() { assert_eq!(count_subarrays_with_sum(&[1, 1, 1], 2), 2); assert_eq!(count_subarrays_with_sum(&[1, -1, 0], 0), 3); } }"#
    ),
    task!(
        "rv98_045_isomorphic_strings",
        "grouping_map",
        "Return `true` iff there exists a bijection between characters of `a` and characters of `b` preserving positions.",
        "pub fn are_isomorphic(a: &str, b: &str) -> bool",
        r#"pub fn are_isomorphic(a: &str, b: &str) -> bool {
    use std::collections::HashMap;
    let ca: Vec<char> = a.chars().collect();
    let cb: Vec<char> = b.chars().collect();
    if ca.len() != cb.len() {
        return false;
    }
    let mut a2b = HashMap::new();
    let mut b2a = HashMap::new();
    for (x, y) in ca.into_iter().zip(cb) {
        if a2b.get(&x).is_some_and(|&mapped| mapped != y) {
            return false;
        }
        if b2a.get(&y).is_some_and(|&mapped| mapped != x) {
            return false;
        }
        a2b.insert(x, y);
        b2a.insert(y, x);
    }
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_iso() { assert!(are_isomorphic("paper", "title")); assert!(!are_isomorphic("foo", "bar")); } }"#
    ),
    task!(
        "rv98_046_set_sym_diff",
        "grouping_map",
        "Compute the sorted symmetric difference of two slices (elements appearing in exactly one slice, deduplicated).",
        "pub fn symmetric_difference_sorted<T: Ord + Clone>(a: &[T], b: &[T]) -> Vec<T>",
        r#"pub fn symmetric_difference_sorted<T: Ord + Clone>(a: &[T], b: &[T]) -> Vec<T> {
    use std::collections::BTreeSet;
    let sa: BTreeSet<T> = a.iter().cloned().collect();
    let sb: BTreeSet<T> = b.iter().cloned().collect();
    sa.symmetric_difference(&sb).cloned().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_sym() { assert_eq!(symmetric_difference_sorted(&[1, 2, 2, 3], &[2, 3, 4]), vec![1, 4]); } }"#
    ),
    task!(
        "rv98_047_longest_consecutive_seq",
        "grouping_map",
        "Find the length of the longest sequence of consecutive integer values present in `nums` (not necessarily contiguous).",
        "pub fn longest_consecutive_run(nums: &[i64]) -> usize",
        r#"pub fn longest_consecutive_run(nums: &[i64]) -> usize {
    use std::collections::HashSet;
    let set: HashSet<i64> = nums.iter().copied().collect();
    let mut best = 0usize;
    for &x in &set {
        if x.checked_sub(1).is_none_or(|prev| !set.contains(&prev)) {
            let mut cur = x;
            let mut len = 1usize;
            while let Some(next) = cur.checked_add(1) {
                if set.contains(&next) {
                    cur = next;
                    len += 1;
                } else {
                    break;
                }
            }
            best = best.max(len);
        }
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_lcr() { assert_eq!(longest_consecutive_run(&[100, 4, 200, 1, 3, 2]), 4); assert_eq!(longest_consecutive_run(&[]), 0); } }"#
    ),
    task!(
        "rv98_048_flatten_nested_map",
        "grouping_map",
        "Roll up a `BTreeMap<String, Vec<(String, u64)>>` into a sorted `Vec<(String, u64)>` summing weights per unique child key.",
        "pub fn rollup_child_weights(buckets: &std::collections::BTreeMap<String, Vec<(String, u64)>>) -> Vec<(String, u64)>",
        r#"pub fn rollup_child_weights(
    buckets: &std::collections::BTreeMap<String, Vec<(String, u64)>>,
) -> Vec<(String, u64)> {
    use std::collections::BTreeMap;
    let mut totals: BTreeMap<String, u64> = BTreeMap::new();
    for pairs in buckets.values() {
        for (k, w) in pairs {
            let entry = totals.entry(k.clone()).or_insert(0);
            *entry = entry.saturating_add(*w);
        }
    }
    totals.into_iter().collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_rw() { let mut m = std::collections::BTreeMap::new(); m.insert("a".into(), vec![("x".into(), 2), ("y".into(), 3)]); m.insert("b".into(), vec![("x".into(), 5)]); assert_eq!(rollup_child_weights(&m), vec![("x".into(), 7), ("y".into(), 3)]); } }"#
    ),
    task!(
        "rv98_049_first_unique_char",
        "grouping_map",
        "Return the 0-based char index of the first non-repeating character in `s`, or `None`.",
        "pub fn first_unique_char_index(s: &str) -> Option<usize>",
        r#"pub fn first_unique_char_index(s: &str) -> Option<usize> {
    use std::collections::HashMap;
    let mut counts: HashMap<char, usize> = HashMap::new();
    for ch in s.chars() {
        *counts.entry(ch).or_insert(0) += 1;
    }
    s.chars().position(|ch| counts.get(&ch).copied() == Some(1))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_fuc() { assert_eq!(first_unique_char_index("loveleetcode"), Some(2)); assert_eq!(first_unique_char_index("aabb"), None); } }"#
    ),
    task!(
        "rv98_050_partition_by_predicate",
        "grouping_map",
        "Return `(matching, non_matching)` preserving relative order without mutating `items`.",
        "pub fn partition_cloned<T: Clone, F: FnMut(&T) -> bool>(items: &[T], mut pred: F) -> (Vec<T>, Vec<T>)",
        r#"pub fn partition_cloned<T: Clone, F: FnMut(&T) -> bool>(
    items: &[T],
    mut pred: F,
) -> (Vec<T>, Vec<T>) {
    let mut yes = Vec::new();
    let mut no = Vec::new();
    for item in items {
        if pred(item) {
            yes.push(item.clone());
        } else {
            no.push(item.clone());
        }
    }
    (yes, no)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_pc() { assert_eq!(partition_cloned(&[1, 2, 3, 4], |x| x % 2 == 0), (vec![2, 4], vec![1, 3])); } }"#
    ),
];

const STACK_AND_QUEUE: &[CuratedRustTask] = &[
    task!(
        "rv98_051_min_stack_ops",
        "stack_expr",
        "Simulate `MinStack` commands `\"push <i64>\"`, `\"pop\"`, `\"min\"` returning outputs of `min` commands (using `i64::MIN` sentinel only? No: `Option<i64>` vector!). Return `Vec<Option<i64>>` for every `\"min\"` query.",
        "pub fn simulate_min_stack(ops: &[&str]) -> Vec<Option<i64>>",
        r#"pub fn simulate_min_stack(ops: &[&str]) -> Vec<Option<i64>> {
    let mut stack: Vec<(i64, i64)> = Vec::new();
    let mut out = Vec::new();
    for op in ops {
        let t = op.trim();
        if let Some(rest) = t.strip_prefix("push ") {
            if let Ok(v) = rest.trim().parse::<i64>() {
                let new_min = stack.last().map_or(v, |&(_, m)| m.min(v));
                stack.push((v, new_min));
            }
        } else if t == "pop" {
            let _ = stack.pop();
        } else if t == "min" {
            out.push(stack.last().map(|&(_, m)| m));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ms() { assert_eq!(simulate_min_stack(&["push 3", "push 1", "min", "pop", "min", "pop", "min"]), vec![Some(1), Some(3), None]); } }"#
    ),
    task!(
        "rv98_052_next_greater",
        "stack_expr",
        "For each index `i` in `nums`, return `Some(x)` where `x` is the first strictly greater value to the right of `i`, or `None`.",
        "pub fn next_greater_right(nums: &[i64]) -> Vec<Option<i64>>",
        r#"pub fn next_greater_right(nums: &[i64]) -> Vec<Option<i64>> {
    let mut out = vec![None; nums.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (i, &val) in nums.iter().enumerate() {
        while let Some(&top) = stack.last() {
            if nums[top] < val {
                out[top] = Some(val);
                stack.pop();
            } else {
                break;
            }
        }
        stack.push(i);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ngr() { assert_eq!(next_greater_right(&[2, 1, 2, 4, 3]), vec![Some(4), Some(2), Some(4), None, None]); } }"#
    ),
    task!(
        "rv98_053_largest_rect_hist",
        "stack_expr",
        "Compute the area of the largest axis-aligned rectangle in a histogram of unit-width non-negative bar heights.",
        "pub fn largest_histogram_area(heights: &[u64]) -> u64",
        r#"pub fn largest_histogram_area(heights: &[u64]) -> u64 {
    let mut stack: Vec<usize> = Vec::new();
    let mut best = 0u64;
    for i in 0..=heights.len() {
        let h = if i == heights.len() { 0 } else { heights[i] };
        while let Some(&top) = stack.last() {
            if heights[top] <= h {
                break;
            }
            stack.pop();
            let width = match stack.last() {
                Some(&left) => (i - left - 1) as u64,
                None => i as u64,
            };
            best = best.max(heights[top].saturating_mul(width));
        }
        stack.push(i);
    }
    best
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_hist() { assert_eq!(largest_histogram_area(&[2, 1, 5, 6, 2, 3]), 10); assert_eq!(largest_histogram_area(&[]), 0); } }"#
    ),
    task!(
        "rv98_054_simplify_unix_path",
        "stack_expr",
        "Canonicalize a Unix path string resolving `.` , `..` , and multiple slashes (`/`), preserving whether it was rooted.",
        "pub fn normalize_posix_path(path: &str) -> String",
        r#"pub fn normalize_posix_path(path: &str) -> String {
    let abs = path.starts_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if matches!(stack.last(), Some(&last) if last != "..") {
                    stack.pop();
                } else if !abs {
                    stack.push("..");
                }
            }
            s => stack.push(s),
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
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_path() { assert_eq!(normalize_posix_path("/a//b/./../c/"), "/a/c"); assert_eq!(normalize_posix_path("../a/../b"), "../b"); assert_eq!(normalize_posix_path("/../../x"), "/x"); } }"#
    ),
    task!(
        "rv98_055_decode_repeat_brackets",
        "stack_expr",
        "Decode nested run-multiplier strings like `\"3[a2[c]]\" -> \"accaccacc\"`, returning `None` on malformed input.",
        "pub fn decode_bracket_repeats(input: &str) -> Option<String>",
        r#"pub fn decode_bracket_repeats(input: &str) -> Option<String> {
    let mut stack: Vec<(String, usize)> = Vec::new();
    let mut cur = String::new();
    let mut num = 0usize;
    let mut has_num = false;
    for ch in input.chars() {
        if let Some(d) = ch.to_digit(10) {
            num = num.checked_mul(10)?.checked_add(d as usize)?;
            has_num = true;
        } else if ch == '[' {
            if !has_num {
                return None;
            }
            stack.push((std::mem::take(&mut cur), num));
            num = 0;
            has_num = false;
        } else if ch == ']' {
            if has_num {
                return None;
            }
            let (mut prev, rep) = stack.pop()?;
            for _ in 0..rep {
                prev.push_str(&cur);
            }
            cur = prev;
        } else {
            if has_num {
                return None;
            }
            cur.push(ch);
        }
    }
    if !stack.is_empty() || has_num {
        return None;
    }
    Some(cur)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_dec() { assert_eq!(decode_bracket_repeats("3[a2[c]]").as_deref(), Some("accaccacc")); assert_eq!(decode_bracket_repeats("2[abc"), None); } }"#
    ),
    task!(
        "rv98_056_infix_add_mul",
        "stack_expr",
        "Evaluate an ASCII integer arithmetic expression containing `+`, `-`, `*`, `/`, and parentheses `( )` (truncating integer division, returning `None` on syntax/zero-div error).",
        "pub fn eval_infix_expr(expr: &str) -> Option<i64>",
        r#"pub fn eval_infix_expr(expr: &str) -> Option<i64> {
    let bytes = expr.as_bytes();
    fn parse_expr(b: &[u8], i: &mut usize) -> Option<i64> {
        let mut lhs = parse_term(b, i)?;
        loop {
            while *i < b.len() && b[*i].is_ascii_whitespace() {
                *i += 1;
            }
            if *i < b.len() && (b[*i] == b'+' || b[*i] == b'-') {
                let op = b[*i];
                *i += 1;
                let rhs = parse_term(b, i)?;
                lhs = if op == b'+' { lhs.checked_add(rhs)? } else { lhs.checked_sub(rhs)? };
            } else {
                break;
            }
        }
        Some(lhs)
    }
    fn parse_term(b: &[u8], i: &mut usize) -> Option<i64> {
        let mut lhs = parse_factor(b, i)?;
        loop {
            while *i < b.len() && b[*i].is_ascii_whitespace() {
                *i += 1;
            }
            if *i < b.len() && (b[*i] == b'*' || b[*i] == b'/') {
                let op = b[*i];
                *i += 1;
                let rhs = parse_factor(b, i)?;
                lhs = if op == b'*' {
                    lhs.checked_mul(rhs)?
                } else {
                    if rhs == 0 { return None; }
                    lhs.checked_div(rhs)?
                };
            } else {
                break;
            }
        }
        Some(lhs)
    }
    fn parse_factor(b: &[u8], i: &mut usize) -> Option<i64> {
        while *i < b.len() && b[*i].is_ascii_whitespace() {
            *i += 1;
        }
        if *i < b.len() && b[*i] == b'(' {
            *i += 1;
            let v = parse_expr(b, i)?;
            while *i < b.len() && b[*i].is_ascii_whitespace() {
                *i += 1;
            }
            if *i >= b.len() || b[*i] != b')' {
                return None;
            }
            *i += 1;
            return Some(v);
        }
        let start = *i;
        if *i < b.len() && b[*i] == b'-' {
            *i += 1;
        }
        let dstart = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        if *i == dstart {
            return None;
        }
        std::str::from_utf8(&b[start..*i]).ok()?.parse().ok()
    }
    let mut pos = 0usize;
    let val = parse_expr(bytes, &mut pos)?;
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    (pos == bytes.len()).then_some(val)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ev() { assert_eq!(eval_infix_expr("2 * (3 + 4) - 5"), Some(9)); assert_eq!(eval_infix_expr("10 / 0"), None); } }"#
    ),
    task!(
        "rv98_057_recent_rate_limiter",
        "stack_expr",
        "Given sorted or unsorted request timestamps in `ms`, return a `Vec<bool>` indicating whether each request is allowed under a sliding window allowing at most `max_reqs` inside `[t - window_ms + 1, t]`.",
        "pub fn sliding_window_allow(timestamps_ms: &[u64], window_ms: u64, max_reqs: usize) -> Vec<bool>",
        r#"pub fn sliding_window_allow(timestamps_ms: &[u64], window_ms: u64, max_reqs: usize) -> Vec<bool> {
    use std::collections::VecDeque;
    let mut q: VecDeque<u64> = VecDeque::new();
    let mut out = Vec::with_capacity(timestamps_ms.len());
    for &t in timestamps_ms {
        while let Some(&front) = q.front() {
            if t.saturating_sub(front) >= window_ms {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() < max_reqs {
            q.push_back(t);
            out.push(true);
        } else {
            out.push(false);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_rl() { assert_eq!(sliding_window_allow(&[10, 20, 30, 50, 120], 100, 2), vec![true, true, false, false, true]); } }"#
    ),
    task!(
        "rv98_058_round_robin_ticks",
        "stack_expr",
        "Simulate round-robin scheduling of `(task_id, remaining_units)` with time quantum `q` (`q >= 1`), returning task IDs in the order they finish.",
        "pub fn round_robin_completion_order(tasks: &[(&str, u32)], quantum: u32) -> Vec<String>",
        r#"pub fn round_robin_completion_order(tasks: &[(&str, u32)], quantum: u32) -> Vec<String> {
    use std::collections::VecDeque;
    let q_step = quantum.max(1);
    let mut q: VecDeque<(String, u32)> = tasks
        .iter()
        .filter(|&&(_, rem)| rem > 0)
        .map(|&(id, rem)| (id.to_string(), rem))
        .collect();
    let mut done = Vec::with_capacity(tasks.len());
    while let Some((id, rem)) = q.pop_front() {
        if rem <= q_step {
            done.push(id);
        } else {
            q.push_back((id, rem - q_step));
        }
    }
    done
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_rr() { assert_eq!(round_robin_completion_order(&[("a", 5), ("b", 2), ("c", 4)], 3), vec!["b", "a", "c"]); } }"#
    ),
    task!(
        "rv98_059_binary_heap_kth",
        "stack_expr",
        "Return the `k`-th largest element (`1`-indexed) in `nums` using a min-heap of size `k`, or `None` if `k == 0` or `k > nums.len()`.",
        "pub fn kth_largest(nums: &[i64], k: usize) -> Option<i64>",
        r#"pub fn kth_largest(nums: &[i64], k: usize) -> Option<i64> {
    use std::{cmp::Reverse, collections::BinaryHeap};
    if k == 0 || k > nums.len() {
        return None;
    }
    let mut heap: BinaryHeap<Reverse<i64>> = BinaryHeap::with_capacity(k + 1);
    for &x in nums {
        heap.push(Reverse(x));
        if heap.len() > k {
            heap.pop();
        }
    }
    heap.peek().map(|&Reverse(v)| v)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_kl() { assert_eq!(kth_largest(&[3, 2, 1, 5, 6, 4], 2), Some(5)); assert_eq!(kth_largest(&[1], 2), None); } }"#
    ),
    task!(
        "rv98_060_valid_stack_seq",
        "stack_expr",
        "Return `true` iff `popped` can result from a valid sequence of push/pop operations starting from `pushed` (unique elements).",
        "pub fn validate_stack_sequences(pushed: &[i32], popped: &[i32]) -> bool",
        r#"pub fn validate_stack_sequences(pushed: &[i32], popped: &[i32]) -> bool {
    if pushed.len() != popped.len() {
        return false;
    }
    let mut stack = Vec::with_capacity(pushed.len());
    let mut j = 0usize;
    for &x in pushed {
        stack.push(x);
        while j < popped.len() && stack.last() == Some(&popped[j]) {
            stack.pop();
            j += 1;
        }
    }
    stack.is_empty() && j == popped.len()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_vss() { assert!(validate_stack_sequences(&[1, 2, 3, 4, 5], &[4, 5, 3, 2, 1])); assert!(!validate_stack_sequences(&[1, 2, 3, 4, 5], &[4, 3, 5, 1, 2])); } }"#
    ),
];

const GRAPH_ALGORITHMS: &[CuratedRustTask] = &[
    task!(
        "rv98_061_has_cycle_directed",
        "graph_alg",
        "Given `n` vertices `0..n` and directed edges `(u, v)`, return `true` iff the graph contains a directed cycle (ignoring out-of-range edges).",
        "pub fn has_directed_cycle(n: usize, edges: &[(usize, usize)]) -> bool",
        r#"pub fn has_directed_cycle(n: usize, edges: &[(usize, usize)]) -> bool {
    let mut adj = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for &(u, v) in edges {
        if u < n && v < n {
            adj[u].push(v);
            indeg[v] += 1;
        }
    }
    let mut q: std::collections::VecDeque<usize> = indeg
        .iter()
        .enumerate()
        .filter_map(|(i, &d)| (d == 0).then_some(i))
        .collect();
    let mut visited = 0usize;
    while let Some(u) = q.pop_front() {
        visited += 1;
        for &v in &adj[u] {
            indeg[v] -= 1;
            if indeg[v] == 0 {
                q.push_back(v);
            }
        }
    }
    visited != n
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_cyc() { assert!(has_directed_cycle(3, &[(0, 1), (1, 2), (2, 0)])); assert!(!has_directed_cycle(3, &[(0, 1), (1, 2)])); } }"#
    ),
    task!(
        "rv98_062_kruskal_mst",
        "graph_alg",
        "Compute the total weight of a Minimum Spanning Tree for an undirected weighted graph with `n` nodes `0..n`, returning `None` if disconnected.",
        "pub fn kruskal_mst_weight(n: usize, edges: &[(usize, usize, u64)]) -> Option<u64>",
        r#"pub fn kruskal_mst_weight(n: usize, edges: &[(usize, usize, u64)]) -> Option<u64> {
    if n <= 1 {
        return Some(0);
    }
    let mut parent: Vec<usize> = (0..n).collect();
    let mut rank = vec![0usize; n];
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    let mut sorted: Vec<(usize, usize, u64)> = edges
        .iter()
        .copied()
        .filter(|&(u, v, _)| u < n && v < n && u != v)
        .collect();
    sorted.sort_unstable_by_key(|&(_, _, w)| w);
    let mut total = 0u64;
    let mut used = 0usize;
    for (u, v, w) in sorted {
        let ru = find(&mut parent, u);
        let rv = find(&mut parent, v);
        if ru != rv {
            if rank[ru] < rank[rv] {
                parent[ru] = rv;
            } else {
                parent[rv] = ru;
                if rank[ru] == rank[rv] {
                    rank[ru] += 1;
                }
            }
            total = total.saturating_add(w);
            used += 1;
            if used == n - 1 {
                return Some(total);
            }
        }
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mst() { assert_eq!(kruskal_mst_weight(4, &[(0, 1, 1), (1, 2, 2), (0, 2, 5), (2, 3, 3)]), Some(6)); assert_eq!(kruskal_mst_weight(3, &[(0, 1, 2)]), None); } }"#
    ),
    task!(
        "rv98_063_bridges_undirected",
        "graph_alg",
        "Find all bridge edges `(min(u, v), max(u, v))` in an undirected simple graph with `n` vertices, sorted ascending.",
        "pub fn find_graph_bridges(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)>",
        r#"pub fn find_graph_bridges(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut adj = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n && u != v {
            adj[u].push(v);
            adj[v].push(u);
        }
    }
    let mut disc = vec![usize::MAX; n];
    let mut low = vec![usize::MAX; n];
    let mut timer = 0usize;
    let mut bridges = Vec::new();
    fn dfs(
        u: usize,
        parent: usize,
        adj: &[Vec<usize>],
        disc: &mut [usize],
        low: &mut [usize],
        timer: &mut usize,
        bridges: &mut Vec<(usize, usize)>,
    ) {
        disc[u] = *timer;
        low[u] = *timer;
        *timer += 1;
        for &v in &adj[u] {
            if v == parent {
                continue;
            }
            if disc[v] == usize::MAX {
                dfs(v, u, adj, disc, low, timer, bridges);
                low[u] = low[u].min(low[v]);
                if low[v] > disc[u] {
                    bridges.push((u.min(v), u.max(v)));
                }
            } else {
                low[u] = low[u].min(disc[v]);
            }
        }
    }
    for i in 0..n {
        if disc[i] == usize::MAX {
            dfs(i, usize::MAX, &adj, &mut disc, &mut low, &mut timer, &mut bridges);
        }
    }
    bridges.sort_unstable();
    bridges.dedup();
    bridges
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_br() { assert_eq!(find_graph_bridges(4, &[(0, 1), (1, 2), (2, 0), (1, 3)]), vec![(1, 3)]); } }"#
    ),
    task!(
        "rv98_064_bellman_ford",
        "graph_alg",
        "Compute single-source shortest path distances from `src` in a directed weighted graph (`n` vertices), returning `Err(())` if a reachable negative-weight cycle exists and `None` for unreachable nodes.",
        "pub fn bellman_ford(n: usize, src: usize, edges: &[(usize, usize, i64)]) -> Result<Vec<Option<i64>>, ()>",
        r#"pub fn bellman_ford(n: usize, src: usize, edges: &[(usize, usize, i64)]) -> Result<Vec<Option<i64>>, ()> {
    let mut dist = vec![None; n];
    if src < n {
        dist[src] = Some(0i64);
    }
    for _ in 0..n.saturating_sub(1) {
        let mut changed = false;
        for &(u, v, w) in edges {
            if u < n && v < n
                && let Some(du) = dist[u]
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
        if u < n && v < n
            && let Some(du) = dist[u]
            && let Some(cand) = du.checked_add(w)
            && dist[v].is_none_or(|dv| cand < dv)
        {
            return Err(());
        }
    }
    Ok(dist)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_bf() { assert_eq!(bellman_ford(3, 0, &[(0, 1, 4), (1, 2, -2)]), Ok(vec![Some(0), Some(4), Some(2)])); assert_eq!(bellman_ford(2, 0, &[(0, 1, 1), (1, 0, -2)]), Err(())); } }"#
    ),
    task!(
        "rv98_065_kosaraju_scc",
        "graph_alg",
        "Count the number of Strongly Connected Components in a directed graph with `n` vertices `0..n`.",
        "pub fn count_sccs(n: usize, edges: &[(usize, usize)]) -> usize",
        r#"pub fn count_sccs(n: usize, edges: &[(usize, usize)]) -> usize {
    let mut adj = vec![Vec::new(); n];
    let mut radj = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n {
            adj[u].push(v);
            radj[v].push(u);
        }
    }
    let mut vis = vec![false; n];
    let mut order = Vec::with_capacity(n);
    fn dfs1(u: usize, adj: &[Vec<usize>], vis: &mut [bool], order: &mut Vec<usize>) {
        vis[u] = true;
        for &v in &adj[u] {
            if !vis[v] {
                dfs1(v, adj, vis, order);
            }
        }
        order.push(u);
    }
    for i in 0..n {
        if !vis[i] {
            dfs1(i, &adj, &mut vis, &mut order);
        }
    }
    vis.fill(false);
    fn dfs2(u: usize, radj: &[Vec<usize>], vis: &mut [bool]) {
        vis[u] = true;
        for &v in &radj[u] {
            if !vis[v] {
                dfs2(v, radj, vis);
            }
        }
    }
    let mut count = 0usize;
    for &u in order.iter().rev() {
        if !vis[u] {
            dfs2(u, &radj, &mut vis);
            count += 1;
        }
    }
    count
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_scc() { assert_eq!(count_sccs(5, &[(1, 0), (0, 2), (2, 1), (0, 3), (3, 4)]), 3); } }"#
    ),
    task!(
        "rv98_066_tree_diameter",
        "graph_alg",
        "Given an undirected tree (`n >= 1` vertices and edges), return its unweighted diameter (maximum shortest-path edge count).",
        "pub fn tree_diameter(n: usize, edges: &[(usize, usize)]) -> usize",
        r#"pub fn tree_diameter(n: usize, edges: &[(usize, usize)]) -> usize {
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
    let farthest = |start: usize| -> (usize, usize) {
        let mut dist = vec![usize::MAX; n];
        let mut q = std::collections::VecDeque::new();
        dist[start] = 0;
        q.push_back(start);
        let mut best = (start, 0usize);
        while let Some(u) = q.pop_front() {
            if dist[u] > best.1 {
                best = (u, dist[u]);
            }
            for &v in &adj[u] {
                if dist[v] == usize::MAX {
                    dist[v] = dist[u] + 1;
                    q.push_back(v);
                }
            }
        }
        best
    };
    let (end_a, _) = farthest(0);
    let (_, diam) = farthest(end_a);
    diam
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_td() { assert_eq!(tree_diameter(5, &[(0, 1), (1, 2), (1, 3), (3, 4)]), 3); } }"#
    ),
    task!(
        "rv98_067_euler_path_exists",
        "graph_alg",
        "Return `true` iff a non-empty connected component containing all edges of an undirected graph with `n` vertices has an Eulerian trail.",
        "pub fn has_undirected_euler_trail(n: usize, edges: &[(usize, usize)]) -> bool",
        r#"pub fn has_undirected_euler_trail(n: usize, edges: &[(usize, usize)]) -> bool {
    if edges.is_empty() {
        return true;
    }
    let mut adj = vec![Vec::new(); n];
    let mut deg = vec![0usize; n];
    for &(u, v) in edges {
        if u >= n || v >= n {
            return false;
        }
        adj[u].push(v);
        adj[v].push(u);
        deg[u] += 1;
        deg[v] += 1;
    }
    let odd = deg.iter().filter(|&&d| d % 2 == 1).count();
    if odd != 0 && odd != 2 {
        return false;
    }
    let Some(start) = (0..n).find(|&i| deg[i] > 0) else {
        return true;
    };
    let mut seen = vec![false; n];
    let mut stack = vec![start];
    seen[start] = true;
    while let Some(u) = stack.pop() {
        for &v in &adj[u] {
            if !seen[v] {
                seen[v] = true;
                stack.push(v);
            }
        }
    }
    (0..n).all(|i| deg[i] == 0 || seen[i])
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_eu() { assert!(has_undirected_euler_trail(3, &[(0, 1), (1, 2)])); assert!(!has_undirected_euler_trail(4, &[(0, 1), (2, 3)])); } }"#
    ),
    task!(
        "rv98_068_grid_shortest_path",
        "graph_alg",
        "Find shortest 4-directional step count from top-left `(0, 0)` to bottom-right `(rows-1, cols-1)` on a boolean grid (`true` = passable), or `None`.",
        "pub fn grid_bfs_shortest(grid: &[Vec<bool>]) -> Option<usize>",
        r#"pub fn grid_bfs_shortest(grid: &[Vec<bool>]) -> Option<usize> {
    let rows = grid.len();
    let cols = grid.first()?.len();
    if cols == 0 || !grid[0][0] || !grid[rows - 1][cols - 1] {
        return None;
    }
    if rows == 1 && cols == 1 {
        return Some(0);
    }
    let mut dist = vec![vec![usize::MAX; cols]; rows];
    let mut q = std::collections::VecDeque::new();
    dist[0][0] = 0;
    q.push_back((0usize, 0usize));
    let dirs = [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)];
    while let Some((r, c)) = q.pop_front() {
        let d = dist[r][c];
        for &(dr, dc) in &dirs {
            let nr = r as isize + dr;
            let nc = c as isize + dc;
            if nr >= 0 && nc >= 0 && (nr as usize) < rows && (nc as usize) < cols {
                let (ur, uc) = (nr as usize, nc as usize);
                if grid[ur][uc] && dist[ur][uc] == usize::MAX {
                    dist[ur][uc] = d + 1;
                    if ur == rows - 1 && uc == cols - 1 {
                        return Some(d + 1);
                    }
                    q.push_back((ur, uc));
                }
            }
        }
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_gbfs() { let g = vec![vec![true, true, false], vec![false, true, true], vec![true, false, true]]; assert_eq!(grid_bfs_shortest(&g), Some(4)); } }"#
    ),
    task!(
        "rv98_069_floyd_warshall",
        "graph_alg",
        "Compute all-pairs shortest distances over `n` vertices given weighted directed edges `(u, v, w)` (`w >= 0`).",
        "pub fn floyd_warshall_nonneg(n: usize, edges: &[(usize, usize, u64)]) -> Vec<Vec<Option<u64>>>",
        r#"pub fn floyd_warshall_nonneg(n: usize, edges: &[(usize, usize, u64)]) -> Vec<Vec<Option<u64>>> {
    let mut dist = vec![vec![None; n]; n];
    for i in 0..n {
        dist[i][i] = Some(0);
    }
    for &(u, v, w) in edges {
        if u < n && v < n && dist[u][v].is_none_or(|cur| w < cur) {
            dist[u][v] = Some(w);
        }
    }
    for k in 0..n {
        for i in 0..n {
            let Some(dik) = dist[i][k] else { continue; };
            for j in 0..n {
                if let Some(dkj) = dist[k][j]
                    && let Some(cand) = dik.checked_add(dkj)
                    && dist[i][j].is_none_or(|dij| cand < dij)
                {
                    dist[i][j] = Some(cand);
                }
            }
        }
    }
    dist
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_fw() { let d = floyd_warshall_nonneg(3, &[(0, 1, 3), (1, 2, 4), (0, 2, 10)]); assert_eq!(d[0][2], Some(7)); } }"#
    ),
    task!(
        "rv98_070_kahn_all_sources",
        "graph_alg",
        "Return the minimum number of parallel DAG waves needed to complete all `n` tasks given dependency edges `(dep, task)` (meaning `dep` must finish before `task`), or `None` if a cycle exists.",
        "pub fn dag_parallel_depth(n: usize, deps: &[(usize, usize)]) -> Option<usize>",
        r#"pub fn dag_parallel_depth(n: usize, deps: &[(usize, usize)]) -> Option<usize> {
    if n == 0 {
        return Some(0);
    }
    let mut adj = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for &(u, v) in deps {
        if u < n && v < n {
            adj[u].push(v);
            indeg[v] += 1;
        }
    }
    let mut cur: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut waves = 0usize;
    let mut done = 0usize;
    while !cur.is_empty() {
        waves += 1;
        let mut next = Vec::new();
        for u in cur {
            done += 1;
            for &v in &adj[u] {
                indeg[v] -= 1;
                if indeg[v] == 0 {
                    next.push(v);
                }
            }
        }
        cur = next;
    }
    (done == n).then_some(waves)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_dpd() { assert_eq!(dag_parallel_depth(4, &[(0, 2), (1, 2), (2, 3)]), Some(3)); assert_eq!(dag_parallel_depth(2, &[(0, 1), (1, 0)]), None); } }"#
    ),
];

const DYNAMIC_PROGRAMMING: &[CuratedRustTask] = &[
    task!(
        "rv98_071_knapsack_01",
        "dp_opt",
        "Solve 0/1 knapsack given `(weight, value)` items and `capacity` using `O(capacity)` space.",
        "pub fn knapsack_01(items: &[(usize, u64)], capacity: usize) -> u64",
        r#"pub fn knapsack_01(items: &[(usize, u64)], capacity: usize) -> u64 {
    let mut dp = vec![0u64; capacity + 1];
    for &(w, v) in items {
        if w <= capacity {
            for cap in (w..=capacity).rev() {
                dp[cap] = dp[cap].max(dp[cap - w].saturating_add(v));
            }
        }
    }
    dp[capacity]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ks() { assert_eq!(knapsack_01(&[(2, 3), (3, 4), (4, 5)], 5), 7); } }"#
    ),
    task!(
        "rv98_072_lis_length",
        "dp_opt",
        "Compute the length of the Longest Strictly Increasing Subsequence in `O(n log n)`.",
        "pub fn lis_length(nums: &[i64]) -> usize",
        r#"pub fn lis_length(nums: &[i64]) -> usize {
    let mut tails: Vec<i64> = Vec::new();
    for &x in nums {
        let pos = tails.partition_point(|&t| t < x);
        if pos == tails.len() {
            tails.push(x);
        } else {
            tails[pos] = x;
        }
    }
    tails.len()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_lis() { assert_eq!(lis_length(&[10, 9, 2, 5, 3, 7, 101, 18]), 4); assert_eq!(lis_length(&[]), 0); } }"#
    ),
    task!(
        "rv98_073_lcs_length",
        "dp_opt",
        "Compute the length of the Longest Common Subsequence of two byte/char strings `a` and `b` in `O(min(|a|,|b|))` extra space.",
        "pub fn lcs_length(a: &str, b: &str) -> usize",
        r#"pub fn lcs_length(a: &str, b: &str) -> usize {
    let ca: Vec<char> = a.chars().collect();
    let cb: Vec<char> = b.chars().collect();
    let (short, long) = if ca.len() <= cb.len() { (&ca, &cb) } else { (&cb, &ca) };
    let mut prev = vec![0usize; short.len() + 1];
    let mut cur = vec![0usize; short.len() + 1];
    for &lc in long {
        cur[0] = 0;
        for (j, &sc) in short.iter().enumerate() {
            cur[j + 1] = if lc == sc {
                prev[j] + 1
            } else {
                prev[j + 1].max(cur[j])
            };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[short.len()]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_lcs() { assert_eq!(lcs_length("abcde", "ace"), 3); assert_eq!(lcs_length("abc", "def"), 0); } }"#
    ),
    task!(
        "rv98_074_house_robber",
        "dp_opt",
        "Return the maximum sum of a subset of non-negative `u64` values from `nums` such that no two chosen elements are adjacent.",
        "pub fn max_non_adjacent_sum(nums: &[u64]) -> u64",
        r#"pub fn max_non_adjacent_sum(nums: &[u64]) -> u64 {
    let (mut prev2, mut prev1) = (0u64, 0u64);
    for &x in nums {
        let next = prev1.max(prev2.saturating_add(x));
        prev2 = prev1;
        prev1 = next;
    }
    prev1
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mnas() { assert_eq!(max_non_adjacent_sum(&[2, 7, 9, 3, 1]), 12); assert_eq!(max_non_adjacent_sum(&[]), 0); } }"#
    ),
    task!(
        "rv98_075_subset_sum",
        "dp_opt",
        "Return `true` iff any subset of positive integers `nums` sums to `target`.",
        "pub fn can_sum_subset(nums: &[usize], target: usize) -> bool",
        r#"pub fn can_sum_subset(nums: &[usize], target: usize) -> bool {
    let mut dp = vec![false; target + 1];
    dp[0] = true;
    for &x in nums {
        if x <= target {
            for s in (x..=target).rev() {
                if dp[s - x] {
                    dp[s] = true;
                }
            }
        }
    }
    dp[target]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ss() { assert!(can_sum_subset(&[3, 34, 4, 12, 5, 2], 9)); assert!(!can_sum_subset(&[3, 34, 4, 12], 30)); } }"#
    ),
    task!(
        "rv98_076_coin_combinations",
        "dp_opt",
        "Count the number of unordered coin combinations summing to `amount` using `u64` saturating arithmetic.",
        "pub fn count_coin_combinations(coins: &[usize], amount: usize) -> u64",
        r#"pub fn count_coin_combinations(coins: &[usize], amount: usize) -> u64 {
    let mut dp = vec![0u64; amount + 1];
    dp[0] = 1;
    for &c in coins {
        if c > 0 && c <= amount {
            for a in c..=amount {
                dp[a] = dp[a].saturating_add(dp[a - c]);
            }
        }
    }
    dp[amount]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_cc() { assert_eq!(count_coin_combinations(&[1, 2, 5], 5), 4); assert_eq!(count_coin_combinations(&[2], 3), 0); } }"#
    ),
    task!(
        "rv98_077_min_path_grid",
        "dp_opt",
        "Find the minimum sum path from top-left `(0, 0)` to bottom-right moving only right or down over a non-empty rectangular grid of `u64`, or `None` if empty/jagged.",
        "pub fn min_grid_path_sum(grid: &[Vec<u64>]) -> Option<u64>",
        r#"pub fn min_grid_path_sum(grid: &[Vec<u64>]) -> Option<u64> {
    let rows = grid.len();
    let cols = grid.first()?.len();
    if cols == 0 || grid.iter().any(|r| r.len() != cols) {
        return None;
    }
    let mut dp = vec![u64::MAX; cols];
    dp[0] = 0;
    for r in 0..rows {
        dp[0] = dp[0].saturating_add(grid[r][0]);
        for c in 1..cols {
            let best_prev = if r == 0 { dp[c - 1] } else { dp[c].min(dp[c - 1]) };
            dp[c] = best_prev.saturating_add(grid[r][c]);
        }
    }
    Some(dp[cols - 1])
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mgps() { let g = vec![vec![1, 3, 1], vec![1, 5, 1], vec![4, 2, 1]]; assert_eq!(min_grid_path_sum(&g), Some(7)); } }"#
    ),
    task!(
        "rv98_078_word_break",
        "dp_opt",
        "Return `true` iff non-empty `s` can be segmented into a sequence of dictionary words from `dict`.",
        "pub fn can_segment_words(s: &str, dict: &[&str]) -> bool",
        r#"pub fn can_segment_words(s: &str, dict: &[&str]) -> bool {
    use std::collections::HashSet;
    let words: HashSet<&str> = dict.iter().copied().filter(|w| !w.is_empty()).collect();
    let n = s.len();
    let mut dp = vec![false; n + 1];
    dp[0] = true;
    for i in 1..=n {
        if !s.is_char_boundary(i) {
            continue;
        }
        for j in 0..i {
            if dp[j] && s.is_char_boundary(j) && words.contains(&s[j..i]) {
                dp[i] = true;
                break;
            }
        }
    }
    dp[n]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_wb() { assert!(can_segment_words("applepenapple", &["apple", "pen"])); assert!(!can_segment_words("catsandog", &["cats", "dog", "sand", "and", "cat"])); } }"#
    ),
    task!(
        "rv98_079_rod_cutting",
        "dp_opt",
        "Given rod prices where `prices[len - 1]` is the price of a piece of length `len`, return the maximum revenue for total length `prices.len()`.",
        "pub fn max_rod_revenue(prices: &[u64]) -> u64",
        r#"pub fn max_rod_revenue(prices: &[u64]) -> u64 {
    let n = prices.len();
    let mut dp = vec![0u64; n + 1];
    for len in 1..=n {
        let mut best = 0u64;
        for cut in 1..=len {
            best = best.max(prices[cut - 1].saturating_add(dp[len - cut]));
        }
        dp[len] = best;
    }
    dp[n]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_rc() { assert_eq!(max_rod_revenue(&[1, 5, 8, 9, 10, 17, 17, 20]), 22); } }"#
    ),
    task!(
        "rv98_080_edit_count_min_del",
        "dp_opt",
        "Compute the minimum number of single-character deletions needed to make `a` and `b` equal (`|a| + |b| - 2 * LCS`).",
        "pub fn min_deletions_to_match(a: &str, b: &str) -> usize",
        r#"pub fn min_deletions_to_match(a: &str, b: &str) -> usize {
    let ca: Vec<char> = a.chars().collect();
    let cb: Vec<char> = b.chars().collect();
    let mut prev = vec![0usize; cb.len() + 1];
    let mut cur = vec![0usize; cb.len() + 1];
    for &x in &ca {
        cur[0] = 0;
        for (j, &y) in cb.iter().enumerate() {
            cur[j + 1] = if x == y { prev[j] + 1 } else { prev[j + 1].max(cur[j]) };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    ca.len() + cb.len() - 2 * prev[cb.len()]
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mdm() { assert_eq!(min_deletions_to_match("sea", "eat"), 2); } }"#
    ),
];

const BIT_AND_ENCODING: &[CuratedRustTask] = &[
    task!(
        "rv98_081_hex_encode_decode",
        "bit_bytes",
        "Implement lowercase hex encoding and checked hex decoding (rejecting odd length or non-hex bytes) returning `Option<Vec<u8>>`.",
        "pub fn hex_decode(input: &str) -> Option<Vec<u8>>",
        r#"pub fn hex_decode(input: &str) -> Option<Vec<u8>> {
    let b = input.as_bytes();
    if b.len() % 2 != 0 {
        return None;
    }
    let nibble = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(b.len() / 2);
    for pair in b.chunks_exact(2) {
        out.push((nibble(pair[0])? << 4) | nibble(pair[1])?);
    }
    Some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_hex() { assert_eq!(hex_decode("0aFF"), Some(vec![0x0a, 0xff])); assert_eq!(hex_decode("abc"), None); } }"#
    ),
    task!(
        "rv98_082_uleb128_decode",
        "bit_bytes",
        "Decode an unsigned LEB128 varint from `bytes`, returning `Some((value, bytes_consumed))` or `None` on truncation/overflow (> 10 bytes).",
        "pub fn decode_uleb128(bytes: &[u8]) -> Option<(u64, usize)>",
        r#"pub fn decode_uleb128(bytes: &[u8]) -> Option<(u64, usize)> {
    let mut val = 0u64;
    let mut shift = 0u32;
    for (idx, &b) in bytes.iter().enumerate().take(10) {
        let low = u64::from(b & 0x7f);
        if shift == 63 && low > 1 {
            return None;
        }
        val |= low << shift;
        if b & 0x80 == 0 {
            return Some((val, idx + 1));
        }
        shift += 7;
    }
    None
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_uleb() { assert_eq!(decode_uleb128(&[0xe5, 0x8e, 0x26, 0x99]), Some((624485, 3))); assert_eq!(decode_uleb128(&[0x80]), None); } }"#
    ),
    task!(
        "rv98_083_fnv1a_64",
        "bit_bytes",
        "Compute the standard 64-bit FNV-1a hash of `bytes` (`offset = 0xcbf29ce484222325`, `prime = 0x100000001b3`).",
        "pub fn fnv1a_64(bytes: &[u8]) -> u64",
        r#"pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_fnv() { assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325); assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8); } }"#
    ),
    task!(
        "rv98_084_gray_code",
        "bit_bytes",
        "Convert a 64-bit Gray code back to its binary `u64` integer.",
        "pub fn gray_to_binary(mut gray: u64) -> u64",
        r#"pub fn gray_to_binary(mut gray: u64) -> u64 {
    let mut bin = gray;
    while gray > 0 {
        gray >>= 1;
        bin ^= gray;
    }
    bin
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_gray() { for x in 0..32u64 { let g = x ^ (x >> 1); assert_eq!(gray_to_binary(g), x); } } }"#
    ),
    task!(
        "rv98_085_bit_pack_flags",
        "bit_bytes",
        "Set bits `[0..64)` specified by `indices` into a `u64` bitmask, returning `Err(bad_idx)` if any index is `>= 64`.",
        "pub fn pack_bitmask(indices: &[usize]) -> Result<u64, usize>",
        r#"pub fn pack_bitmask(indices: &[usize]) -> Result<u64, usize> {
    let mut mask = 0u64;
    for &idx in indices {
        if idx >= 64 {
            return Err(idx);
        }
        mask |= 1u64 << idx;
    }
    Ok(mask)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_pbm() { assert_eq!(pack_bitmask(&[0, 3, 5]), Ok(0b10_1001)); assert_eq!(pack_bitmask(&[2, 64]), Err(64)); } }"#
    ),
    task!(
        "rv98_086_base64_decode",
        "bit_bytes",
        "Decode standard Base64 (with `=` padding, rejecting whitespace or invalid chars) into `Option<Vec<u8>>`.",
        "pub fn base64_decode(input: &str) -> Option<Vec<u8>>",
        r#"pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let b = input.as_bytes();
    if b.is_empty() {
        return Some(Vec::new());
    }
    if b.len() % 4 != 0 {
        return None;
    }
    let val = |c: u8| -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((b.len() / 4) * 3);
    for (ci, chunk) in b.chunks_exact(4).enumerate() {
        let is_last = ci + 1 == b.len() / 4;
        if (chunk[2] == b'=' || chunk[3] == b'=') && !is_last {
            return None;
        }
        let a = val(chunk[0])?;
        let b0 = val(chunk[1])?;
        if chunk[2] == b'=' {
            if chunk[3] != b'=' || (b0 & 0x0f) != 0 {
                return None;
            }
            out.push((a << 2) | (b0 >> 4));
        } else if chunk[3] == b'=' {
            let c = val(chunk[2])?;
            if (c & 0x03) != 0 {
                return None;
            }
            out.push((a << 2) | (b0 >> 4));
            out.push((b0 << 4) | (c >> 2));
        } else {
            let c = val(chunk[2])?;
            let d = val(chunk[3])?;
            out.push((a << 2) | (b0 >> 4));
            out.push((b0 << 4) | (c >> 2));
            out.push((c << 6) | d);
        }
    }
    Some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_b64d() { assert_eq!(base64_decode("dm94"), Some(b"vox".to_vec())); assert_eq!(base64_decode("YWI="), Some(b"ab".to_vec())); assert_eq!(base64_decode("YQ=="), Some(b"a".to_vec())); assert_eq!(base64_decode("bad"), None); } }"#
    ),
    task!(
        "rv98_087_crc32_ieee",
        "bit_bytes",
        "Compute the standard IEEE 802.3 CRC-32 checksum (`0xEDB88320` reflected polynomial) over `data`.",
        "pub fn crc32_ieee(data: &[u8]) -> u32",
        r#"pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_crc() { assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926); } }"#
    ),
    task!(
        "rv98_088_utf8_len",
        "bit_bytes",
        "Validate whether `bytes` is a sequence of valid UTF-8 characters and return the scalar count, or `None` without calling `str::from_utf8`.",
        "pub fn count_valid_utf8_chars(bytes: &[u8]) -> Option<usize>",
        r#"pub fn count_valid_utf8_chars(bytes: &[u8]) -> Option<usize> {
    let mut i = 0usize;
    let mut chars = 0usize;
    while i < bytes.len() {
        let b0 = bytes[i];
        let (len, cp) = if b0 < 0x80 {
            (1usize, u32::from(b0))
        } else if (b0 & 0xE0) == 0xC0 {
            if i + 1 >= bytes.len() || (bytes[i + 1] & 0xC0) != 0x80 {
                return None;
            }
            let v = (u32::from(b0 & 0x1F) << 6) | u32::from(bytes[i + 1] & 0x3F);
            if v < 0x80 { return None; }
            (2, v)
        } else if (b0 & 0xF0) == 0xE0 {
            if i + 2 >= bytes.len() || (bytes[i + 1] & 0xC0) != 0x80 || (bytes[i + 2] & 0xC0) != 0x80 {
                return None;
            }
            let v = (u32::from(b0 & 0x0F) << 12) | (u32::from(bytes[i + 1] & 0x3F) << 6) | u32::from(bytes[i + 2] & 0x3F);
            if v < 0x800 || (0xD800..=0xDFFF).contains(&v) { return None; }
            (3, v)
        } else if (b0 & 0xF8) == 0xF0 {
            if i + 3 >= bytes.len() || (bytes[i + 1] & 0xC0) != 0x80 || (bytes[i + 2] & 0xC0) != 0x80 || (bytes[i + 3] & 0xC0) != 0x80 {
                return None;
            }
            let v = (u32::from(b0 & 0x07) << 18) | (u32::from(bytes[i + 1] & 0x3F) << 12) | (u32::from(bytes[i + 2] & 0x3F) << 6) | u32::from(bytes[i + 3] & 0x3F);
            if !(0x1_0000..=0x10_FFFF).contains(&v) { return None; }
            (4, v)
        } else {
            return None;
        };
        let _ = cp;
        i += len;
        chars += 1;
    }
    Some(chars)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_u8() { assert_eq!(count_valid_utf8_chars("α🚀b".as_bytes()), Some(3)); assert_eq!(count_valid_utf8_chars(&[0xC0, 0xAF]), None); } }"#
    ),
    task!(
        "rv98_089_xor_checksum_chunks",
        "bit_bytes",
        "Pad `data` with trailing zeros to a multiple of 4 bytes and XOR all little-endian `u32` words together.",
        "pub fn xor_fold_u32_le(data: &[u8]) -> u32",
        r#"pub fn xor_fold_u32_le(data: &[u8]) -> u32 {
    let mut acc = 0u32;
    for chunk in data.chunks(4) {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        acc ^= u32::from_le_bytes(word);
    }
    acc
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_xf() { assert_eq!(xor_fold_u32_le(&[1, 0, 0, 0, 3]), 2); } }"#
    ),
    task!(
        "rv98_090_unpack_nibbles",
        "bit_bytes",
        "Expand each byte in `bytes` into two 4-bit nibbles `(high, low)` in a flat `Vec<u8>`.",
        "pub fn unpack_nibbles(bytes: &[u8]) -> Vec<u8>",
        r#"pub fn unpack_nibbles(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(b >> 4);
        out.push(b & 0x0f);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_un() { assert_eq!(unpack_nibbles(&[0x3A, 0x0F]), vec![3, 10, 0, 15]); } }"#
    ),
];

const ITERATOR_AND_TRAITS: &[CuratedRustTask] = &[
    task!(
        "rv98_091_intersperse_iter",
        "iter_trait",
        "Implement a custom generic `Iterator` adapter `intersperse_vec<I>(iter: I, sep: I::Item) -> Vec<I::Item>` inserting `sep` between consecutive items.",
        "pub fn intersperse_collect<I: IntoIterator>(iter: I, sep: I::Item) -> Vec<I::Item> where I::Item: Clone",
        r#"pub fn intersperse_collect<I: IntoIterator>(iter: I, sep: I::Item) -> Vec<I::Item>
where
    I::Item: Clone,
{
    let mut out = Vec::new();
    let mut it = iter.into_iter();
    if let Some(first) = it.next() {
        out.push(first);
        for item in it {
            out.push(sep.clone());
            out.push(item);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_isp() { assert_eq!(intersperse_collect([1, 2, 3], 0), vec![1, 0, 2, 0, 3]); assert!(intersperse_collect::<[i32; 0]>([], 0).is_empty()); } }"#
    ),
    task!(
        "rv98_092_batch_iter_struct",
        "iter_trait",
        "Define `struct Batcher<I> { ... }` implementing `Iterator<Item = Vec<T>>` yielding fixed-size chunks (last chunk smaller if non-empty), plus `pub fn collect_batches<T>(items: Vec<T>, size: usize) -> Vec<Vec<T>>` (panicking if `size == 0` or clamping `size.max(1)` — clamp `size.max(1)`).",
        "pub fn collect_batches<T>(items: Vec<T>, batch_size: usize) -> Vec<Vec<T>>",
        r#"pub struct Batcher<I: Iterator> {
    iter: I,
    size: usize,
}

impl<I: Iterator> Batcher<I> {
    pub fn new(iter: I, size: usize) -> Self {
        Self { iter, size: size.max(1) }
    }
}

impl<I: Iterator> Iterator for Batcher<I> {
    type Item = Vec<I::Item>;
    fn next(&mut self) -> Option<Self::Item> {
        let mut batch = Vec::with_capacity(self.size);
        for _ in 0..self.size {
            match self.iter.next() {
                Some(x) => batch.push(x),
                None => break,
            }
        }
        (!batch.is_empty()).then_some(batch)
    }
}

pub fn collect_batches<T>(items: Vec<T>, batch_size: usize) -> Vec<Vec<T>> {
    Batcher::new(items.into_iter(), batch_size).collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_bat() { assert_eq!(collect_batches(vec![1, 2, 3, 4, 5], 2), vec![vec![1, 2], vec![3, 4], vec![5]]); } }"#
    ),
    task!(
        "rv98_093_cartesian_pairs",
        "iter_trait",
        "Produce the Cartesian product pairs `(a, b)` preserving row-major order.",
        "pub fn cartesian_product<A: Clone, B: Clone>(xs: &[A], ys: &[B]) -> Vec<(A, B)>",
        r#"pub fn cartesian_product<A: Clone, B: Clone>(xs: &[A], ys: &[B]) -> Vec<(A, B)> {
    let mut out = Vec::with_capacity(xs.len() * ys.len());
    for a in xs {
        for b in ys {
            out.push((a.clone(), b.clone()));
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_cp() { assert_eq!(cartesian_product(&[1, 2], &["a", "b"]), vec![(1, "a"), (1, "b"), (2, "a"), (2, "b")]); } }"#
    ),
    task!(
        "rv98_094_transpose_vecs",
        "iter_trait",
        "Transpose a ragged `Vec<Vec<T>>` into columns stopping at the shortest row length (like `izip!`), returning empty if input is empty.",
        "pub fn zip_columns<T: Clone>(rows: &[Vec<T>]) -> Vec<Vec<T>>",
        r#"pub fn zip_columns<T: Clone>(rows: &[Vec<T>]) -> Vec<Vec<T>> {
    let Some(min_len) = rows.iter().map(Vec::len).min() else {
        return Vec::new();
    };
    (0..min_len)
        .map(|col| rows.iter().map(|r| r[col].clone()).collect())
        .collect()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_zc() { assert_eq!(zip_columns(&[vec![1, 2, 3], vec![4, 5]]), vec![vec![1, 4], vec![2, 5]]); } }"#
    ),
    task!(
        "rv98_095_fold_running_stats",
        "iter_trait",
        "Define `RunningStats` supporting Welford single-pass mean and population variance (`update(&mut self, x: f64)`, `count()`, `mean()`, `variance()`), plus `pub fn summarize_stats(xs: &[f64]) -> (usize, f64, f64)`.",
        "pub fn summarize_stats(xs: &[f64]) -> (usize, f64, f64)",
        r#"#[derive(Debug, Default, Clone)]
pub struct RunningStats {
    count: usize,
    mean: f64,
    m2: f64,
}

impl RunningStats {
    pub fn update(&mut self, x: f64) {
        self.count += 1;
        let delta = x - self.mean;
        self.mean += delta / (self.count as f64);
        let delta2 = x - self.mean;
        self.m2 += delta * delta2;
    }

    pub fn variance(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.m2 / (self.count as f64)
        }
    }
}

pub fn summarize_stats(xs: &[f64]) -> (usize, f64, f64) {
    let mut st = RunningStats::default();
    for &x in xs {
        st.update(x);
    }
    (st.count, st.mean, st.variance())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_st() { let (n, m, v) = summarize_stats(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]); assert_eq!(n, 8); assert!((m - 5.0).abs() < 1e-9); assert!((v - 4.0).abs() < 1e-9); } }"#
    ),
    task!(
        "rv98_096_display_join",
        "iter_trait",
        "Join any iterator of `Display` items with `sep` using a single `String` allocation buffer (`std::fmt::Write`).",
        "pub fn join_display<I>(iter: I, sep: &str) -> String where I: IntoIterator, I::Item: std::fmt::Display",
        r#"pub fn join_display<I>(iter: I, sep: &str) -> String
where
    I: IntoIterator,
    I::Item: std::fmt::Display,
{
    use std::fmt::Write;
    let mut out = String::new();
    for (idx, item) in iter.into_iter().enumerate() {
        if idx > 0 {
            out.push_str(sep);
        }
        let _ = write!(out, "{item}");
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_jd() { assert_eq!(join_display([10, 20, 30], "::"), "10::20::30"); } }"#
    ),
    task!(
        "rv98_097_peekable_dedup",
        "iter_trait",
        "Yield adjacent-deduplicated items from an iterator into a `Vec` using `Peekable` (`Eq`).",
        "pub fn dedup_consecutive_iter<I>(iter: I) -> Vec<I::Item> where I: IntoIterator, I::Item: PartialEq",
        r#"pub fn dedup_consecutive_iter<I>(iter: I) -> Vec<I::Item>
where
    I: IntoIterator,
    I::Item: PartialEq,
{
    let mut out = Vec::new();
    let mut it = iter.into_iter().peekable();
    while let Some(cur) = it.next() {
        while it.peek().is_some_and(|nxt| *nxt == cur) {
            let _ = it.next();
        }
        out.push(cur);
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_dci() { assert_eq!(dedup_consecutive_iter([1, 1, 2, 1, 3, 3]), vec![1, 2, 1, 3]); } }"#
    ),
    task!(
        "rv98_098_min_max_pair",
        "iter_trait",
        "Return `Some((min, max))` in a single pass over any `Ord + Clone` iterator, or `None` if empty.",
        "pub fn min_and_max<I>(iter: I) -> Option<(I::Item, I::Item)> where I: IntoIterator, I::Item: Ord + Clone",
        r#"pub fn min_and_max<I>(iter: I) -> Option<(I::Item, I::Item)>
where
    I: IntoIterator,
    I::Item: Ord + Clone,
{
    let mut it = iter.into_iter();
    let first = it.next()?;
    let mut lo = first.clone();
    let mut hi = first;
    for item in it {
        if item < lo {
            lo = item.clone();
        }
        if item > hi {
            hi = item;
        }
    }
    Some((lo, hi))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mm() { assert_eq!(min_and_max([4, 9, -2, 7]), Some((-2, 9))); assert_eq!(min_and_max(std::iter::empty::<i32>()), None); } }"#
    ),
    task!(
        "rv98_099_binary_tree_inorder",
        "iter_trait",
        "Define a recursive `enum Tree<T> { Empty, Node { val: T, left: Box<Tree<T>>, right: Box<Tree<T>> } }` and return its iterative in-order traversal `Vec<T>`.",
        "pub fn tree_inorder<T: Clone>(root: &Tree<T>) -> Vec<T>",
        r#"pub enum Tree<T> {
    Empty,
    Node {
        val: T,
        left: Box<Tree<T>>,
        right: Box<Tree<T>>,
    },
}

pub fn tree_inorder<T: Clone>(root: &Tree<T>) -> Vec<T> {
    let mut out = Vec::new();
    let mut stack = Vec::new();
    let mut cur = root;
    loop {
        while let Tree::Node { val: _, left, right: _ } = cur {
            stack.push(cur);
            cur = left;
        }
        let Some(node) = stack.pop() else {
            break;
        };
        if let Tree::Node { val, left: _, right } = node {
            out.push(val.clone());
            cur = right;
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_tin() { let t = Tree::Node { val: 2, left: Box::new(Tree::Node { val: 1, left: Box::new(Tree::Empty), right: Box::new(Tree::Empty) }), right: Box::new(Tree::Node { val: 3, left: Box::new(Tree::Empty), right: Box::new(Tree::Empty) }) }; assert_eq!(tree_inorder(&t), vec![1, 2, 3]); } }"#
    ),
    task!(
        "rv98_100_try_fold_shortcircuit",
        "iter_trait",
        "Parse all whitespace-delimited `i64` tokens from `s` and compute their checked sum, stopping immediately on the first bad token or overflow with `Err(String)`.",
        "pub fn sum_parsed_i64(s: &str) -> Result<i64, String>",
        r#"pub fn sum_parsed_i64(s: &str) -> Result<i64, String> {
    s.split_whitespace().try_fold(0i64, |acc, tok| {
        let v = tok
            .parse::<i64>()
            .map_err(|_| format!("invalid integer token: {tok}"))?;
        acc.checked_add(v)
            .ok_or_else(|| "integer addition overflow".to_string())
    })
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_sp() { assert_eq!(sum_parsed_i64("10 -3 5"), Ok(12)); assert!(sum_parsed_i64("10 oops 5").is_err()); } }"#
    ),
];

const ERROR_AND_VALIDATION: &[CuratedRustTask] = &[
    task!(
        "rv98_101_bounded_retry_delay",
        "result_err",
        "Compute deterministic exponential backoff milliseconds `base_ms * 2^attempt` capped at `cap_ms`, returning `Err(())` if `base_ms == 0` or `cap_ms < base_ms`.",
        "pub fn backoff_delay_ms(attempt: u32, base_ms: u64, cap_ms: u64) -> Result<u64, ()>",
        r#"pub fn backoff_delay_ms(attempt: u32, base_ms: u64, cap_ms: u64) -> Result<u64, ()> {
    if base_ms == 0 || cap_ms < base_ms {
        return Err(());
    }
    let mult = 1u64.checked_shl(attempt.min(62)).unwrap_or(u64::MAX);
    Ok(base_ms.saturating_mul(mult).min(cap_ms))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_bk() { assert_eq!(backoff_delay_ms(0, 100, 5000), Ok(100)); assert_eq!(backoff_delay_ms(10, 100, 5000), Ok(5000)); assert_eq!(backoff_delay_ms(1, 0, 10), Err(())); } }"#
    ),
    task!(
        "rv98_102_validate_env_key",
        "result_err",
        "Validate a POSIX environment variable key (`[A-Z_][A-Z0-9_]*`, non-empty, len `<= 128`), returning a descriptive `Err(&'static str)` otherwise.",
        "pub fn validate_env_name(name: &str) -> Result<(), &'static str>",
        r#"pub fn validate_env_name(name: &str) -> Result<(), &'static str> {
    let b = name.as_bytes();
    if b.is_empty() {
        return Err("empty key");
    }
    if b.len() > 128 {
        return Err("key too long");
    }
    if !(b[0].is_ascii_uppercase() || b[0] == b'_') {
        return Err("invalid leading character");
    }
    if !b[1..].iter().all(|&c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_') {
        return Err("invalid body character");
    }
    Ok(())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_evn() { assert_eq!(validate_env_name("VOX_HOME_1"), Ok(())); assert!(validate_env_name("1ABC").is_err()); assert!(validate_env_name("bad-name").is_err()); } }"#
    ),
    task!(
        "rv98_103_checked_date_ymd",
        "result_err",
        "Validate a proleptic Gregorian `(year, month, day)` triple (`1 <= year <= 9999`, `1 <= month <= 12`, valid day including leap-year Feb 29).",
        "pub fn is_valid_ymd(year: u16, month: u8, day: u8) -> bool",
        r#"pub fn is_valid_ymd(year: u16, month: u8, day: u8) -> bool {
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || day == 0 {
        return false;
    }
    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => return false,
    };
    day <= max_day
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ymd() { assert!(is_valid_ymd(2024, 2, 29)); assert!(!is_valid_ymd(2023, 2, 29)); assert!(!is_valid_ymd(1900, 2, 29)); assert!(is_valid_ymd(2000, 2, 29)); } }"#
    ),
    task!(
        "rv98_104_parse_human_bytes",
        "result_err",
        "Parse a byte size literal like `\"512B\"`, `\"4KiB\"`, `\"2MiB\"`, `\"1GB\"` (case-insensitive, plain integer treated as bytes), returning `Err(())` on invalid/overflow.",
        "pub fn parse_byte_size(spec: &str) -> Result<u64, ()>",
        r#"pub fn parse_byte_size(spec: &str) -> Result<u64, ()> {
    let s = spec.trim();
    if s.is_empty() {
        return Err(());
    }
    let split = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let num: u64 = s[..split].parse().map_err(|_| ())?;
    let unit = s[split..].trim().to_ascii_lowercase();
    let mult: u64 = match unit.as_str() {
        "" | "b" => 1,
        "k" | "kb" => 1_000,
        "kib" => 1024,
        "m" | "mb" => 1_000_000,
        "mib" => 1024 * 1024,
        "g" | "gb" => 1_000_000_000,
        "gib" => 1024 * 1024 * 1024,
        _ => return Err(()),
    };
    num.checked_mul(mult).ok_or(())
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_pbs() { assert_eq!(parse_byte_size("4KiB"), Ok(4096)); assert_eq!(parse_byte_size("2MB"), Ok(2_000_000)); assert_eq!(parse_byte_size("bad"), Err(())); } }"#
    ),
    task!(
        "rv98_105_safe_percent_ratio",
        "result_err",
        "Compute `(numerator * 100.0) / denominator` rounded to 2 decimal places (`f64`), returning `None` if `denominator == 0` or inputs are non-finite.",
        "pub fn pct_2dp(numerator: u64, denominator: u64) -> Option<f64>",
        r#"pub fn pct_2dp(numerator: u64, denominator: u64) -> Option<f64> {
    if denominator == 0 {
        return None;
    }
    let raw = (numerator as f64 * 100.0) / (denominator as f64);
    raw.is_finite().then(|| (raw * 100.0).round() / 100.0)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_pct() { assert_eq!(pct_2dp(1, 3), Some(33.33)); assert_eq!(pct_2dp(5, 0), None); } }"#
    ),
    task!(
        "rv98_106_parse_uuid_v4_shape",
        "result_err",
        "Validate whether `s` is a canonical hyphenated 36-character hex UUID (`8-4-4-4-12`).",
        "pub fn is_valid_uuid_hex(s: &str) -> bool",
        r#"pub fn is_valid_uuid_hex(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 {
        return false;
    }
    for (idx, &ch) in b.iter().enumerate() {
        if matches!(idx, 8 | 13 | 18 | 23) {
            if ch != b'-' {
                return false;
            }
        } else if !ch.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_uuid() { assert!(is_valid_uuid_hex("550e8400-e29b-41d4-a716-446655440000")); assert!(!is_valid_uuid_hex("550e8400-e29b-41d4-a716-44665544000g")); } }"#
    ),
    task!(
        "rv98_107_validate_cli_flag",
        "result_err",
        "Parse a `--key=value` or `--key` CLI flag slice returning `Ok((key, Option<value>))`, rejecting missing `--` or empty key.",
        "pub fn parse_long_flag(arg: &str) -> Result<(&str, Option<&str>), &'static str>",
        r#"pub fn parse_long_flag(arg: &str) -> Result<(&str, Option<&str>), &'static str> {
    let body = arg.strip_prefix("--").ok_or("missing -- prefix")?;
    if body.is_empty() {
        return Err("empty flag name");
    }
    if let Some((k, v)) = body.split_once('=') {
        if k.is_empty() {
            return Err("empty flag key before =");
        }
        Ok((k, Some(v)))
    } else {
        Ok((body, None))
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_plf() { assert_eq!(parse_long_flag("--seed=42"), Ok(("seed", Some("42")))); assert_eq!(parse_long_flag("--resume"), Ok(("resume", None))); assert!(parse_long_flag("-s").is_err()); } }"#
    ),
    task!(
        "rv98_108_merge_config_layers",
        "result_err",
        "Layer configuration maps from lowest to highest precedence (ignoring blank-whitespace keys) and return the merged `BTreeMap<String, String>`.",
        "pub fn merge_config_layers(layers: &[std::collections::BTreeMap<String, String>]) -> std::collections::BTreeMap<String, String>",
        r#"pub fn merge_config_layers(
    layers: &[std::collections::BTreeMap<String, String>],
) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for layer in layers {
        for (k, v) in layer {
            let trimmed = k.trim();
            if !trimmed.is_empty() {
                out.insert(trimmed.to_string(), v.clone());
            }
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mcl() { let mut a = std::collections::BTreeMap::new(); a.insert("k".into(), "1".into()); let mut b = std::collections::BTreeMap::new(); b.insert("k".into(), "2".into()); assert_eq!(merge_config_layers(&[a, b]).get("k").map(String::as_str), Some("2")); } }"#
    ),
    task!(
        "rv98_109_bounded_queue_push",
        "result_err",
        "Define `BoundedRing<T>` with capacity `cap`: `push` returns `Ok(())` or `Err(item)` when full; `pop` removes oldest item.",
        "pub fn run_bounded_ops(cap: usize, inputs: &[i32]) -> (Vec<i32>, Vec<i32>)",
        r#"pub struct BoundedRing<T> {
    buf: std::collections::VecDeque<T>,
    cap: usize,
}

impl<T> BoundedRing<T> {
    pub fn new(cap: usize) -> Self {
        Self { buf: std::collections::VecDeque::with_capacity(cap), cap }
    }
    pub fn push(&mut self, item: T) -> Result<(), T> {
        if self.buf.len() >= self.cap {
            Err(item)
        } else {
            self.buf.push_back(item);
            Ok(())
        }
    }
    pub fn pop(&mut self) -> Option<T> {
        self.buf.pop_front()
    }
}

pub fn run_bounded_ops(cap: usize, inputs: &[i32]) -> (Vec<i32>, Vec<i32>) {
    let mut ring = BoundedRing::new(cap);
    let mut rejected = Vec::new();
    for &x in inputs {
        if let Err(r) = ring.push(x) {
            rejected.push(r);
        }
    }
    let mut drained = Vec::new();
    while let Some(v) = ring.pop() {
        drained.push(v);
    }
    (drained, rejected)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_br() { assert_eq!(run_bounded_ops(2, &[10, 20, 30]), (vec![10, 20], vec![30])); } }"#
    ),
    task!(
        "rv98_110_check_balanced_html_tags",
        "result_err",
        "Validate simple XML-like open/close tags (`<tag>` and `</tag>`, ignoring self-closing `<tag/>`) checking proper nesting.",
        "pub fn validate_xml_tag_nesting(doc: &str) -> bool",
        r#"pub fn validate_xml_tag_nesting(doc: &str) -> bool {
    let mut stack: Vec<&str> = Vec::new();
    let mut rest = doc;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else {
            return false;
        };
        let raw_tag = after[..close].trim();
        rest = &after[close + 1..];
        if raw_tag.is_empty() || raw_tag.ends_with('/') {
            continue;
        }
        if let Some(name) = raw_tag.strip_prefix('/') {
            if stack.pop() != Some(name.trim()) {
                return false;
            }
        } else {
            let tag_name = raw_tag.split_whitespace().next().unwrap_or("");
            if tag_name.is_empty() {
                return false;
            }
            stack.push(tag_name);
        }
    }
    stack.is_empty()
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_xml() { assert!(validate_xml_tag_nesting("<tool_call><function name=\"x\"/><arg>1</arg></tool_call>")); assert!(!validate_xml_tag_nesting("<a><b></a></b>")); } }"#
    ),
];

const FORMAT_AND_PARSER: &[CuratedRustTask] = &[
    task!(
        "rv98_111_toml_kv_simple",
        "format_parse",
        "Parse flat `key = \"value\"` or bare `key = value` lines (skipping `#` comments and blank lines) into a `BTreeMap<String, String>`, rejecting duplicate or malformed lines.",
        "pub fn parse_flat_kv_config(src: &str) -> Result<std::collections::BTreeMap<String, String>, usize>",
        r#"pub fn parse_flat_kv_config(
    src: &str,
) -> Result<std::collections::BTreeMap<String, String>, usize> {
    let mut map = std::collections::BTreeMap::new();
    for (idx, line) in src.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let Some((k, v)) = t.split_once('=') else {
            return Err(idx + 1);
        };
        let key = k.trim();
        let val = v.trim().trim_matches('"');
        if key.is_empty() || map.contains_key(key) {
            return Err(idx + 1);
        }
        map.insert(key.to_string(), val.to_string());
    }
    Ok(map)
}"#,
        r##"#[cfg(test)] mod tests { use super::*; #[test] fn test_fk() { let m = parse_flat_kv_config("# c\nhost = \"127.0.0.1\"\nport = 8080").unwrap(); assert_eq!(m["host"], "127.0.0.1"); assert_eq!(m["port"], "8080"); } }"##
    ),
    task!(
        "rv98_112_format_duration_hms",
        "format_parse",
        "Format `total_secs` cleanly into compact human text like `\"2h 5m 9s\"` omitting zero higher units (returning `\"0s\"` for `0`).",
        "pub fn format_duration_hms(total_secs: u64) -> String",
        r#"pub fn format_duration_hms(total_secs: u64) -> String {
    if total_secs == 0 {
        return "0s".to_string();
    }
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    let mut parts = Vec::new();
    if h > 0 {
        parts.push(format!("{h}h"));
    }
    if m > 0 {
        parts.push(format!("{m}m"));
    }
    if s > 0 {
        parts.push(format!("{s}s"));
    }
    parts.join(" ")
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_fdh() { assert_eq!(format_duration_hms(7509), "2h 5m 9s"); assert_eq!(format_duration_hms(0), "0s"); assert_eq!(format_duration_hms(120), "2m"); } }"#
    ),
    task!(
        "rv98_113_markdown_table_rows",
        "format_parse",
        "Parse rows of a pipe-delimited Markdown table (skipping the `|---|---|` separator row) into trimmed cell vectors.",
        "pub fn parse_markdown_table(md: &str) -> Vec<Vec<String>>",
        r#"pub fn parse_markdown_table(md: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for line in md.lines() {
        let t = line.trim();
        if !t.starts_with('|') {
            continue;
        }
        let inner = t.trim_matches('|');
        let cells: Vec<String> = inner.split('|').map(|c| c.trim().to_string()).collect();
        let is_sep = !cells.is_empty()
            && cells
                .iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':'));
        if !is_sep {
            rows.push(cells);
        }
    }
    rows
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_mt() { let md = "| a | b |\n|---|---|\n| 1 | 2 |"; assert_eq!(parse_markdown_table(md), vec![vec!["a", "b"], vec!["1", "2"]]); } }"#
    ),
    task!(
        "rv98_114_semver_satisfies_caret",
        "format_parse",
        "Check if candidate `(maj, min, pat)` satisfies Cargo caret requirement `^(req_maj, req_min, req_pat)` cleanly (covering `0.0.x`, `0.y.z`, and `x.y.z`).",
        "pub fn semver_matches_caret(cand: (u64, u64, u64), req: (u64, u64, u64)) -> bool",
        r#"pub fn semver_matches_caret(cand: (u64, u64, u64), req: (u64, u64, u64)) -> bool {
    if cand < req {
        return false;
    }
    if req.0 > 0 {
        cand.0 == req.0
    } else if req.1 > 0 {
        cand.0 == 0 && cand.1 == req.1
    } else {
        cand.0 == 0 && cand.1 == 0 && cand.2 == req.2
    }
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_sv() { assert!(semver_matches_caret((1, 5, 0), (1, 2, 3))); assert!(!semver_matches_caret((2, 0, 0), (1, 2, 3))); assert!(semver_matches_caret((0, 2, 9), (0, 2, 3))); assert!(!semver_matches_caret((0, 3, 0), (0, 2, 3))); } }"#
    ),
    task!(
        "rv98_115_unquote_rust_raw_or_quoted",
        "format_parse",
        "Parse a simple double-quoted string with `\\n`, `\\t`, `\\\\`, `\\\"` escapes, returning `None` if unclosed or invalid escape.",
        "pub fn unescape_double_quoted(lit: &str) -> Option<String>",
        r#"pub fn unescape_double_quoted(lit: &str) -> Option<String> {
    let inner = lit.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                _ => return None,
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_udq() { assert_eq!(unescape_double_quoted("\"a\\nb\\\"c\"").as_deref(), Some("a\nb\"c")); assert_eq!(unescape_double_quoted("\"\\q\""), None); } }"#
    ),
    task!(
        "rv98_116_extract_fenced_blocks",
        "format_parse",
        "Extract `(info_string, body)` pairs for all triple-backtick fenced blocks in Markdown `doc`.",
        "pub fn extract_code_fences(doc: &str) -> Vec<(String, String)>",
        r#"pub fn extract_code_fences(doc: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut in_fence = false;
    let mut lang = String::new();
    let mut body = Vec::new();
    for line in doc.lines() {
        let t = line.trim_start();
        if !in_fence {
            if let Some(info) = t.strip_prefix("```") {
                in_fence = true;
                lang = info.trim().to_string();
                body.clear();
            }
        } else if t.starts_with("```") {
            out.push((std::mem::take(&mut lang), body.join("\n")));
            in_fence = false;
        } else {
            body.push(line);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_ecf() { let d = "hi\n```rust\nfn x() {}\n```\nend"; assert_eq!(extract_code_fences(d), vec![("rust".into(), "fn x() {}".into())]); } }"#
    ),
    task!(
        "rv98_117_parse_frontmatter_title",
        "format_parse",
        "Extract the YAML frontmatter `key` string values (`title`, `status`, etc.) when bounded by leading `---` lines.",
        "pub fn extract_frontmatter_kv(doc: &str) -> std::collections::BTreeMap<String, String>",
        r#"pub fn extract_frontmatter_kv(doc: &str) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    let mut lines = doc.lines();
    if lines.next().map(str::trim) != Some("---") {
        return map;
    }
    for line in lines {
        if line.trim() == "---" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            if !key.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    map
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_fm() { let d = "---\ntitle: \"Guide\"\ncategory: docs\n---\n# Hi"; let m = extract_frontmatter_kv(d); assert_eq!(m["title"], "Guide"); assert_eq!(m["category"], "docs"); } }"#
    ),
    task!(
        "rv98_118_unified_diff_hunk_parse",
        "format_parse",
        "Parse a unified diff hunk header `@@ -a,b +c,d @@` (with optional `,len` defaulting to `1`) returning `Some(((old_start, old_len), (new_start, new_len)))`.",
        "pub fn parse_hunk_header(line: &str) -> Option<((usize, usize), (usize, usize))>",
        r#"pub fn parse_hunk_header(line: &str) -> Option<((usize, usize), (usize, usize))> {
    let inner = line.trim().strip_prefix("@@")?.split("@@").next()?.trim();
    let mut parts = inner.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;
    let parse_span = |s: &str| -> Option<(usize, usize)> {
        if let Some((a, b)) = s.split_once(',') {
            Some((a.parse().ok()?, b.parse().ok()?))
        } else {
            Some((s.parse().ok()?, 1))
        }
    };
    Some((parse_span(old_part)?, parse_span(new_part)?))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_phh() { assert_eq!(parse_hunk_header("@@ -10,4 +12 @@ fn foo()"), Some(((10, 4), (12, 1)))); assert_eq!(parse_hunk_header("not a hunk"), None); } }"#
    ),
    task!(
        "rv98_119_parse_cidr_tuple",
        "format_parse",
        "Parse an IPv4 CIDR string `\"a.b.c.d/prefix\"` (`0 <= prefix <= 32`) into `Some((u32_be, prefix))`.",
        "pub fn parse_ipv4_cidr(s: &str) -> Option<(u32, u8)>",
        r#"pub fn parse_ipv4_cidr(s: &str) -> Option<(u32, u8)> {
    let (ip_s, pref_s) = s.trim().split_once('/')?;
    let pref: u8 = pref_s.parse().ok()?;
    if pref > 32 {
        return None;
    }
    let mut octets = [0u8; 4];
    let mut count = 0usize;
    for part in ip_s.split('.') {
        if count >= 4 {
            return None;
        }
        octets[count] = part.parse().ok()?;
        count += 1;
    }
    (count == 4).then_some((u32::from_be_bytes(octets), pref))
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_cidr() { assert_eq!(parse_ipv4_cidr("192.168.1.0/24"), Some((0xC0A8_0100, 24))); assert_eq!(parse_ipv4_cidr("1.2.3.4/33"), None); } }"#
    ),
    task!(
        "rv98_120_csv_escape_row",
        "format_parse",
        "Format a slice of string cells as a RFC-4180 CSV line, quoting fields containing commas, quotes, CR, or LF.",
        "pub fn format_csv_row(cells: &[&str]) -> String",
        r#"pub fn format_csv_row(cells: &[&str]) -> String {
    let mut out = String::new();
    for (i, &cell) in cells.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        if cell.contains([',', '"', '\n', '\r']) {
            out.push('"');
            for ch in cell.chars() {
                if ch == '"' {
                    out.push_str("\"\"");
                } else {
                    out.push(ch);
                }
            }
            out.push('"');
        } else {
            out.push_str(cell);
        }
    }
    out
}"#,
        r#"#[cfg(test)] mod tests { use super::*; #[test] fn test_csv() { assert_eq!(format_csv_row(&["a", "b,c", "d\"e"]), "a,\"b,c\",\"d\"\"e\""); } }"#
    ),
];
