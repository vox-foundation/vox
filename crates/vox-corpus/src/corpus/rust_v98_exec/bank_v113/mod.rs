//! Milestone v11.3 scaled Rust 2024 task bank (`>= 800` net-new standalone `std`-only tasks).
//!
//! Strictly disjoint from `mens/data/rust_bench/items.v1.jsonl` and verified 100% by
//! `rustc --edition 2024 --test` + `HeldoutFirewall`.

mod bits_bytes;
mod checked_numeric;
mod collections_maps;
mod dp_fsm_errors;
mod graphs_trees;
mod intervals_grids;
mod iterators_traits;
mod ownership_lifetimes;
mod slices_windows;
mod strings_parsing;

use super::ExecRustCandidate;

pub(crate) fn cand(
    id: impl Into<String>,
    family: impl Into<String>,
    prompt: impl Into<String>,
    signature: impl Into<String>,
    impl_code: impl Into<String>,
    test_code: impl Into<String>,
) -> ExecRustCandidate {
    ExecRustCandidate {
        id: id.into(),
        family: family.into(),
        prompt: prompt.into(),
        signature: signature.into(),
        impl_code: impl_code.into(),
        test_code: test_code.into(),
    }
}

/// Return all `>= 800` net-new standalone Rust 2024 tasks added in Milestone v11.3.
pub fn v113_rust_2024_candidates() -> Vec<ExecRustCandidate> {
    let mut all = Vec::with_capacity(820);
    all.extend(checked_numeric::tasks());
    all.extend(slices_windows::tasks());
    all.extend(strings_parsing::tasks());
    all.extend(collections_maps::tasks());
    all.extend(ownership_lifetimes::tasks());
    all.extend(iterators_traits::tasks());
    all.extend(bits_bytes::tasks());
    all.extend(intervals_grids::tasks());
    all.extend(graphs_trees::tasks());
    all.extend(dp_fsm_errors::tasks());
    all
}
