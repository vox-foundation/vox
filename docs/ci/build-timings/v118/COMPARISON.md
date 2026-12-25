# v11.8 build-graph before/after

Single run each, produced by a one-off `bench-build.sh` script (since removed; see git history) (before: 2026-12-18T01:59Z, after: 2026-12-18T03:54Z).

| Metric | Before | After | Delta |
|---|---|---|---|
| Workspace members | 134 | 122 | -12 (-9.0%) |
| Resolved packages | 1733 | 1717 | -16 (-0.9%) |
| Duplicate crate names | 111 | 111 | 0 (0%) |
| Cold `cargo check -p vox-compiler` | 82 s | 91 s | +9 s (+11.0%) |
| Cold `cargo check -p vox-cli` | 189 s | 306 s | +117 s (+61.9%) |
| Warm incremental `check -p vox-cli` (touch vox-compiler lib.rs) | 13 s | 12 s | -1 s (-7.7%) |
| No-op `check -p vox-cli` | 2 s | 2 s | 0 |

## Conclusion

- What helped: the workspace graph shrank by 12 members, but external dependencies barely moved (16 fewer resolved packages, under 1%). Warm incremental time is 1 s better, which is inside noise at this resolution.
- What did not help: duplicate crate names are unchanged at 111, so no version-unification win landed. Cold builds did not get faster; they measured slower.
- Cold timings are not trustworthy as a regression signal. The cold vox-cli result (+62%) is far larger than the graph change could plausibly cause, since the graph got smaller. Likely causes are machine load (other agents were building in the same repo and the after run followed a long compile period, so CPU, thermal state and disk cache differed) and the vox-cli/vox-compiler source itself changing between runs (other v11.8 work added code; the benchmark does not hold source constant). It was a single run per metric with no repeats, so there is no variance estimate.
- Net: the member and package reductions are real and deterministic; the timing deltas are not distinguishable from noise and should not be claimed as a speedup or regression. Repeat on an idle machine at a fixed commit (3 runs, median) before drawing timing conclusions. Cargo timing HTML for both runs sits beside this file.
