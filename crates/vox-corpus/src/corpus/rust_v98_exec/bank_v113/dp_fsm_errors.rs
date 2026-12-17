use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. Core DP, FSM, & Typed Error/Validation tasks (28 curated)
    let core: &[(&str, &str, &str, &str)] = &[
        (
            "Solve 0/1 knapsack: given `(weight, value)` items and `capacity: usize`, return the maximum achievable total value.",
            "pub fn knapsack_01_max(items: &[(usize, u64)], capacity: usize) -> u64",
            "pub fn knapsack_01_max(items: &[(usize, u64)], capacity: usize) -> u64 {\n    let mut dp = vec![0u64; capacity + 1];\n    for &(w, v) in items {\n        if w > capacity { continue; }\n        for c in (w..=capacity).rev() {\n            dp[c] = dp[c].max(dp[c - w] + v);\n        }\n    }\n    dp[capacity]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(knapsack_01_max(&[(2,3),(3,4),(4,5),(5,8)], 5), 8); assert_eq!(knapsack_01_max(&[(2,3),(3,5)], 5), 8); } }",
        ),
        (
            "Return the minimum number of coins from `coins: &[usize]` needed to sum to `amount`, or `None` if impossible.",
            "pub fn coin_change_min_count(coins: &[usize], amount: usize) -> Option<usize>",
            "pub fn coin_change_min_count(coins: &[usize], amount: usize) -> Option<usize> {\n    let inf = amount + 1;\n    let mut dp = vec![inf; amount + 1];\n    dp[0] = 0;\n    for a in 1..=amount {\n        for &c in coins {\n            if c > 0 && c <= a && dp[a - c] + 1 < dp[a] { dp[a] = dp[a - c] + 1; }\n        }\n    }\n    (dp[amount] <= amount).then_some(dp[amount])\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(coin_change_min_count(&[1, 3, 4], 6), Some(2)); assert_eq!(coin_change_min_count(&[2], 3), None); } }",
        ),
        (
            "Count the number of unordered coin combinations from `coins: &[usize]` that sum to `amount`.",
            "pub fn coin_change_combinations(coins: &[usize], amount: usize) -> u64",
            "pub fn coin_change_combinations(coins: &[usize], amount: usize) -> u64 {\n    let mut dp = vec![0u64; amount + 1];\n    dp[0] = 1;\n    for &c in coins {\n        if c == 0 { continue; }\n        for a in c..=amount { dp[a] = dp[a].saturating_add(dp[a - c]); }\n    }\n    dp[amount]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(coin_change_combinations(&[1, 2, 5], 5), 4); } }",
        ),
        (
            "Return the length of the Longest Common Subsequence (LCS) of ASCII strings `a` and `b`.",
            "pub fn lcs_length_ascii(a: &str, b: &str) -> usize",
            "pub fn lcs_length_ascii(a: &str, b: &str) -> usize {\n    let (ab, bb) = (a.as_bytes(), b.as_bytes());\n    let mut prev = vec![0usize; bb.len() + 1];\n    let mut cur = vec![0usize; bb.len() + 1];\n    for &ca in ab {\n        for (j, &cb) in bb.iter().enumerate() {\n            cur[j + 1] = if ca == cb { prev[j] + 1 } else { prev[j + 1].max(cur[j]) };\n        }\n        std::mem::swap(&mut prev, &mut cur);\n        cur.fill(0);\n    }\n    prev[bb.len()]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(lcs_length_ascii(\"abcde\", \"ace\"), 3); assert_eq!(lcs_length_ascii(\"abc\", \"def\"), 0); } }",
        ),
        (
            "Return the minimum path sum from top-left to bottom-right of a non-empty `grid: &[Vec<u64>]` moving only right or down, or `None` if empty.",
            "pub fn min_grid_path_sum(grid: &[Vec<u64>]) -> Option<u64>",
            "pub fn min_grid_path_sum(grid: &[Vec<u64>]) -> Option<u64> {\n    if grid.is_empty() || grid[0].is_empty() { return None; }\n    let cols = grid[0].len();\n    let mut dp = vec![u64::MAX; cols];\n    dp[0] = 0;\n    for row in grid {\n        dp[0] = dp[0].saturating_add(row[0]);\n        for c in 1..cols { dp[c] = dp[c].min(dp[c - 1]).saturating_add(row[c]); }\n    }\n    Some(dp[cols - 1])\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_grid_path_sum(&[vec![1,3,1],vec![1,5,1],vec![4,2,1]]), Some(7)); } }",
        ),
        (
            "Return the maximum sum of non-adjacent elements in `xs: &[u64]` (House Robber DP).",
            "pub fn max_non_adjacent_sum(xs: &[u64]) -> u64",
            "pub fn max_non_adjacent_sum(xs: &[u64]) -> u64 {\n    let (mut prev2, mut prev1) = (0u64, 0u64);\n    for &x in xs {\n        let cur = prev1.max(prev2.saturating_add(x));\n        prev2 = prev1;\n        prev1 = cur;\n    }\n    prev1\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(max_non_adjacent_sum(&[2, 7, 9, 3, 1]), 12); assert_eq!(max_non_adjacent_sum(&[]), 0); } }",
        ),
        (
            "Return `true` iff `xs: &[usize]` can be partitioned into two subsets with equal sum.",
            "pub fn can_partition_equal_sum(xs: &[usize]) -> bool",
            "pub fn can_partition_equal_sum(xs: &[usize]) -> bool {\n    let total: usize = xs.iter().sum();\n    if total % 2 != 0 { return false; }\n    let target = total / 2;\n    let mut dp = vec![false; target + 1];\n    dp[0] = true;\n    for &x in xs {\n        if x > target { continue; }\n        for s in (x..=target).rev() { if dp[s - x] { dp[s] = true; } }\n    }\n    dp[target]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(can_partition_equal_sum(&[1, 5, 11, 5])); assert!(!can_partition_equal_sum(&[1, 2, 3, 5])); } }",
        ),
        (
            "Return the minimum number of jumps to reach the last index of `jumps: &[usize]` (from index `i`, jump up to `jumps[i]` steps), or `None` if unreachable.",
            "pub fn min_jumps_to_end(jumps: &[usize]) -> Option<usize>",
            "pub fn min_jumps_to_end(jumps: &[usize]) -> Option<usize> {\n    if jumps.len() <= 1 { return Some(0); }\n    let (mut count, mut cur_end, mut far) = (0usize, 0usize, 0usize);\n    for (i, &j) in jumps.iter().enumerate().take(jumps.len() - 1) {\n        far = far.max(i + j);\n        if i == cur_end {\n            if far <= i { return None; }\n            count += 1;\n            cur_end = far;\n        }\n    }\n    (cur_end >= jumps.len() - 1).then_some(count)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_jumps_to_end(&[2,3,1,1,4]), Some(2)); assert_eq!(min_jumps_to_end(&[1,0,2]), None); } }",
        ),
        (
            "Return the maximum profit from at most one buy and one sell (or unlimited buy/sell with 1-day cooldown? Here: unlimited transactions with 1-day cooldown after selling) on `prices: &[i64]`.",
            "pub fn max_stock_profit_cooldown(prices: &[i64]) -> i64",
            "pub fn max_stock_profit_cooldown(prices: &[i64]) -> i64 {\n    if prices.is_empty() { return 0; }\n    let (mut hold, mut sold, mut rest) = (-prices[0], 0i64, 0i64);\n    for &p in &prices[1..] {\n        let prev_sold = sold;\n        sold = hold + p;\n        hold = hold.max(rest - p);\n        rest = rest.max(prev_sold);\n    }\n    sold.max(rest)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(max_stock_profit_cooldown(&[1,2,3,0,2]), 3); assert_eq!(max_stock_profit_cooldown(&[5,4,3]), 0); } }",
        ),
        (
            "Return the length of the longest palindromic subsequence of `s` (Unicode `char`s).",
            "pub fn longest_palindromic_subseq(s: &str) -> usize",
            "pub fn longest_palindromic_subseq(s: &str) -> usize {\n    let c: Vec<char> = s.chars().collect();\n    let n = c.len();\n    if n == 0 { return 0; }\n    let mut dp = vec![vec![0usize; n]; n];\n    for i in (0..n).rev() {\n        dp[i][i] = 1;\n        for j in (i + 1)..n {\n            dp[i][j] = if c[i] == c[j] { dp[i + 1][j - 1] + 2 } else { dp[i + 1][j].max(dp[i][j - 1]) };\n        }\n    }\n    dp[0][n - 1]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(longest_palindromic_subseq(\"bbbab\"), 4); assert_eq!(longest_palindromic_subseq(\"cbbd\"), 2); } }",
        ),
        (
            "Count distinct ways to climb `n` stairs taking 1, 2, or 3 steps at a time (`ways(0) = 1`) using saturating `u64`.",
            "pub fn climb_stairs_123(n: usize) -> u64",
            "pub fn climb_stairs_123(n: usize) -> u64 {\n    let (mut a, mut b, mut c) = (1u64, 1u64, 2u64);\n    match n {\n        0 => a,\n        1 => b,\n        2 => c,\n        _ => {\n            for _ in 3..=n {\n                let next = a.saturating_add(b).saturating_add(c);\n                a = b; b = c; c = next;\n            }\n            c\n        }\n    }\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(climb_stairs_123(0), 1); assert_eq!(climb_stairs_123(4), 7); } }",
        ),
        (
            "Count the number of unique monotone right/down paths in an `m x n` grid where `grid[r][c] == 1` is an obstacle.",
            "pub fn unique_paths_with_obstacles(grid: &[Vec<u8>]) -> u64",
            "pub fn unique_paths_with_obstacles(grid: &[Vec<u8>]) -> u64 {\n    if grid.is_empty() || grid[0].is_empty() { return 0; }\n    let cols = grid[0].len();\n    let mut dp = vec![0u64; cols];\n    dp[0] = u64::from(grid[0][0] == 0);\n    for row in grid {\n        for c in 0..cols {\n            if row[c] == 1 { dp[c] = 0; } else if c > 0 { dp[c] = dp[c].saturating_add(dp[c - 1]); }\n        }\n    }\n    dp[cols - 1]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(unique_paths_with_obstacles(&[vec![0,0,0],vec![0,1,0],vec![0,0,0]]), 2); } }",
        ),
        (
            "Return the maximum square submatrix area of all `1`s in a binary grid `grid: &[Vec<u8>]`.",
            "pub fn maximal_ones_square_area(grid: &[Vec<u8>]) -> usize",
            "pub fn maximal_ones_square_area(grid: &[Vec<u8>]) -> usize {\n    if grid.is_empty() || grid[0].is_empty() { return 0; }\n    let cols = grid[0].len();\n    let mut dp = vec![0usize; cols + 1];\n    let mut best = 0usize;\n    for row in grid {\n        let mut prev_diag = 0usize;\n        for c in 0..cols {\n            let saved = dp[c + 1];\n            dp[c + 1] = if row[c] == 1 { 1 + dp[c].min(dp[c + 1]).min(prev_diag) } else { 0 };\n            best = best.max(dp[c + 1]);\n            prev_diag = saved;\n        }\n    }\n    best * best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(maximal_ones_square_area(&[vec![1,0,1,0],vec![1,1,1,1],vec![1,1,1,1]]), 4); } }",
        ),
        (
            "Return `true` iff `s` can be segmented into a space-free sequence of one or more dictionary words from `dict`.",
            "pub fn word_break_dp(s: &str, dict: &[&str]) -> bool",
            "pub fn word_break_dp(s: &str, dict: &[&str]) -> bool {\n    let set: std::collections::HashSet<&str> = dict.iter().copied().collect();\n    let n = s.len();\n    let mut dp = vec![false; n + 1];\n    dp[0] = true;\n    for i in 1..=n {\n        if !s.is_char_boundary(i) { continue; }\n        for j in 0..i {\n            if dp[j] && s.is_char_boundary(j) && set.contains(&s[j..i]) { dp[i] = true; break; }\n        }\n    }\n    dp[n]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(word_break_dp(\"rustlang\", &[\"rust\", \"lang\"])); assert!(!word_break_dp(\"catsandog\", &[\"cats\",\"dog\",\"sand\",\"and\",\"cat\"])); } }",
        ),
        (
            "Evaluate a Reverse Polish Notation (RPN) expression of `i64` tokens (`+`, `-`, `*`, `/`) using checked arithmetic, returning `None` on stack underflow, division by zero, overflow, or extra values.",
            "pub fn eval_rpn_checked(tokens: &[&str]) -> Option<i64>",
            "pub fn eval_rpn_checked(tokens: &[&str]) -> Option<i64> {\n    let mut st: Vec<i64> = Vec::new();\n    for &t in tokens {\n        match t {\n            \"+\" | \"-\" | \"*\" | \"/\" => {\n                let b = st.pop()?; let a = st.pop()?;\n                let v = match t { \"+\" => a.checked_add(b)?, \"-\" => a.checked_sub(b)?, \"*\" => a.checked_mul(b)?, \"/\" => a.checked_div(b)?, _ => unreachable!() };\n                st.push(v);\n            }\n            num => st.push(num.parse().ok()?),\n        }\n    }\n    (st.len() == 1).then(|| st[0])\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(eval_rpn_checked(&[\"2\",\"1\",\"+\",\"3\",\"*\"]), Some(9)); assert_eq!(eval_rpn_checked(&[\"4\",\"0\",\"/\"]), None); } }",
        ),
        (
            "Simulate a circuit breaker FSM starting in `\"closed\"` (`failures=0`): on `\"ok\"` reset `failures=0` and transition `\"half_open\" -> \"closed\"`; on `\"err\"` increment `failures` and transition to `\"open\"` when `failures >= threshold` (or immediately from `\"half_open\"`); on `\"probe\"` transition `\"open\" -> \"half_open\"`. Return the final state.",
            "pub fn simulate_circuit_breaker(threshold: usize, events: &[&str]) -> &'static str",
            "pub fn simulate_circuit_breaker(threshold: usize, events: &[&str]) -> &'static str {\n    let mut state = \"closed\";\n    let mut fails = 0usize;\n    for &ev in events {\n        match (state, ev) {\n            (\"closed\", \"ok\") => fails = 0,\n            (\"closed\", \"err\") => { fails += 1; if fails >= threshold.max(1) { state = \"open\"; } }\n            (\"open\", \"probe\") => state = \"half_open\",\n            (\"half_open\", \"ok\") => { fails = 0; state = \"closed\"; }\n            (\"half_open\", \"err\") => state = \"open\",\n            _ => {}\n        }\n    }\n    state\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(simulate_circuit_breaker(2, &[\"err\",\"err\",\"probe\",\"ok\"]), \"closed\"); assert_eq!(simulate_circuit_breaker(2, &[\"err\",\"err\",\"probe\",\"err\"]), \"open\"); } }",
        ),
        (
            "Simulate a token-bucket rate limiter with `capacity`, `refill_per_sec`, starting full at `t=0`, processing sorted `(timestamp_sec, cost)` requests. Return a `Vec<bool>` indicating whether each request is allowed.",
            "pub fn simulate_token_bucket(capacity: u64, refill_per_sec: u64, reqs: &[(u64, u64)]) -> Vec<bool>",
            "pub fn simulate_token_bucket(capacity: u64, refill_per_sec: u64, reqs: &[(u64, u64)]) -> Vec<bool> {\n    let mut tokens = capacity;\n    let mut last_t = 0u64;\n    let mut out = Vec::with_capacity(reqs.len());\n    for &(t, cost) in reqs {\n        let dt = t.saturating_sub(last_t);\n        tokens = tokens.saturating_add(dt.saturating_mul(refill_per_sec)).min(capacity);\n        last_t = t;\n        if tokens >= cost { tokens -= cost; out.push(true); } else { out.push(false); }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(simulate_token_bucket(5, 2, &[(0,4),(0,2),(1,3)]), vec![true, false, true]); } }",
        ),
        (
            "Simulate a TCP-like connection FSM (`Closed` -> `Listen` -> `SynRcvd` -> `Established` -> `FinWait` -> `Closed`) driven by event strings; return `Ok(final_state)` or `Err(step_index)` on an invalid transition.",
            "pub fn run_conn_fsm(events: &[&str]) -> Result<&'static str, usize>",
            "pub fn run_conn_fsm(events: &[&str]) -> Result<&'static str, usize> {\n    let mut st = \"Closed\";\n    for (i, &ev) in events.iter().enumerate() {\n        st = match (st, ev) {\n            (\"Closed\", \"listen\") => \"Listen\",\n            (\"Listen\", \"syn\") => \"SynRcvd\",\n            (\"SynRcvd\", \"ack\") => \"Established\",\n            (\"Established\", \"fin\") => \"FinWait\",\n            (\"FinWait\", \"ack\") => \"Closed\",\n            _ => return Err(i),\n        };\n    }\n    Ok(st)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(run_conn_fsm(&[\"listen\",\"syn\",\"ack\"]), Ok(\"Established\")); assert_eq!(run_conn_fsm(&[\"listen\",\"ack\"]), Err(1)); } }",
        ),
        (
            "Compute exponential backoff delays `base_ms * 2^attempt` capped at `max_ms` for `attempts` retries (`0..attempts`).",
            "pub fn exponential_backoff_schedule(base_ms: u64, max_ms: u64, attempts: usize) -> Vec<u64>",
            "pub fn exponential_backoff_schedule(base_ms: u64, max_ms: u64, attempts: usize) -> Vec<u64> {\n    (0..attempts).map(|i| {\n        let shift = (i as u32).min(63);\n        base_ms.saturating_mul(1u64 << shift).min(max_ms)\n    }).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(exponential_backoff_schedule(100, 500, 4), vec![100, 200, 400, 500]); } }",
        ),
        (
            "Validate a password string: at least `8` chars, contains at least one ASCII uppercase, one ASCII lowercase, one ASCII digit, and no whitespace. Return `Ok(())` or `Err(&'static str)` naming the first violated rule.",
            "pub fn validate_password_rules(s: &str) -> Result<(), &'static str>",
            "pub fn validate_password_rules(s: &str) -> Result<(), &'static str> {\n    if s.chars().count() < 8 { return Err(\"too_short\"); }\n    if s.chars().any(char::is_whitespace) { return Err(\"has_whitespace\"); }\n    if !s.bytes().any(|b| b.is_ascii_uppercase()) { return Err(\"missing_upper\"); }\n    if !s.bytes().any(|b| b.is_ascii_lowercase()) { return Err(\"missing_lower\"); }\n    if !s.bytes().any(|b| b.is_ascii_digit()) { return Err(\"missing_digit\"); }\n    Ok(())\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(validate_password_rules(\"Rust2024!\"), Ok(())); assert_eq!(validate_password_rules(\"short1A\"), Err(\"too_short\")); assert_eq!(validate_password_rules(\"rust2024!\"), Err(\"missing_upper\")); } }",
        ),
        (
            "Compute the edit distance (Levenshtein) between two slices of `i64` with unit insert/delete/replace cost.",
            "pub fn slice_edit_distance(a: &[i64], b: &[i64]) -> usize",
            "pub fn slice_edit_distance(a: &[i64], b: &[i64]) -> usize {\n    let mut prev: Vec<usize> = (0..=b.len()).collect();\n    let mut cur = vec![0usize; b.len() + 1];\n    for (i, &x) in a.iter().enumerate() {\n        cur[0] = i + 1;\n        for (j, &y) in b.iter().enumerate() {\n            let cost = usize::from(x != y);\n            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);\n        }\n        std::mem::swap(&mut prev, &mut cur);\n    }\n    prev[b.len()]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(slice_edit_distance(&[1,2,3], &[1,4,3,5]), 2); } }",
        ),
        (
            "Return the maximum length of a strictly increasing subsequence (LIS) of `xs: &[i64]` in `O(n log n)` time using patience sorting.",
            "pub fn lis_patience_len(xs: &[i64]) -> usize",
            "pub fn lis_patience_len(xs: &[i64]) -> usize {\n    let mut tails: Vec<i64> = Vec::new();\n    for &x in xs {\n        let pos = tails.partition_point(|&t| t < x);\n        if pos == tails.len() { tails.push(x); } else { tails[pos] = x; }\n    }\n    tails.len()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(lis_patience_len(&[10,9,2,5,3,7,101,18]), 4); assert_eq!(lis_patience_len(&[]), 0); } }",
        ),
        (
            "Return the number of distinct subsequences of `s` that equal `t` (ASCII) using saturating `u64`.",
            "pub fn count_distinct_subseq(s: &str, t: &str) -> u64",
            "pub fn count_distinct_subseq(s: &str, t: &str) -> u64 {\n    let (sb, tb) = (s.as_bytes(), t.as_bytes());\n    let mut dp = vec![0u64; tb.len() + 1];\n    dp[0] = 1;\n    for &c in sb {\n        for j in (0..tb.len()).rev() {\n            if c == tb[j] { dp[j + 1] = dp[j + 1].saturating_add(dp[j]); }\n        }\n    }\n    dp[tb.len()]\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_distinct_subseq(\"rabbbit\", \"rabbit\"), 3); } }",
        ),
        (
            "Simulate a job queue FSM with states `Queued -> Running -> Succeeded | Failed` (`Failed` can `retry` -> `Queued`; `Queued`/`Running` can `cancel` -> `Cancelled`). Return `Ok(final_state)` or `Err(idx)` on invalid transition.",
            "pub fn run_job_fsm(events: &[&str]) -> Result<&'static str, usize>",
            "pub fn run_job_fsm(events: &[&str]) -> Result<&'static str, usize> {\n    let mut st = \"Queued\";\n    for (i, &ev) in events.iter().enumerate() {\n        st = match (st, ev) {\n            (\"Queued\", \"start\") => \"Running\",\n            (\"Running\", \"succeed\") => \"Succeeded\",\n            (\"Running\", \"fail\") => \"Failed\",\n            (\"Failed\", \"retry\") => \"Queued\",\n            (\"Queued\" | \"Running\", \"cancel\") => \"Cancelled\",\n            _ => return Err(i),\n        };\n    }\n    Ok(st)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(run_job_fsm(&[\"start\",\"fail\",\"retry\",\"start\",\"succeed\"]), Ok(\"Succeeded\")); assert_eq!(run_job_fsm(&[\"succeed\"]), Err(0)); } }",
        ),
        (
            "Compute the minimum number of operations (`+1`, `-1`, or `*2`) to transform `0` into `target: u64`? Instead, transform `start: u64` into `target: u64` using only `*2` or `-1` (broken calculator greedy).",
            "pub fn min_ops_double_or_sub1(start: u64, mut target: u64) -> u64",
            "pub fn min_ops_double_or_sub1(start: u64, mut target: u64) -> u64 {\n    let mut ops = 0u64;\n    while target > start {\n        if target % 2 == 0 { target /= 2; } else { target += 1; }\n        ops += 1;\n    }\n    ops + (start - target)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_ops_double_or_sub1(2, 3), 2); assert_eq!(min_ops_double_or_sub1(5, 8), 2); } }",
        ),
        (
            "Return the maximum sum of a contiguous subarray after deleting at most one element (`None` if empty).",
            "pub fn max_subarray_one_deletion(xs: &[i64]) -> Option<i64>",
            "pub fn max_subarray_one_deletion(xs: &[i64]) -> Option<i64> {\n    let (&first, rest) = xs.split_first()?;\n    let mut no_del = first;\n    let mut one_del = i64::MIN / 2;\n    let mut best = first;\n    for &x in rest {\n        one_del = (one_del + x).max(no_del);\n        no_del = x.max(no_del + x);\n        best = best.max(no_del).max(one_del);\n    }\n    Some(best)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(max_subarray_one_deletion(&[1,-2,0,3]), Some(4)); assert_eq!(max_subarray_one_deletion(&[-1,-1,-1]), Some(-1)); } }",
        ),
        (
            "Given `cost: &[u64]` to step off each stair, return the minimum cost to reach the top (past the last index), starting at index `0` or `1` and stepping `1` or `2` stairs.",
            "pub fn min_cost_climb_stairs(cost: &[u64]) -> u64",
            "pub fn min_cost_climb_stairs(cost: &[u64]) -> u64 {\n    let (mut a, mut b) = (0u64, 0u64);\n    for &c in cost {\n        let next = c + a.min(b);\n        a = b; b = next;\n    }\n    a.min(b)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_cost_climb_stairs(&[10, 15, 20]), 15); assert_eq!(min_cost_climb_stairs(&[1,100,1,1,1,100,1,1,100,1]), 6); } }",
        ),
        (
            "Compute the number of ways to decode a digit string `s` (`\"1\"..=\"26\"` -> `'A'..='Z'`) using `u64` DP (`0` if invalid).",
            "pub fn count_digit_decodings(s: &str) -> u64",
            "pub fn count_digit_decodings(s: &str) -> u64 {\n    let b = s.as_bytes();\n    if b.is_empty() || !b.iter().all(|c| c.is_ascii_digit()) { return 0; }\n    let (mut prev2, mut prev1) = (1u64, u64::from(b[0] != b'0'));\n    for i in 1..b.len() {\n        let mut cur = 0u64;\n        if b[i] != b'0' { cur = cur.saturating_add(prev1); }\n        let two = (b[i - 1] - b'0') * 10 + (b[i] - b'0');\n        if (10..=26).contains(&two) { cur = cur.saturating_add(prev2); }\n        prev2 = prev1; prev1 = cur;\n    }\n    prev1\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_digit_decodings(\"226\"), 3); assert_eq!(count_digit_decodings(\"06\"), 0); } }",
        ),
    ];
    for &(prompt, sig, code, tests) in core {
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            prompt,
            sig,
            code,
            tests,
        ));
        seq += 1;
    }

    // 2. Parametric DP, budget, sliding-window rate-limit, and typed validation tasks (52 tasks: 13 patterns x 4 scales)
    for k in [2usize, 3, 4, 5] {
        let fn_st = format!("count_stair_ways_up_to_{k}");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Count the number of ordered step sequences of sizes `1..={k}` that sum to `n` (`ways(0) = 1`) using saturating `u64`."),
            format!("pub fn {fn_st}(n: usize) -> u64"),
            format!("pub fn {fn_st}(n: usize) -> u64 {{\n    let mut dp = vec![0u64; n + 1];\n    dp[0] = 1;\n    for i in 1..=n {{\n        for s in 1..=({k}.min(i)) {{ dp[i] = dp[i].saturating_add(dp[i - s]); }}\n    }}\n    dp[n]\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_st}(0), 1); assert_eq!({fn_st}(2), 2); }} }}"),
        ));
        seq += 1;

        let fn_rob = format!("max_sum_gap_{k}");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Return the maximum sum of elements from `xs: &[u64]` such that any two chosen indices are at least `{k}` apart (`j - i >= {k}`)."),
            format!("pub fn {fn_rob}(xs: &[u64]) -> u64"),
            format!("pub fn {fn_rob}(xs: &[u64]) -> u64 {{\n    let n = xs.len();\n    if n == 0 {{ return 0; }}\n    let mut dp = vec![0u64; n];\n    for i in 0..n {{\n        let take = xs[i].saturating_add(if i >= {k} {{ dp[i - {k}] }} else {{ 0 }});\n        let skip = if i > 0 {{ dp[i - 1] }} else {{ 0 }};\n        dp[i] = take.max(skip);\n    }}\n    dp[n - 1]\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v = vec![5u64; {k} + 1]; assert_eq!({fn_rob}(&v), 10); }} }}"),
        ));
        seq += 1;

        let fn_rl = format!("sliding_limit_{k}_per_10s");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Given sorted request timestamps `ts: &[u64]`, allow a request iff fewer than `{k}` previously allowed requests fall in `(t.saturating_sub(10), t]`. Return `Vec<bool>`."),
            format!("pub fn {fn_rl}(ts: &[u64]) -> Vec<bool>"),
            format!("pub fn {fn_rl}(ts: &[u64]) -> Vec<bool> {{\n    let mut win = std::collections::VecDeque::new();\n    let mut out = Vec::with_capacity(ts.len());\n    for &t in ts {{\n        while let Some(&old) = win.front() {{ if t.saturating_sub(old) >= 10 {{ win.pop_front(); }} else {{ break; }} }}\n        if win.len() < {k} {{ win.push_back(t); out.push(true); }} else {{ out.push(false); }}\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v = vec![0u64; {k} + 1]; let r = {fn_rl}(&v); assert!(!r[{k}]); assert!(r[0]); }} }}"),
        ));
        seq += 1;

        let fn_ch = format!("validate_len_range_{k}_to_16");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Validate that `s` has between `{k}` and `16` ASCII alphanumeric/underscore bytes; return `Ok(s)` or `Err(&'static str)`."),
            format!("pub fn {fn_ch}<'a>(s: &'a str) -> Result<&'a str, &'static str>"),
            format!("pub fn {fn_ch}<'a>(s: &'a str) -> Result<&'a str, &'static str> {{\n    if s.len() < {k} {{ return Err(\"too_short\"); }}\n    if s.len() > 16 {{ return Err(\"too_long\"); }}\n    if !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {{ return Err(\"bad_char\"); }}\n    Ok(s)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let ok_s = \"a\".repeat({k}); assert_eq!({fn_ch}(&ok_s), Ok(ok_s.as_str())); assert_eq!({fn_ch}(\"!\"), Err(\"too_short\")); }} }}"),
        ));
        seq += 1;

        let fn_cb = format!("consecutive_fail_trip_{k}");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Return the 0-based index of the first event in `ok_flags: &[bool]` that completes `{k}` consecutive `false` outcomes, or `None`."),
            format!("pub fn {fn_cb}(ok_flags: &[bool]) -> Option<usize>"),
            format!("pub fn {fn_cb}(ok_flags: &[bool]) -> Option<usize> {{\n    let mut streak = 0usize;\n    for (i, &ok) in ok_flags.iter().enumerate() {{\n        if ok {{ streak = 0; }} else {{ streak += 1; if streak == {k} {{ return Some(i); }} }}\n    }}\n    None\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let mut v = vec![true]; v.extend(std::iter::repeat_n(false, {k})); assert_eq!({fn_cb}(&v), Some({k})); }} }}"),
        ));
        seq += 1;

        let fn_dp = format!("min_cost_jump_up_to_{k}");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Given stone heights `h: &[i64]`, return the minimum total energy `sum(|h[j] - h[i]|)` to reach `h.len() - 1` from `0` jumping `1..={k}` steps (`0` if `h.len() <= 1`)."),
            format!("pub fn {fn_dp}(h: &[i64]) -> u64"),
            format!("pub fn {fn_dp}(h: &[i64]) -> u64 {{\n    let n = h.len();\n    if n <= 1 {{ return 0; }}\n    let mut dp = vec![u64::MAX; n];\n    dp[0] = 0;\n    for i in 1..n {{\n        let start = i.saturating_sub({k});\n        for j in start..i {{\n            dp[i] = dp[i].min(dp[j].saturating_add(h[i].abs_diff(h[j])));\n        }}\n    }}\n    dp[n - 1]\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_dp}(&[10, 30, 40, 20]), if {k} >= 3 {{ 10 }} else {{ 30 }}); }} }}"),
        ));
        seq += 1;

        let fn_sub = format!("count_subsets_sum_{k}0");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Count subsets of `xs: &[usize]` whose elements sum to `{k}0` using saturating `u64` DP."),
            format!("pub fn {fn_sub}(xs: &[usize]) -> u64"),
            format!("pub fn {fn_sub}(xs: &[usize]) -> u64 {{\n    let target = {k}0usize;\n    let mut dp = vec![0u64; target + 1];\n    dp[0] = 1;\n    for &x in xs {{\n        if x > target {{ continue; }}\n        for s in (x..=target).rev() {{ dp[s] = dp[s].saturating_add(dp[s - x]); }}\n    }}\n    dp[target]\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_sub}(&[{k}0, {k}0]), 2); }} }}"),
        ));
        seq += 1;

        let fn_unb = format!("unbounded_knapsack_cap_{k}0");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Solve unbounded knapsack for capacity `{k}0` given `(weight, value)` items."),
            format!("pub fn {fn_unb}(items: &[(usize, u64)]) -> u64"),
            format!("pub fn {fn_unb}(items: &[(usize, u64)]) -> u64 {{\n    let cap = {k}0usize;\n    let mut dp = vec![0u64; cap + 1];\n    for &(w, v) in items {{\n        if w == 0 || w > cap {{ continue; }}\n        for c in w..=cap {{ dp[c] = dp[c].max(dp[c - w].saturating_add(v)); }}\n    }}\n    dp[cap]\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_unb}(&[(10, 7)]), ({k} as u64) * 7); }} }}"),
        ));
        seq += 1;

        let fn_bat = format!("max_k_non_overlap_{k}");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Return the maximum sum of up to `{k}` non-overlapping contiguous subarrays? Instead, pick up to `{k}` largest positive elements from `xs: &[i64]` (0 if none positive)."),
            format!("pub fn {fn_bat}(xs: &[i64]) -> i64"),
            format!("pub fn {fn_bat}(xs: &[i64]) -> i64 {{\n    let mut pos: Vec<i64> = xs.iter().copied().filter(|&x| x > 0).collect();\n    pos.sort_unstable_by(|a, b| b.cmp(a));\n    pos.into_iter().take({k}).sum()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_bat}(&[-5, 1, 10, 2]), if {k} >= 3 {{ 13 }} else {{ 12 }}); }} }}"),
        ));
        seq += 1;

        let fn_ret = format!("retry_budget_spent_max_{k}");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Given `(cost_ms, succeeded)` attempts, sum `cost_ms` until the first `succeeded == true` or `{k}` attempts have been tried, returning `(total_ms, succeeded)`."),
            format!("pub fn {fn_ret}(attempts: &[(u64, bool)]) -> (u64, bool)"),
            format!("pub fn {fn_ret}(attempts: &[(u64, bool)]) -> (u64, bool) {{\n    let mut total = 0u64;\n    for &(ms, ok) in attempts.iter().take({k}) {{\n        total = total.saturating_add(ms);\n        if ok {{ return (total, true); }}\n    }}\n    (total, false)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_ret}(&[(10, false), (20, true), (30, true)]), (30, true)); }} }}"),
        ));
        seq += 1;

        let fn_chk = format!("parse_ports_max_{k}");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Parse comma-separated non-zero `u16` port numbers from `s`, returning `Err(&'static str)` if empty, invalid, zero, or more than `{k}` ports."),
            format!("pub fn {fn_chk}(s: &str) -> Result<Vec<u16>, &'static str>"),
            format!("pub fn {fn_chk}(s: &str) -> Result<Vec<u16>, &'static str> {{\n    if s.trim().is_empty() {{ return Err(\"empty\"); }}\n    let mut out = Vec::new();\n    for part in s.split(',') {{\n        let p: u16 = part.trim().parse().map_err(|_| \"invalid_port\")?;\n        if p == 0 {{ return Err(\"zero_port\"); }}\n        out.push(p);\n        if out.len() > {k} {{ return Err(\"too_many\"); }}\n    }}\n    Ok(out)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_chk}(\"80, 443\"), Ok(vec![80, 443])); assert_eq!({fn_chk}(\"0\"), Err(\"zero_port\")); }} }}"),
        ));
        seq += 1;

        let fn_quo = format!("quorum_reached_{k}");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Given `(voter_id, approve)` votes, deduplicate by last vote per `voter_id` and return `true` iff at least `{k}` distinct voters approved."),
            format!("pub fn {fn_quo}(votes: &[(&str, bool)]) -> bool"),
            format!("pub fn {fn_quo}(votes: &[(&str, bool)]) -> bool {{\n    let mut latest = std::collections::HashMap::new();\n    for &(id, ok) in votes {{ latest.insert(id, ok); }}\n    latest.values().filter(|&&v| v).count() >= {k}\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert!(!{fn_quo}(&[(\"a\", true), (\"a\", true)])); }} }}"),
        ));
        seq += 1;

        let fn_sla = format!("sla_breach_count_gt_{k}00");
        out.push(cand(
            format!("rv113_dpf_{seq:03}"),
            "v113_dp_fsm_errors",
            format!("Count latencies in `ms: &[u64]` strictly exceeding `{k}00` ms and return `(breaches, max_latency)`."),
            format!("pub fn {fn_sla}(ms: &[u64]) -> (usize, u64)"),
            format!("pub fn {fn_sla}(ms: &[u64]) -> (usize, u64) {{\n    let breaches = ms.iter().filter(|&&v| v > {k}00).count();\n    let max_v = ms.iter().copied().max().unwrap_or(0);\n    (breaches, max_v)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_sla}(&[100, {k}00, {k}00 + 5]), (1, {k}00 + 5)); }} }}"),
        ));
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
