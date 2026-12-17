# Phase 610 Verification (`TUNE-01`)

**Requirement:** `TUNE-01`
**Verdict:** `PASS` (4/4 arms trained, freshly evaluated under identical decode settings, gated vs frozen `8/80` base, recipe locked, doc linted)

## Per-Arm Gate Outputs
- **Arm A (`v103-rust-2b-arm-a`, `λ=0.0, anchor=1.0`, `exit 0`):** `18/80 (22.5%)`, `gains=11, losses=1, compile_failed=48 (-10), tests_failed=13`, `val_loss=0.1488`, `gate_receipt.json` `overall_passed=true`.
- **Arm B (`v103-rust-2b-arm-b`, `λ=0.15, anchor=0.0`, `exit 1`):** `14/80 (17.5%)`, `gains=8, losses=2, compile_failed=49 (-9), tests_failed=16`, `val_loss=0.2509`, gate failed `p=0.05469 >= 0.05`.
- **Arm C (`v103-rust-2b-canary`, `λ=0.15, anchor=1.5`, `exit 0`):** `16/80 (20.0%)`, `gains=9, losses=1, compile_failed=43 (-15), tests_failed=20`, `val_loss=0.1491`, `gate_receipt.json` `overall_passed=true`.
- **Arm D (`v103-rust-2b-arm-d`, `λ=0.35, anchor=2.0`, `exit 1`):** `14/80 (17.5%)`, `gains=8, losses=2, compile_failed=48 (-10), tests_failed=18`, `val_loss=0.1600`, gate failed `p=0.05469 >= 0.05`.

## Documentation Lint Output
```text
vox-doc-pipeline: linting ./docs/src/architecture/mens-rust-onpolicy-orpo-ablation-findings-2026.md
vox-doc-pipeline lint complete — no hard errors.
```
