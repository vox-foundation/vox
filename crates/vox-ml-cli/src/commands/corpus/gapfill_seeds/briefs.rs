//! Orthogonal CS, Vox-surface, `<think>` trace, and math sub-domain briefs for `distill-gaps`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BriefMode {
    CodeAndThinkBridge,
    SurfaceConstruct,
    VoxReasoningTrace,
    MathSymbolicReplay,
}

#[derive(Debug, Clone)]
pub struct DistillBrief {
    pub slug: &'static str,
    pub category: &'static str,
    pub mode: BriefMode,
    pub required_tag: Option<&'static str>,
    pub domain_brief: &'static str,
}

#[must_use]
pub fn load_distill_briefs() -> Vec<DistillBrief> {
    let mut b = Vec::with_capacity(200);
    let mut push_code = |cat: &'static str, items: &[(&'static str, &'static str)]| {
        for &(slug, domain_brief) in items {
            b.push(DistillBrief {
                slug,
                category: cat,
                mode: BriefMode::CodeAndThinkBridge,
                required_tag: None,
                domain_brief,
            });
        }
    };

    push_code(
        "function_idioms",
        &[
            (
                "fn_opt_scan",
                "Option-safe list scanning, early exit guards, min/max index lookup, clamping, and parity folding",
            ),
            (
                "fn_str_xform",
                "String trimming, prefix/suffix stripping, word reversal, vowel/consonant counting, and padding",
            ),
            (
                "fn_num_series",
                "Integer digit extraction, palindrome numbers, Collatz step counts, triangular checks, and base-10 checksums",
            ),
            (
                "fn_list_zip",
                "Pairwise list combination, alternating merge, deduplicating adjacent runs, chunk sums, and prefix products",
            ),
            (
                "fn_range_pred",
                "Range filtering, count of multiples, calendar day offsets, unit conversions, and progressive brackets",
            ),
            (
                "fn_result_guard",
                "Fallible `Result[int]` / `Result[str]` division, bounds-checked slice extraction, and strict integer parsing",
            ),
        ],
    );

    push_code(
        "algorithm",
        &[
            (
                "alg_dp_1d_climb",
                "1D dynamic programming: weighted stair climbing, min-cost jumps, non-adjacent max sum, tribonacci",
            ),
            (
                "alg_dp_knapsack",
                "Bounded/0-1 subset sum, coin-change minimum coins, rod cutting max value, equal subset partition",
            ),
            (
                "alg_dp_seq",
                "Longest increasing subsequence O(n^2), longest common prefix-suffix, Kadane max subarray variants",
            ),
            (
                "alg_dp_edit",
                "Levenshtein edit distance on strings/lists, longest common subsequence length",
            ),
            (
                "alg_bsearch_idx",
                "Binary search lower_bound, upper_bound, rotated sorted array minimum, bitonic peak element",
            ),
            (
                "alg_bsearch_ans",
                "Binary search on answer: minimum ship capacity over D days, eating speed, minimum gap placement",
            ),
            (
                "alg_twoptr_sort",
                "Two-pointer sorted pair sum, 3-sum zero count, container area, 3-way partition",
            ),
            (
                "alg_sliding_win",
                "Variable-length sliding window: longest subarray with sum <= K, min window >= target",
            ),
            (
                "alg_greedy_intv",
                "Interval scheduling max non-overlapping meetings, merge overlapping intervals, minimum rooms",
            ),
            (
                "alg_greedy_jump",
                "Greedy farthest reach jump game, circular station start index, greedy change validation",
            ),
            (
                "alg_prefix_diff",
                "Prefix sum subarray count == K, difference-array range updates, equilibrium pivot index",
            ),
            (
                "alg_num_gcd_mod",
                "Euclidean GCD/LCM over lists, modular exponentiation, sieve prime counting, Euler totient",
            ),
        ],
    );

    push_code(
        "data_structures",
        &[
            (
                "ds_stack_paren",
                "Explicit list-backed stack: multi-bracket matching, min-add to balance parens, outer paren strip",
            ),
            (
                "ds_stack_rpn",
                "Reverse Polish Notation arithmetic evaluator (`+`, `-`, `*`, `/`), path canonicalizer",
            ),
            (
                "ds_mono_next_gt",
                "Monotonic decreasing stack: next greater element to right, daily wait days, stock span",
            ),
            (
                "ds_mono_hist",
                "Largest rectangle area in histogram via monotonic index stack, subarray minimums",
            ),
            (
                "ds_queue_ring",
                "Fixed-capacity ring buffer (`enq`, `deq`, overflow counter), sliding request timestamp queue",
            ),
            (
                "ds_kv_parallel",
                "Parallel-list associative map (`keys: list[str]`, `vals: list[int]`): put/get/delete, top-K frequency",
            ),
            (
                "ds_lru_cache",
                "LRU cache simulation over recency-ordered `list[int]` keys + values returning cache hit count",
            ),
            (
                "ds_set_ops",
                "Ordered unique-set operations on `list[int]`: sorted union, intersection, symmetric difference",
            ),
            (
                "ds_graph_bfs",
                "Adjacency-list (`list[list[int]]`) unweighted shortest path hops from source to target via BFS",
            ),
            (
                "ds_graph_comp",
                "Connected components count & largest component size on undirected adjacency list",
            ),
            (
                "ds_graph_topo",
                "Kahn's in-degree topological sort order (or `[]` on cycle) over prerequisite pairs",
            ),
            (
                "ds_dsu_uf",
                "Disjoint-Set Union (parent + size `list[int]`): redundant edge index, component count",
            ),
        ],
    );

    push_code(
        "string_parsing",
        &[
            (
                "sp_csv_quote",
                "CSV single-line parser handling double-quoted fields, escaped quotes, and empty fields",
            ),
            (
                "sp_kv_ini",
                "INI / config line parser ignoring `#` comments, trimming keys/values, unquoting strings",
            ),
            (
                "sp_url_parts",
                "URL / URI decomposer extracting scheme, host, optional `:port`, and query key lookup",
            ),
            (
                "sp_escape_str",
                "Backslash escape decoder (`\\n`, `\\t`, `\\\\`, `\\\"`) with invalid-escape rejection",
            ),
            (
                "sp_rle_codec",
                "Run-length encoder & multi-digit run-length decoder (`\"a12b3\"`)",
            ),
            (
                "sp_roman_num",
                "Subtractive Roman numeral (`IV`, `IX`, `XL`, `XC`, `CD`, `CM`) to integer parser",
            ),
            (
                "sp_radix_base",
                "Arbitrary base-B (`2..=36`) string-to-int and int-to-string converter",
            ),
            (
                "sp_ident_case",
                "Identifier converter between `camelCase`, `PascalCase`, `snake_case`, and `kebab-case`",
            ),
            (
                "sp_semver_cmp",
                "Semantic version `MAJOR.MINOR.PATCH` parser and comparator (`-1`, `0`, `1`)",
            ),
            (
                "sp_xml_tags",
                "Lightweight nested `<tag>...</tag>` stack validator handling self-closing tags",
            ),
            (
                "sp_math_lex",
                "Infix `+`/`-`/`*` parentheses arithmetic string evaluator",
            ),
            (
                "sp_glob_match",
                "Wildcard pattern matcher supporting `?` and `*` over strings",
            ),
        ],
    );

    push_code(
        "matrix_grid",
        &[
            (
                "mg_transpose_rot",
                "Rectangular matrix transpose (`R x C -> C x R`) and 90-degree clockwise square rotation",
            ),
            (
                "mg_spiral_walk",
                "Clockwise spiral order flattening of `m x n` matrix",
            ),
            (
                "mg_diag_zigzag",
                "Main/anti-diagonal sums, Toeplitz constant-diagonal check, and diagonal traversal",
            ),
            (
                "mg_life_stencil",
                "8-neighbor Conway Game-of-Life single step & 3x3 box-blur integer floor filter",
            ),
            (
                "mg_island_perim",
                "Land perimeter count (`0`/`1` grid) and 4-connected island count",
            ),
            (
                "mg_dp_min_path",
                "Minimum path sum from `(0,0)` to `(R-1,C-1)` and obstacle-grid unique path count",
            ),
            (
                "mg_bfs_shortest",
                "Shortest 4-directional path length in `0`/`1` obstacle grid (`-1` if blocked)",
            ),
            (
                "mg_saddle_latin",
                "Saddle point finder (row min & col max) and Latin-square row/col uniqueness check",
            ),
            (
                "mg_prefix_2d",
                "2D summed-area table building & submatrix rectangle sum queries",
            ),
            (
                "mg_max_square",
                "Largest all-`1`s square side length in binary matrix via 2D DP",
            ),
        ],
    );

    push_code(
        "adt_match",
        &[
            (
                "adt_arith_ast",
                "Multi-node `type Expr = | Lit(v: int) | Add(...) | Mul(...) | Neg(...)` evaluator",
            ),
            (
                "adt_ledger_tx",
                "Financial `type LedgerEvent = | Deposit(amt: int) | Withdraw(amt: int) | Freeze | Unfreeze` reducer",
            ),
            (
                "adt_geom_shape",
                "2D integer geometry `type Shape = | Rect(w: int, h: int) | Square(s: int) | Tri(b: int, h: int)`",
            ),
            (
                "adt_rbac_perm",
                "Access-control `type Role` and `type Action` exhaustive policy engine",
            ),
            (
                "adt_patch_op",
                "Document edit `type Patch = | Insert(s: str) | DeleteEnd(n: int) | Upper` applier",
            ),
            (
                "adt_vm_instr",
                "Register machine `type Inst = | LoadImm(v: int) | AddAcc(v: int) | Clamp(lo: int, hi: int)`",
            ),
            (
                "adt_http_resp",
                "API `type HttpOutcome = | Ok200(bytes: int) | Redirect302(hops: int) | ServerErr(retry: bool)`",
            ),
            (
                "adt_billing_plan",
                "SaaS `type Plan = | Free | Pro(seats: int) | Enterprise(seats: int, sla: int)` invoice engine",
            ),
        ],
    );

    push_code(
        "state_machine",
        &[
            (
                "fsm_circuit_brk",
                "Circuit-breaker `Closed -> Open -> HalfOpen -> Closed` reducer tracking failures & probes",
            ),
            (
                "fsm_tcp_conn",
                "TCP connection `Closed / Listen / SynSent / Established / FinWait` event reducer",
            ),
            (
                "fsm_vending_tx",
                "Coin-operated vending FSM (`Idle / Credited(cents: int) / Dispensing`)",
            ),
            (
                "fsm_auth_lock",
                "Account lockout FSM (`Unlocked / Warned(fails: int) / Locked(cooldown: int)`)",
            ),
            (
                "fsm_order_saga",
                "Order lifecycle (`Draft -> Reserved -> Paid -> Shipped -> Delivered / Cancelled`)",
            ),
            (
                "fsm_raft_role",
                "Consensus node role (`Follower / Candidate(votes: int) / Leader`) reducer",
            ),
            (
                "fsm_job_worker",
                "Durable job runner (`Queued / Running(attempt: int) / Backoff / Succeeded / DeadLetter`)",
            ),
            (
                "fsm_rate_bucket",
                "Token-bucket rate-limiter FSM (`Green / Yellow / Throttled`) over `tick` and `req`",
            ),
        ],
    );

    for &(slug, cat, req, domain_brief) in &[
        (
            "sm_kw_deploy",
            "state_machine",
            "state_machine",
            "Vox `state_machine` + helper `fn` + `__vox_eval_harness` for deployment rollout",
        ),
        (
            "sm_kw_payment",
            "state_machine",
            "state_machine",
            "Vox `state_machine` + helper `fn` + `__vox_eval_harness` for payment capture/settlement",
        ),
        (
            "act_kw_pool",
            "workflow_actor_mcp",
            "actor",
            "Vox `actor Name { on handler(...) to T { ... } }` for worker mailbox telemetry",
        ),
        (
            "wf_kw_saga",
            "workflow_actor_mcp",
            "workflow",
            "Vox `activity ... to Result[T]` composed in `workflow ... to Result[T]` via `?`",
        ),
    ] {
        b.push(DistillBrief {
            slug,
            category: cat,
            mode: BriefMode::SurfaceConstruct,
            required_tag: Some(req),
            domain_brief,
        });
    }

    for &(slug, domain_brief) in &[
        (
            "trace_adt_eval",
            "multi-variant `type` ADT + `match` dispatch inside a loop in `main()`",
        ),
        (
            "trace_fsm_steps",
            "state-transition function folded over an integer event list in `main()`",
        ),
        (
            "trace_nested_grid",
            "nested `for r` / `for c` parity & diagonal accumulator in `main()`",
        ),
        (
            "trace_while_collatz",
            "`while` loop transforming `(a, b)` state variables until termination",
        ),
    ] {
        b.push(DistillBrief {
            slug,
            category: "vox_reasoning_trace",
            mode: BriefMode::VoxReasoningTrace,
            required_tag: None,
            domain_brief,
        });
    }

    for &(slug, domain_brief) in &[
        (
            "math_mod_cong",
            "modular arithmetic and simultaneous linear congruences (CRT)",
        ),
        (
            "math_comb_stars",
            "stars-and-bars combinatorics with lower bounds",
        ),
        (
            "math_incl_excl",
            "three-set inclusion-exclusion divisibility counts",
        ),
        ("math_poly_vieta", "quadratic Vieta symmetric root sums"),
    ] {
        b.push(DistillBrief {
            slug,
            category: "math_symbolic_replay",
            mode: BriefMode::MathSymbolicReplay,
            required_tag: None,
            domain_brief,
        });
    }
    b
}
