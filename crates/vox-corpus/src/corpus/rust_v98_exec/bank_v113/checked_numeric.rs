use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. Checked affine & polynomial transforms across integer types (16 tasks)
    for (ty, max_lit, name_sfx) in [
        ("u32", "u32::MAX", "u32"),
        ("u64", "u64::MAX", "u64"),
        ("i32", "i32::MAX", "i32"),
        ("i64", "i64::MAX", "i64"),
    ] {
        // Checked ax + b
        let fn_name = format!("checked_affine_{name_sfx}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Compute `a * x + b` for `{ty}` using checked multiplication and checked addition, returning `None` on overflow."),
            format!("pub fn {fn_name}(a: {ty}, x: {ty}, b: {ty}) -> Option<{ty}>"),
            format!("pub fn {fn_name}(a: {ty}, x: {ty}, b: {ty}) -> Option<{ty}> {{\n    a.checked_mul(x)?.checked_add(b)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_name}(3, 4, 5), Some(17)); assert_eq!({fn_name}({max_lit}, 2, 0), None); assert_eq!({fn_name}(1, {max_lit}, 1), None); }} }}"),
        ));
        seq += 1;

        // Checked weighted sum of slice
        let fn_name = format!("checked_dot_{name_sfx}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Return the checked dot product of two `{ty}` slices up to `a.len().min(b.len())`, returning `None` on overflow."),
            format!("pub fn {fn_name}(a: &[{ty}], b: &[{ty}]) -> Option<{ty}>"),
            format!("pub fn {fn_name}(a: &[{ty}], b: &[{ty}]) -> Option<{ty}> {{\n    let mut acc: {ty} = 0;\n    for (&x, &y) in a.iter().zip(b.iter()) {{\n        let prod = x.checked_mul(y)?;\n        acc = acc.checked_add(prod)?;\n    }}\n    Some(acc)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_name}(&[1, 2, 3], &[4, 5, 6]), Some(32)); assert_eq!({fn_name}(&[{max_lit}], &[2]), None); assert_eq!({fn_name}(&[], &[9]), Some(0)); }} }}"),
        ));
        seq += 1;

        // Horner polynomial evaluation (checked)
        let fn_name = format!("checked_poly_horner_{name_sfx}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Evaluate a polynomial with coefficients `coeffs` ordered from highest degree to constant term at `x` using Horner's method with checked `{ty}` arithmetic. Return `Some(0)` for an empty slice and `None` on overflow."),
            format!("pub fn {fn_name}(coeffs: &[{ty}], x: {ty}) -> Option<{ty}>"),
            format!("pub fn {fn_name}(coeffs: &[{ty}], x: {ty}) -> Option<{ty}> {{\n    let mut acc: {ty} = 0;\n    for &c in coeffs {{\n        acc = acc.checked_mul(x)?.checked_add(c)?;\n    }}\n    Some(acc)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_name}(&[2, 3, 5], 4), Some(49)); assert_eq!({fn_name}(&[], 10), Some(0)); assert_eq!({fn_name}(&[1, 0], {max_lit}), Some({max_lit})); assert_eq!({fn_name}(&[2, 0], {max_lit}), None); }} }}"),
        ));
        seq += 1;

        // Saturating clamped delta step
        let fn_name = format!("step_toward_{name_sfx}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Move `current` toward `target` by at most `max_step` (using saturating `{ty}` arithmetic so it never overflows or overshoots)."),
            format!("pub fn {fn_name}(current: {ty}, target: {ty}, max_step: {ty}) -> {ty}"),
            format!("pub fn {fn_name}(current: {ty}, target: {ty}, max_step: {ty}) -> {ty} {{\n    if current < target {{\n        let next = current.saturating_add(max_step);\n        if next > target {{ target }} else {{ next }}\n    }} else if current > target {{\n        let next = current.saturating_sub(max_step);\n        if next < target {{ target }} else {{ next }}\n    }} else {{\n        current\n    }}\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_name}(10, 25, 4), 14); assert_eq!({fn_name}(10, 12, 5), 12); assert_eq!({fn_name}(20, 12, 3), 17); assert_eq!({fn_name}(5, 5, 9), 5); }} }}"),
        ));
        seq += 1;
    }

    // 2. Modular arithmetic & number theory variants (16 tasks)
    for (modulus, label) in [
        (7u64, "mod7"),
        (97u64, "mod97"),
        (1000000007u64, "mod1e9_7"),
        (998244353u64, "mod998"),
    ] {
        let fn_pow = format!("pow_{label}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Compute `(base ^ exp) mod {modulus}` using binary exponentiation with `u128` intermediates to avoid overflow."),
            format!("pub fn {fn_pow}(base: u64, mut exp: u64) -> u64"),
            format!("pub fn {fn_pow}(base: u64, mut exp: u64) -> u64 {{\n    const M: u128 = {modulus};\n    let mut result: u128 = 1 % M;\n    let mut b: u128 = (base as u128) % M;\n    while exp > 0 {{\n        if exp & 1 == 1 {{\n            result = (result * b) % M;\n        }}\n        b = (b * b) % M;\n        exp >>= 1;\n    }}\n    result as u64\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_pow}(2, 0), 1); assert_eq!({fn_pow}(2, 10), 1024 % {modulus}); assert_eq!({fn_pow}(3, 5), 243 % {modulus}); }} }}"),
        ));
        seq += 1;

        let fn_inv = format!("mod_inv_{label}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Return the multiplicative inverse of `a` modulo prime `{modulus}`, or `None` if `a % {modulus} == 0`."),
            format!("pub fn {fn_inv}(a: u64) -> Option<u64>"),
            format!("pub fn {fn_inv}(a: u64) -> Option<u64> {{\n    const M: u128 = {modulus};\n    let mut b = (a as u128) % M;\n    if b == 0 {{ return None; }}\n    let mut exp = {modulus}u64 - 2;\n    let mut res: u128 = 1;\n    while exp > 0 {{\n        if exp & 1 == 1 {{ res = (res * b) % M; }}\n        b = (b * b) % M;\n        exp >>= 1;\n    }}\n    Some(res as u64)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_inv}(0), None); let inv = {fn_inv}(3).unwrap(); assert_eq!(((3u128 * inv as u128) % {modulus}u128) as u64, 1); }} }}"),
        ));
        seq += 1;

        let fn_sum = format!("geo_sum_{label}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Compute `(1 + r + r^2 + ... + r^(n-1)) mod {modulus}` for `n` terms (`0` when `n == 0`)."),
            format!("pub fn {fn_sum}(r: u64, n: u32) -> u64"),
            format!("pub fn {fn_sum}(r: u64, n: u32) -> u64 {{\n    const M: u128 = {modulus};\n    let r = (r as u128) % M;\n    let mut sum: u128 = 0;\n    let mut p: u128 = 1;\n    for _ in 0..n {{\n        sum = (sum + p) % M;\n        p = (p * r) % M;\n    }}\n    sum as u64\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_sum}(2, 0), 0); assert_eq!({fn_sum}(2, 4), 15 % {modulus}); assert_eq!({fn_sum}(1, 5), 5 % {modulus}); }} }}"),
        ));
        seq += 1;

        let fn_fact = format!("factorial_{label}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Compute `n! mod {modulus}` for `n: u32`."),
            format!("pub fn {fn_fact}(n: u32) -> u64"),
            format!("pub fn {fn_fact}(n: u32) -> u64 {{\n    const M: u128 = {modulus};\n    let mut acc: u128 = 1;\n    for k in 2..=(n as u128) {{\n        acc = (acc * k) % M;\n        if acc == 0 {{ break; }}\n    }}\n    acc as u64\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_fact}(0), 1); assert_eq!({fn_fact}(5), 120 % {modulus}); }} }}"),
        ));
        seq += 1;
    }

    // 3. Base conversion & digit analytics across bases (16 tasks)
    for (base, bname) in [(2u64, "bin"), (8u64, "oct"), (10u64, "dec"), (16u64, "hex")] {
        let fn_dsum = format!("digit_sum_{bname}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Return the sum of base-{base} digits of `n: u64`."),
            format!("pub fn {fn_dsum}(mut n: u64) -> u64"),
            format!("pub fn {fn_dsum}(mut n: u64) -> u64 {{\n    let mut s = 0u64;\n    while n > 0 {{\n        s += n % {base};\n        n /= {base};\n    }}\n    s\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_dsum}(0), 0); assert_eq!({fn_dsum}({base} + 1), 2); }} }}"),
        ));
        seq += 1;

        let fn_dlen = format!("digit_count_{bname}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Return the number of digits needed to represent `n: u64` in base {base} (defining `0` as having `1` digit)."),
            format!("pub fn {fn_dlen}(mut n: u64) -> u32"),
            format!("pub fn {fn_dlen}(mut n: u64) -> u32 {{\n    if n == 0 {{ return 1; }}\n    let mut c = 0u32;\n    while n > 0 {{\n        c += 1;\n        n /= {base};\n    }}\n    c\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_dlen}(0), 1); assert_eq!({fn_dlen}({base} - 1), 1); assert_eq!({fn_dlen}({base}), 2); }} }}"),
        ));
        seq += 1;

        let fn_pal = format!("is_palindrome_{bname}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Return `true` iff `n: u64` is a palindrome when written in base {base} without leading zeros."),
            format!("pub fn {fn_pal}(n: u64) -> bool"),
            format!("pub fn {fn_pal}(n: u64) -> bool {{\n    let mut digits = Vec::new();\n    let mut x = n;\n    loop {{\n        digits.push(x % {base});\n        x /= {base};\n        if x == 0 {{ break; }}\n    }}\n    digits.iter().eq(digits.iter().rev())\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert!({fn_pal}(0)); assert!({fn_pal}({base} + 1)); assert!(!{fn_pal}({base})); }} }}"),
        ));
        seq += 1;

        let fn_rev = format!("reverse_digits_{bname}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Reverse the base-{base} digits of `n: u64`, returning `None` if the reversed value overflows `u64`."),
            format!("pub fn {fn_rev}(mut n: u64) -> Option<u64>"),
            format!("pub fn {fn_rev}(mut n: u64) -> Option<u64> {{\n    let mut rev = 0u64;\n    while n > 0 {{\n        rev = rev.checked_mul({base})?.checked_add(n % {base})?;\n        n /= {base};\n    }}\n    Some(rev)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_rev}(0), Some(0)); assert_eq!({fn_rev}({base}), Some(1)); assert_eq!({fn_rev}({base} + 1), Some({base} + 1)); }} }}"),
        ));
        seq += 1;
    }

    // 4. Rounding, Euclidean alignment & fixed-point ratios (16 tasks)
    for (align, aname) in [
        (4u64, "align4"),
        (8u64, "align8"),
        (16u64, "align16"),
        (64u64, "align64"),
    ] {
        let fn_up = format!("round_up_{aname}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Round `n: u64` up to the nearest multiple of `{align}`, returning `None` on overflow."),
            format!("pub fn {fn_up}(n: u64) -> Option<u64>"),
            format!("pub fn {fn_up}(n: u64) -> Option<u64> {{\n    let rem = n % {align};\n    if rem == 0 {{ Some(n) }} else {{ n.checked_add({align} - rem) }}\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_up}(0), Some(0)); assert_eq!({fn_up}(1), Some({align})); assert_eq!({fn_up}({align}), Some({align})); assert_eq!({fn_up}(u64::MAX), None); }} }}"),
        ));
        seq += 1;

        let fn_dn = format!("round_down_{aname}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Round `n: u64` down to the nearest multiple of `{align}`."),
            format!("pub fn {fn_dn}(n: u64) -> u64"),
            format!("pub fn {fn_dn}(n: u64) -> u64 {{\n    n - (n % {align})\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_dn}(0), 0); assert_eq!({fn_dn}({align} - 1), 0); assert_eq!({fn_dn}({align} + 1), {align}); }} }}"),
        ));
        seq += 1;

        let fn_blk = format!("blocks_needed_{aname}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Return `ceil(bytes / {align})` using overflow-safe integer `div_ceil`."),
            format!("pub fn {fn_blk}(bytes: u64) -> u64"),
            format!("pub fn {fn_blk}(bytes: u64) -> u64 {{\n    bytes.div_ceil({align})\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_blk}(0), 0); assert_eq!({fn_blk}(1), 1); assert_eq!({fn_blk}({align} + 1), 2); }} }}"),
        ));
        seq += 1;

        let fn_eu = format!("euclid_bucket_{aname}");
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            format!("Return `(x.div_euclid({align}), x.rem_euclid({align}))` for signed `x: i64`."),
            format!("pub fn {fn_eu}(x: i64) -> (i64, i64)"),
            format!("pub fn {fn_eu}(x: i64) -> (i64, i64) {{\n    (x.div_euclid({align}), x.rem_euclid({align}))\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_eu}(-1), (-1, {align} - 1)); assert_eq!({fn_eu}({align}), (1, 0)); }} }}"),
        ));
        seq += 1;
    }

    // 5. Rational fractions, integer roots, combinatorics, & statistics (16 tasks)
    let extras: &[(&str, &str, &str, &str, &str)] = &[
        (
            "reduce_fraction",
            "Reduce a signed fraction `(num, den)` to lowest terms with a positive denominator; return `None` if `den == 0`.",
            "pub fn reduce_fraction(num: i64, den: i64) -> Option<(i64, i64)>",
            "pub fn reduce_fraction(num: i64, den: i64) -> Option<(i64, i64)> {\n    if den == 0 { return None; }\n    if num == 0 { return Some((0, 1)); }\n    let sign = if (num < 0) ^ (den < 0) { -1i128 } else { 1i128 };\n    let mut a = (num as i128).unsigned_abs();\n    let mut b = (den as i128).unsigned_abs();\n    while b != 0 { let r = a % b; a = b; b = r; }\n    let g = a;\n    let rn = sign * (((num as i128).unsigned_abs() / g) as i128);\n    let rd = ((den as i128).unsigned_abs() / g) as i128;\n    Some((i64::try_from(rn).ok()?, i64::try_from(rd).ok()?))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(reduce_fraction(6, -9), Some((-2, 3))); assert_eq!(reduce_fraction(0, -5), Some((0, 1))); assert_eq!(reduce_fraction(1, 0), None); } }",
        ),
        (
            "add_fractions",
            "Add two fractions `(n1, d1)` and `(n2, d2)` in lowest terms with positive denominator; return `None` if either denominator is zero or the result overflows `i64`.",
            "pub fn add_fractions(n1: i64, d1: i64, n2: i64, d2: i64) -> Option<(i64, i64)>",
            "pub fn add_fractions(n1: i64, d1: i64, n2: i64, d2: i64) -> Option<(i64, i64)> {\n    if d1 == 0 || d2 == 0 { return None; }\n    let mut num = (n1 as i128) * (d2 as i128) + (n2 as i128) * (d1 as i128);\n    let mut den = (d1 as i128) * (d2 as i128);\n    if den < 0 { num = -num; den = -den; }\n    if num == 0 { return Some((0, 1)); }\n    let mut a = num.unsigned_abs();\n    let mut b = den.unsigned_abs();\n    while b != 0 { let r = a % b; a = b; b = r; }\n    let g = a as i128;\n    Some((i64::try_from(num / g).ok()?, i64::try_from(den / g).ok()?))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(add_fractions(1, 6, 1, 3), Some((1, 2))); assert_eq!(add_fractions(1, 2, -1, 2), Some((0, 1))); assert_eq!(add_fractions(1, 0, 1, 2), None); } }",
        ),
        (
            "isqrt_floor_u64",
            "Compute `floor(sqrt(n))` for any `u64` using integer binary search without floating-point rounding errors.",
            "pub fn isqrt_floor_u64(n: u64) -> u64",
            "pub fn isqrt_floor_u64(n: u64) -> u64 {\n    if n < 2 { return n; }\n    let mut lo = 1u64;\n    let mut hi = (n / 2).min(u32::MAX as u64);\n    let mut ans = 1u64;\n    while lo <= hi {\n        let mid = lo + (hi - lo) / 2;\n        let sq = (mid as u128) * (mid as u128);\n        if sq <= n as u128 {\n            ans = mid;\n            lo = mid + 1;\n        } else {\n            hi = mid - 1;\n        }\n    }\n    ans\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(isqrt_floor_u64(0), 0); assert_eq!(isqrt_floor_u64(15), 3); assert_eq!(isqrt_floor_u64(16), 4); assert_eq!(isqrt_floor_u64(u64::MAX), 4294967295); } }",
        ),
        (
            "icbrt_floor_u64",
            "Compute `floor(cbrt(n))` for any `u64` using `u128` binary search.",
            "pub fn icbrt_floor_u64(n: u64) -> u64",
            "pub fn icbrt_floor_u64(n: u64) -> u64 {\n    if n < 2 { return n; }\n    let mut lo = 1u64;\n    let mut hi = 2_642_245u64;\n    let mut ans = 1u64;\n    while lo <= hi {\n        let mid = lo + (hi - lo) / 2;\n        let cube = (mid as u128) * (mid as u128) * (mid as u128);\n        if cube <= n as u128 {\n            ans = mid;\n            lo = mid + 1;\n        } else {\n            hi = mid - 1;\n        }\n    }\n    ans\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(icbrt_floor_u64(0), 0); assert_eq!(icbrt_floor_u64(26), 2); assert_eq!(icbrt_floor_u64(27), 3); assert_eq!(icbrt_floor_u64(1000), 10); } }",
        ),
        (
            "ilog2_ceil_u64",
            "Return `ceil(log2(n))` for `n >= 1`, or `None` when `n == 0`.",
            "pub fn ilog2_ceil_u64(n: u64) -> Option<u32>",
            "pub fn ilog2_ceil_u64(n: u64) -> Option<u32> {\n    if n == 0 { return None; }\n    let floor = n.ilog2();\n    Some(if n.is_power_of_two() { floor } else { floor + 1 })\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(ilog2_ceil_u64(0), None); assert_eq!(ilog2_ceil_u64(1), Some(0)); assert_eq!(ilog2_ceil_u64(8), Some(3)); assert_eq!(ilog2_ceil_u64(9), Some(4)); } }",
        ),
        (
            "binomial_checked",
            "Compute the binomial coefficient `C(n, k)` using checked `u64` arithmetic. Return `Some(0)` if `k > n`, and `None` on overflow.",
            "pub fn binomial_checked(n: u64, k: u64) -> Option<u64>",
            "pub fn binomial_checked(n: u64, k: u64) -> Option<u64> {\n    if k > n { return Some(0); }\n    let k = k.min(n - k);\n    let mut res: u128 = 1;\n    for i in 1..=k {\n        res = res.checked_mul((n - k + i) as u128)? / (i as u128);\n        if res > u64::MAX as u128 { return None; }\n    }\n    Some(res as u64)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(binomial_checked(10, 3), Some(120)); assert_eq!(binomial_checked(5, 6), Some(0)); assert_eq!(binomial_checked(68, 34), None); } }",
        ),
        (
            "catalan_u64",
            "Compute the `n`-th Catalan number `C_n = C(2n, n) / (n + 1)` with checked `u64` arithmetic, returning `None` on overflow.",
            "pub fn catalan_u64(n: u32) -> Option<u64>",
            "pub fn catalan_u64(n: u32) -> Option<u64> {\n    let mut c: u128 = 1;\n    for i in 0..n {\n        c = c.checked_mul(2 * (2 * i as u128 + 1))? / (i as u128 + 2);\n        if c > u64::MAX as u128 { return None; }\n    }\n    Some(c as u64)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(catalan_u64(0), Some(1)); assert_eq!(catalan_u64(4), Some(14)); assert_eq!(catalan_u64(5), Some(42)); } }",
        ),
        (
            "euler_totient_u64",
            "Compute Euler's totient function `phi(n)` (count of integers in `1..=n` coprime to `n`). Return `0` for `n == 0`.",
            "pub fn euler_totient_u64(mut n: u64) -> u64",
            "pub fn euler_totient_u64(mut n: u64) -> u64 {\n    if n == 0 { return 0; }\n    let mut result = n;\n    let mut p = 2u64;\n    while p <= n / p {\n        if n % p == 0 {\n            while n % p == 0 { n /= p; }\n            result -= result / p;\n        }\n        p += if p == 2 { 1 } else { 2 };\n    }\n    if n > 1 { result -= result / n; }\n    result\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(euler_totient_u64(0), 0); assert_eq!(euler_totient_u64(1), 1); assert_eq!(euler_totient_u64(12), 4); assert_eq!(euler_totient_u64(13), 12); } }",
        ),
        (
            "sum_of_divisors",
            "Return the sum of all positive divisors of `n: u64` (returning `0` for `n == 0`).",
            "pub fn sum_of_divisors(n: u64) -> u64",
            "pub fn sum_of_divisors(n: u64) -> u64 {\n    if n == 0 { return 0; }\n    let mut sum = 0u64;\n    let mut d = 1u64;\n    while d <= n / d {\n        if n % d == 0 {\n            sum += d;\n            let other = n / d;\n            if other != d { sum += other; }\n        }\n        d += 1;\n    }\n    sum\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(sum_of_divisors(0), 0); assert_eq!(sum_of_divisors(1), 1); assert_eq!(sum_of_divisors(12), 28); } }",
        ),
        (
            "extended_gcd_i64",
            "Compute `(g, x, y)` via the extended Euclidean algorithm such that `a * x + b * y == g` with `g >= 0`.",
            "pub fn extended_gcd_i64(a: i64, b: i64) -> (i64, i64, i64)",
            "pub fn extended_gcd_i64(a: i64, b: i64) -> (i64, i64, i64) {\n    let (mut old_r, mut r) = (a, b);\n    let (mut old_s, mut s) = (1i64, 0i64);\n    let (mut old_t, mut t) = (0i64, 1i64);\n    while r != 0 {\n        let q = old_r / r;\n        let nr = old_r - q * r;\n        old_r = r; r = nr;\n        let ns = old_s - q * s;\n        old_s = s; s = ns;\n        let nt = old_t - q * t;\n        old_t = t; t = nt;\n    }\n    if old_r < 0 { (-old_r, -old_s, -old_t) } else { (old_r, old_s, old_t) }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let (g, x, y) = extended_gcd_i64(30, 18); assert_eq!(g, 6); assert_eq!(30 * x + 18 * y, g); } }",
        ),
        (
            "collatz_steps",
            "Return the number of Collatz steps to reach `1` from `n >= 1`, or `None` if `n == 0` or if `3 * n + 1` overflows `u64`.",
            "pub fn collatz_steps(mut n: u64) -> Option<u32>",
            "pub fn collatz_steps(mut n: u64) -> Option<u32> {\n    if n == 0 { return None; }\n    let mut steps = 0u32;\n    while n != 1 {\n        if n % 2 == 0 { n /= 2; } else { n = n.checked_mul(3)?.checked_add(1)?; }\n        steps += 1;\n    }\n    Some(steps)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(collatz_steps(0), None); assert_eq!(collatz_steps(1), Some(0)); assert_eq!(collatz_steps(6), Some(8)); } }",
        ),
        (
            "fibonacci_checked",
            "Return the `n`-th Fibonacci number (`F(0)=0, F(1)=1`), or `None` if it overflows `u64`.",
            "pub fn fibonacci_checked(n: u32) -> Option<u64>",
            "pub fn fibonacci_checked(n: u32) -> Option<u64> {\n    let (mut a, mut b) = (0u64, 1u64);\n    for _ in 0..n {\n        let next = a.checked_add(b)?;\n        a = b;\n        b = next;\n    }\n    Some(a)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(fibonacci_checked(0), Some(0)); assert_eq!(fibonacci_checked(10), Some(55)); assert_eq!(fibonacci_checked(94), None); } }",
        ),
        (
            "sieve_primes_up_to",
            "Return all prime numbers `<= limit` in ascending order using the Sieve of Eratosthenes.",
            "pub fn sieve_primes_up_to(limit: usize) -> Vec<usize>",
            "pub fn sieve_primes_up_to(limit: usize) -> Vec<usize> {\n    if limit < 2 { return Vec::new(); }\n    let mut is_prime = vec![true; limit + 1];\n    is_prime[0] = false;\n    is_prime[1] = false;\n    let mut p = 2;\n    while p * p <= limit {\n        if is_prime[p] {\n            let mut m = p * p;\n            while m <= limit { is_prime[m] = false; m += p; }\n        }\n        p += 1;\n    }\n    (2..=limit).filter(|&i| is_prime[i]).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(sieve_primes_up_to(1), vec![]); assert_eq!(sieve_primes_up_to(15), vec![2, 3, 5, 7, 11, 13]); } }",
        ),
        (
            "fixed_point_mul_bps",
            "Multiply `amount: u64` by `bps: u32` basis points (`1 bps = 1/10_000`) rounded to nearest (half up) using `u128`, returning `None` if the result exceeds `u64::MAX`.",
            "pub fn fixed_point_mul_bps(amount: u64, bps: u32) -> Option<u64>",
            "pub fn fixed_point_mul_bps(amount: u64, bps: u32) -> Option<u64> {\n    let num = (amount as u128) * (bps as u128) + 5_000;\n    u64::try_from(num / 10_000).ok()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(fixed_point_mul_bps(1000, 250), Some(25)); assert_eq!(fixed_point_mul_bps(100, 150), Some(2)); assert_eq!(fixed_point_mul_bps(100, 149), Some(1)); } }",
        ),
        (
            "lerp_i64_ratio",
            "Linearly interpolate between `a` and `b` at ratio `num / den` using `i128` truncation toward zero; return `None` if `den == 0`.",
            "pub fn lerp_i64_ratio(a: i64, b: i64, num: i64, den: i64) -> Option<i64>",
            "pub fn lerp_i64_ratio(a: i64, b: i64, num: i64, den: i64) -> Option<i64> {\n    if den == 0 { return None; }\n    let delta = (b as i128 - a as i128) * (num as i128) / (den as i128);\n    i64::try_from(a as i128 + delta).ok()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(lerp_i64_ratio(10, 30, 1, 4), Some(15)); assert_eq!(lerp_i64_ratio(10, 30, 1, 0), None); } }",
        ),
        (
            "median_sorted_i64",
            "Return the floor median of a non-empty sorted `&[i64]` (for even length, average of the two middle elements using overflow-safe midpoint `(a + b) / 2`), or `None` if empty.",
            "pub fn median_sorted_i64(xs: &[i64]) -> Option<i64>",
            "pub fn median_sorted_i64(xs: &[i64]) -> Option<i64> {\n    let n = xs.len();\n    if n == 0 { return None; }\n    if n % 2 == 1 {\n        Some(xs[n / 2])\n    } else {\n        let a = xs[n / 2 - 1] as i128;\n        let b = xs[n / 2] as i128;\n        Some(((a + b) / 2) as i64)\n    }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(median_sorted_i64(&[]), None); assert_eq!(median_sorted_i64(&[1, 5, 9]), Some(5)); assert_eq!(median_sorted_i64(&[2, 4, 8, 10]), Some(6)); } }",
        ),
    ];
    for &(fn_name, prompt, sig, code, tests) in extras {
        out.push(cand(
            format!("rv113_num_{seq:03}"),
            "v113_checked_numeric",
            prompt,
            sig,
            code,
            tests,
        ));
        let _ = fn_name;
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
