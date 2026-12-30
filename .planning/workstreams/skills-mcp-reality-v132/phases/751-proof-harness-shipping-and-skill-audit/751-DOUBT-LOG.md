# Phase 751: Doubt log

Reviews of the plans on 2026-12-30: three by a Claude plan checker, then two by Codex (`codex-cli` 0.175.0, `gpt-6-luna`, read-only), which saw only the plans and the contract. Each finding was checked against `origin/main` `6843c7f3e` before it was accepted.

| Codex finding | Class | Result |
|---|---|---|
| Nightly builds are not the release artifact | actionable | Proof only from `release-binaries.yml` jobs (751-08) |
| Smoke ran before packaging, so packaging itself was untested | actionable | Smoke runs on files unpacked from the finished archive; the archive is deleted on failure (751-01, 751-05) |
| Documentation check missed pages and skipped descriptive lines | actionable | Scan of all active pages, no such filter for `skill`, `mcp`, `serve` (751-04) |
| Unparseable JSON block was skipped | actionable | Reported as a finding (751-04) |
| `vox_x::y` passed the tool-name check | actionable | Only real crate names pass (751-03) |
| `vox ci toestub-scoped` scans one crate by default | actionable | Explicit path; final wording goes to the user (751-04) |
| One-copy check looked in one directory; leftover sweep was narrow | actionable | Whole tracked tree (751-03, 751-06) |
| Replacing a running program on Windows is untested | trade-off | No Windows lane runs these tests; the plan says so (751-05) |
| Quoted arguments and JSONC comments fail the check | trade-off | Fails loudly, no parser added (751-04) |
| Bare file names in skills are not checked | trade-off | 13 real references against 60 false alarms (751-03) |
| GitHub job data may lack `workflow_name` | noise | Present on run 51980571871 |

Codex reported nothing on 751-02 in either round. Plan review stops here; each finished plan gets a review of its code before a push.
