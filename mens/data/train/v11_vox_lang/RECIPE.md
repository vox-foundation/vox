> [!CAUTION]
> **DEPRECATED (`v11.8`, Phase 671):** This `awk`/`jq`/`cat` shell concatenation recipe is **deprecated and must not be used for new training runs**. It lacked 4-layer semantic decontamination, retained `v11_cov_route_recipes` (`/recipes` held-out route collision), leaked React/JSX idioms, and starved canonical `scroll_area` (`3` rows -> `7/8` `vuv_shells` `scroll_region` hallucinations).
>
> Use the deterministic Rust builder instead:
> ```bash
> vox-ml-cli corpus build-spoke-dataset --spoke vox-lang
> ```

# v11 vox-lang training sets (local, not committed)

Built 2026-12-11 to replace `target/dogfood_v115/v11_vox_lang_{replay,cov,ctrl}`, which
were deleted with `target/`. The original 506-row `replay` set had no recorded recipe,
so these sets are a new, reproducible base; scores from runs trained on the old sets
are not directly comparable.

Inputs (all committed): `mens/data/verified_vox_codegen_v2.jsonl`,
`mens/data/mix_sources/{mit_teacher_rft_v94,mit_teacher_gapfill_v96,vox_reasoning_traces}.jsonl`,
and `mens/data/mix_sources/v11_vox_lang_vuv2.jsonl` from branch
`feat/mens-vuv2-coverage-corpus` (PR #782). `V11` below is that file.

| Set | Rows | Contents |
|---|---|---|
| `ctrl.jsonl` | 506 | the 52 original `v11_sft_*`/`v11_dpo_*` rows + 454 sampled from the general pool |
| `cov.jsonl` | 950 | `ctrl` + the 444 coverage rows of the first trial (`cov444_ids.txt`) |
| `bento.jsonl` | 1030 | `cov` + the 80 bento rows added later on PR #782 |
| `fw.jsonl` | 1034 | `cov` + 84 framework-feature rows (`v11_cov_fw_*`), no bento rows |
| `bento_fw.jsonl` | 1109 | `cov` + `bento_rows` + `fw_rows`, deduplicated by `id`/`prompt` (5 duplicate-prompt rows dropped from `cov`), shuffled with seed 42 |

`fw.jsonl` was built on 2026-12-11 from uncommitted changes in the PR #782 checkout
(on top of `984c2cde0`). `cov`, `bento` and `fw` all still hold `v11_cov_route_recipes`, whose
`/recipes` route also appears in a held-out eval item; the new rows skip that domain.

`bento.jsonl` was rebuilt on 2026-12-11 from PR #782 at `7861d4016` (tightened bento
rows, balanced tiles). Only `bento_rows.jsonl` and `bento.jsonl` were remade; `ctrl` and
`cov` keep the bytes the `-r2` adapters trained on, so do not re-run the `cov_rows` line
against a newer `V11` (its grammar fixes changed some coverage rows).

The 52 original rows and the 444 coverage rows were checked byte-identical (as JSON)
to commit `c8bb48725`, the version the first trials trained on. Only the 454-row
general sample is new.

Rebuild from the repo root (macOS awk; `srand(42)` makes the order deterministic):

```text
V11=<path to PR #782 checkout>/mens/data/mix_sources/v11_vox_lang_vuv2.jsonl
D=mens/data/train/v11_vox_lang
shuf42() { awk 'BEGIN{srand(42)} {printf "%.8f\t%s\n", rand(), $0}' | sort -n | cut -f2-; }
cat mens/data/verified_vox_codegen_v2.jsonl mens/data/mix_sources/mit_teacher_rft_v94.jsonl \
    mens/data/mix_sources/mit_teacher_gapfill_v96.jsonl mens/data/mix_sources/vox_reasoning_traces.jsonl \
  | shuf42 | head -454 > $D/pool454.jsonl
jq -c 'select(.id|test("^v11_(sft|dpo)_"))' $V11 > $D/v11_orig.jsonl
# cov444_ids.txt (kept here) lists the 444 coverage rows of the first trial; 12 of
# them are already named v11_cov_bento_*, so split by this list, not by name.
jq -c --rawfile ids $D/cov444_ids.txt '($ids|split("\n")) as $n | select(.id as $i | $n|index($i))' $V11 > $D/cov_rows.jsonl
jq -c --rawfile ids $D/cov444_ids.txt '($ids|split("\n")) as $n | select((.id|startswith("v11_cov_")) and (.id|startswith("v11_cov_fw_")|not) and (.id as $i | ($n|index($i))|not))' $V11 > $D/bento_rows.jsonl
cat $D/v11_orig.jsonl $D/pool454.jsonl | shuf42 > $D/ctrl.jsonl
cat $D/ctrl.jsonl $D/cov_rows.jsonl | shuf42 > $D/cov.jsonl
cat $D/cov.jsonl $D/bento_rows.jsonl | shuf42 > $D/bento.jsonl
jq -c 'select(.id|startswith("v11_cov_fw_"))' $V11 > $D/fw_rows.jsonl
cat $D/cov.jsonl $D/fw_rows.jsonl | shuf42 > $D/fw.jsonl
```

`mens train --data-dir` wants a folder holding `train.jsonl`, so each run gets a
`runs_in/<set>/train.jsonl` hard link to the matching file.

## 4B Eval Results (`vuv_v2_bench` / `vuv_v2_heldout`, `max_tokens=1024`, `seed=42`)

| Model / Adapter | Train Set | `vuv_v2_bench` (64) | `vuv_v2_heldout` (24) | Notes |
|---|---|---|---|---|
| Untuned `Qwen/Qwen3.5-4B` | — | `0/64` (0.0%) | `0/24` (0.0%) | Baseline |
| `v11-vox-lang-4b-cov-r2` | `cov` (950 rows, 2 epochs) | `50/64` (78.1%) | `16/24` (66.7%) | Baseline coverage adapter |
| `v11-vox-lang-4b-fw-r2` | `fw` (1034 rows, 2 epochs) | `49/64` (76.6%) | `14/24` (58.3%) | `suite_report.vuv_v2_{bench,heldout}.json` |

`v11-vox-lang-4b-fw-r2` group breakdown:
- `vuv_v2_bench` (`49/64`, 76.6%): `vuv_bento` 8/8, `vuv_controls` 8/8, `vuv_repair_style` 8/8, `vuv_repair_totality` 7/8, `vuv_mobile_parity` 6/8, `vuv_overlays_and_tables` 6/8, `vuv_framework_upgrades` 5/8, `vuv_shells` 1/8 (`scroll_region` undefined in 7/8).
- `vuv_v2_heldout` (`14/24`, 58.3%): `vuv_controls` 3/3, `vuv_shells` 3/3, `vuv_bento` 2/3, `vuv_mobile_parity` 2/3, `vuv_overlays_and_tables` 2/3, `vuv_repair_style` 1/3, `vuv_repair_totality` 1/3, `vuv_framework_upgrades` 0/3.
