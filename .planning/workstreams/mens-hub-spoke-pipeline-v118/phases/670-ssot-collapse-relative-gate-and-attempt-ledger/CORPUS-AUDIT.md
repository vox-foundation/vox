# Corpus Audit Report — Phase 670

## Overview
Exact empirical counts for eval suite sizes, React/JSX/Tailwind contamination leaks, held-out collision risks, and the **49 real VUV v2 compiler primitives** (`crates/vox-codegen/src/web_ir/primitives/mod.rs`) across `mens/data/`.

## 1. Eval Suite Line Counts (`n`)
All 10 eval suites fall below `n = 105` (the `>= 80%` McNemar power threshold for `+12 pp`):
- `vuv_v2_bench/items.v1.jsonl`: `64` (`< 105`)
- `vuv_v2_heldout/items.v1.jsonl`: `24` (`< 105`, only `28%` power at `+20 pp`)
- `rust_bench/items.v1.jsonl`: `80` (`< 105`)
- `vox_arch_rust_bench/items.v1.jsonl`: `64` (`< 105`)
- `polyglot_ui_interop_bench/items.v1.jsonl`: `64` (`< 105`)
- `harness_suites/patch_edit.v1.jsonl`: `24` (`< 105`)
- `harness_suites/skill_dispatch.v1.jsonl`: `24` (`< 105`)
- `harness_suites/injection_resist.v1.jsonl`: `24` (`< 105`)
- `harness_suites/vox_native.v1.jsonl`: `36` (`< 105`)
- `harness_suites/condense_followup.v1.jsonl`: `20` (`< 105`)

## 2. React / JSX / Tailwind Leaks (`181` total across training sources)
Files matching `import react.`, `use_state`, `className=`, `raw_class=`, `onClick=`, `onChange=`, `onSubmit=`:
- `mix_sources/rust_source.jsonl`: `58`
- `mix_sources/docs.jsonl`: `45`
- `verified_vox_codegen_v2.jsonl`: `42`
- `mix_sources/v7_codegen_verified.jsonl`: `24`
- `mix_sources/v7_docs_idiom_qa.jsonl`: `6`
- `mix_sources/v7_error_correction.jsonl`: `3`
- `mix_sources/v11_ui_interop_arm_b.jsonl`: `2`
- `mix_sources/v11_vox_lang_vuv2.jsonl`: `1`

## 3. Held-Out Collision Risks
- Unique training prompts scanned: `1,109`
- Exact prompt collisions: `0`
- Known semantic/route-domain collision (missed by exact prompt match): `v11_cov_route_recipes` (`/recipes` route shared with held-out eval) -> target for Phase 671 4-layer AST + semantic decontamination.

## 4. Real VUV v2 Compiler Primitive Histogram (`crates/vox-codegen/src/web_ir/primitives/mod.rs`)
The real compiler primitive for scrollable viewports is **`scroll_area`** (NOT `scroll_region`, which has `0` corpus occurrences). Starved shell & interactive primitives (`< 15` across `v11_vox_lang_vuv2.jsonl` / `all_sources`):
- **Shell primitives (explains `1/8` `vuv_shells` score and `scroll_region` hallucination on `7/8`):** `app_shell` (`3`/`3`), `dock_shell` (`3`/`3`), `split_pane` (`6`/`6`), `scroll_area` (`3`/`6`), `surface_header` (`11`/`11`), `status_bar` (`7`/`13`), `toolbar` (`4`/`6`).
- **Zero / near-zero primitives in `v11_vox_lang_vuv2.jsonl`:** `avatar` (`0`/`0`), `dialog` (`0`/`1`), `sheet` (`0`/`1`), `wrap` (`0`/`11`), `link` (`0`/`190`), `image` (`0`/`17`), `textarea` (`3`/`3`), `slider` (`3`/`7`), `rotary_knob` (`3`/`3`), `tabs` (`3`/`9`), `data_table` (`3`/`6`), `stat_kpi` (`3`/`6`), `terminal_well` (`3`/`3`), `empty_state` (`3`/`6`), `select` (`4`/`99`), `icon` (`4`/`6`), `combobox` (`4`/`4`), `popover` (`4`/`13`), `stack` (`4`/`107`), `list` (`6`/`388`), `drawer` (`6`/`10`), `bento_grid` (`6`/`6`), `command_palette` (`6`/`6`), `dropdown_menu` (`6`/`6`), `tab` (`9`/`13`), `bento_card` (`10`/`13`), `sparkline` (`10`/`16`), `overlay` (`12`/`32`), `switch` (`12`/`23`), `input` (`14`/`101`), `skeleton` (`14`/`15`).
- **Well-covered (`>= 15` in `v11_vox_lang_vuv2.jsonl`):** `text` (`256`), `button` (`250`), `panel` (`116`), `column` (`98`), `row` (`63`), `modal` (`43`), `card` (`38`), `heading` (`28`), `toast` (`28`), `badge` (`23`).
