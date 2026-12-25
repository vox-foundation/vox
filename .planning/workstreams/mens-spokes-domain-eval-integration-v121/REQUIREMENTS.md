# Requirements: `v12.1` (`mens-spokes-domain-eval-integration-v121`)

- **GATE-MR-01**: `RelativeGatePolicy` supports `allowed_base_pins` and `min_usable_floor_by_pin` while enforcing exact `.base.json` subject-to-`base_pin` parity.
- **CURVE-DOM-01**: `vox mens canary curve` supports paired `SuiteReport` domain progression (`eval-spoke` primary suite) alongside legacy `eval-reasoning-compare` JSON.
- **ORATIO-01**: `oratio_powered_105` (108 items) and `oratio_sealed_confirm` (36 items) are materialized and frozen in `contracts/eval/heldout-digests.v2.json`.
- **ORATIO-02**: `eval-spoke` scores both `asr_cli_json_refine` and `speech_to_vox_code`, and `mens/config/eval-gates-oratio.yaml` defines a full `relative_gate:` block.
- **CORP-SIG-01**: `build-spoke-dataset` produces high-signal `70/20/10` datasets (`anchor_ratio <= 0.35`, guaranteed `diff_focus_weight: 2.5` for `vox-arch`/`harness`) at `500/1500/5000` for `oratio`, `vox-arch`, and `harness`.
- **ROUTE-INT-01**: `DomainRouter` matches `domain-profiles.yaml` SSOT (`harness`, `vox-arch`, `oratio`), `MensCatalog` records `canary_receipt.json` metrics and spoke tags, `resolve_mens_fast_apply_target` derives `TaskCategory` from spoke routing, and `oratio_tools::maybe_llm_polish` prefers a gate-passed local `oratio` adapter.
- **CANARY-SEQ-01**: Sequential GPU canary runs execute and record before/after proof across `vox-lang`, `oratio`, `vox-arch`, and `harness`.
