---
title: "Reference: MENS models, spokes and gating"
description: "What the MENS adapter ladder is, how hub and spoke work, what the gate states mean, and how the model cards on Hugging Face are produced."
category: "Language Reference"
status: "current"
topic: "mens-training"
domain: "ml"
authorship: "llm-assisted"
authorship_model: "claude-sonnet-5-5"
code_anchors:
  - "crates/vox-ml-cli/src/commands/mens/item_checkpoint.rs"
  - "crates/vox-eval/src/reasoning_slice.rs"
  - "crates/vox-eval/src/qwen_reasoning.rs"
  - "crates/vox-search/src/lib.rs"
  - "contracts/cli/command-registry.yaml"
---

# Reference: MENS models, spokes and gating

<!-- kb:summary -->
This page holds every explanation that the MENS model cards on Hugging Face share, so each card can link here instead of repeating it. It defines the adapter ladder, hub and spoke, the harness, the three independent facts that describe a model (trained, spoke, gate), what each gate check measures, how the before and after examples on a card are chosen, the prompt protocol, and the rule that stops two cards from repeating a sentence. Cards link to its headings by anchor.
<!-- /kb:summary -->

## What MENS is

MENS is the Vox project's open-weights family of `.vox` coding models (`0.8B`, `2B`, `4B`, `9B`, and `27B`) built to run across Windows, Linux, macOS, browsers, and hosted APIs. Because Vox is a newer language, off-the-shelf models frequently emit Rust, Python, or TypeScript syntax that fails `vox check`. Even the `27B` checkpoint is compact compared to hundreds-of-billions-parameter commercial cloud models: in Vox (`vox-orchestrator::models::select` and `vox_actor_runtime::llm`), large cloud models handle open-ended architecture and research while MENS models handle local, private, or low-cost `.vox` generation, tests, and compiler error fixes.

The base weights (`Qwen3.5-0.8B`, `Qwen3.5-2B`, `Qwen3.5-4B`, `Qwen3.5-9B`, and `Qwen3.8-27B`) are never mutated during training: each rung trains a QLoRA adapter on compiler-checked `.vox` source and reasoning replay, and merges into a standalone CausalLM checkpoint once all release checks pass.

The ladder exists to answer one question per size: does the adapter write better Vox than the base model it sits on? Every adapter is therefore scored against its own base on the same held-out items, with the same prompt and the same decode settings.

Each rung has its own repository on the Hugging Face Hub (`vox-mens-qwen3.5-0.8b`, `vox-mens-qwen3.5-2b`, `vox-mens-qwen3.5-4b`, `vox-mens-qwen3.5-9b`, `vox-mens-qwen3.8-27b`). A separate index repository, `vox-mens-index`, lists every rung together, and `vox-mens-playground` provides the live Space. The Hub namespace is set by the `VOX_MENS_HF_NAMESPACE` environment variable.

## Hub and spoke

The hub is the pinned base model of one size. A spoke is an adapter trained for one job on top of that hub. A size can have several spokes, and each spoke is gated on the job it exists to do.

```vox-diagram
graph {
    direction: right

    node base: "Pinned Qwen3 / Qwen3.5 / Qwen3.8 base model, one repo per rung"
    node harness: "Harness: gates, eval and prompt protocol"

    container spokes: "Spoke adapters" {
        node vox: "vox-lang (trained)" { shape: rounded }
        node tool: "harness: tool-selection (planned)" { shape: rounded }
        node args: "harness: argument-generation (planned)" { shape: rounded }
        node rust: "rust (planned)" { shape: rounded }
    }

    base -> spokes.vox: "QLoRA adapter"
    base -> spokes.tool: "adapter"
    base -> spokes.args: "adapter"
    base -> spokes.rust: "adapter"
    harness -> spokes.vox: "gate"
}
```

The spokes and their status today:

- **vox-lang** is trained. It writes Vox source from a description. Its training mix (`mens/config/mix.yaml`, emitted to `target/dogfood/train_mixed.jsonl` from `dogfood_v7`) combines six verified sources across four included lanes (`vox_codegen`, `vox_tooling`, `vox_docs_qa`, and `vox_lang_tier_b`): `v7_codegen_verified.jsonl`, `v7_think_vox_bridge.jsonl`, `v7_error_correction.jsonl`, `v7_vox_reasoning_trace.jsonl`, `v7_math_symbolic_replay.jsonl`, and `v7_docs_idiom_qa.jsonl` (capped at `max_lines: 80`).
- **harness: tool-selection** is planned. No adapter has been trained for it; a behavioural suite gates it.
- **harness: argument-generation** is planned. No adapter has been trained for it; a behavioural suite gates it.
- **rust** is planned. No adapter has been trained for it. It is gated on compile-and-test pass rates.

Every adapter on the ladder today is a vox-lang adapter. When a run record carries a training-lane histogram (`training_manifest.json` / `adapter_card.json`), spoke attribution derives from those lanes; otherwise cards fall back to `default_spoke` in `mens/config/hub-cards.yaml`.

## The harness

The harness is the Vox agent loop. The model is offered a catalog of tools with schemas, picks a tool, writes its arguments, and receives the tool's result. The harness spokes are adapters for two steps of that loop. The tool-selection spoke picks the right tool. The argument-generation spoke writes arguments that satisfy the tool's schema. Their training lanes are `vox_tool_selection` and `vox_argument_generation` in `mens/config/domain-profiles.yaml`.

A harness spoke plugs into the same hub as the vox-lang spoke: it is an adapter on the pinned base of one size, and the harness runs its evaluation.

A harness spoke is not gated on math or on text matching a reference. It is gated on multi-turn episodes run against the real harness with its live tool schemas. The episode outcome and schema validation decide the score. Each suite ships with a known-bad control, such as the base model, that must fail it. A suite that the control passes proves nothing, so it is not used as a gate.

## Gating

A gate decides whether an adapter's evidence is good enough to publish it as passing. The gate policy lives in `mens/config/eval-gates-ladder.yaml`, and the result of running it is recorded in `gate_receipt.json` in the run directory.

Two checks decide a vox-lang adapter. The first asks whether the adapter writes working Vox. The second asks whether training damaged what the base model could already do.

### Held-out pass rate

Held-out pass@1 is the share of held-out items for which the single greedy completion passes. Held-out means the items are not in the training data. The bench is the manifest under `mens/data/heldout_bench`.

An output passes when it parses, type-checks and is not a stub. The check records `parse_ok`, `typecheck_ok`, `diag_errors` and `anti_stub_pass` for every output.

The base model and the adapter are run on the same items under the prompt protocol `qwen3_non_thinking_codegen_v1`, which is defined [below](#prompt-protocol-and-training-method). The card shows both scores so the difference is the adapter's effect.

Adapter evidence counts only when it was produced by the current serving path. Adapters are served as the NF4-quantized base plus the full-precision LoRA arm, exactly as they were trained. The adapter checkpoint header records this as `inputs.model.adapter_serving`, and the current value is the `ADAPTER_SERVING` constant in `crates/vox-ml-cli/src/commands/mens/item_checkpoint.rs`. A checkpoint whose header lacks the field, or names another path, is not current. Earlier generations folded the adapter delta into the weights before quantizing and lost most of it, so their scores are not evidence. Base-model results are unaffected.

### Execution-verified benchmark

Once models clear `70%+` on the 52-task `mens/data/heldout_bench` compile-and-anti-stub gate, syntax checking alone saturates (`27B` reaches `94.2%` compile pass). To measure true runtime correctness with headroom across all five sizes, `mens/data/heldout_bench_v2` expands the benchmark to `166` self-verified execution tasks (`31` held-out `humaneval-vox` problems, `15` upgraded `v1` functions, and `120` multi-assertion algorithmic, ADT/pattern-match, state-machine, matrix, string-parsing, and endpoint tasks, plus a stratified `64`-task fast canary in `mens/data/heldout_bench_v2_canary`).

Every task in `heldout_bench_v2` attaches a deterministic `__vox_eval_harness()` assertion block executed inside the Vox interpreter (`vox run --interp` via `verify_completion_with_harness`). A completion passes `heldout_bench_v2` only when it parses, type-checks, clears `anti_stub`, matches required signatures, and executes every assertion without error (`pass_compile = true` and `pass_exec = Some(true)`). Live full-`166` execution evaluation across the gate-passed `v9.6` ladder (`contracts/reports/mens-v96-ladder-summary.json`) scales monotonically across capability tiers: `0.8B` (`v4`) `28/166 = 16.9%` (`82.7%` on `heldout_bench`), `2B` (`v3`) `40/166 = 24.1%` (`75.0%` on `heldout_bench`), `4B` (`v2`) `89/166 = 53.6%` (`80.8%` on `heldout_bench`), `9B` (`v2`) `88/166 = 53.0%` (`+10.2 pp` over `v1`, `91.4%` `vox_think`, `62.5%` `math500_think`), and `27B` (`v1`) `136/166 = 81.9%` (`15/15` functions, `19/20` ADT/match, `9/10` endpoint handlers, `86.5%` on `heldout_bench`, `99.2%` `vox_think`). Public prompts, assertion harnesses, and gate configs are published to Hugging Face at `vox-mens-eval-vox-lang-bench` (`v1`, with held-out reference solutions withheld to prevent crawler contamination).

### Collateral damage

Collateral damage is the loss of ability that training causes in something it did not target. The check asks whether the adapter still reasons as well as its base.

It uses three fixed reasoning slices: `gsm8k_think`, `math500_think` and `vox_think`. Each slice is 128 items, not a full GSM8K or MATH-500 run. For each slice the report holds accuracy and think-initiation, base against adapter, on the same items. The three slices' accuracy is also pooled.

A pass means no detectable regression. It does not mean the adapter reasons better.

### Why McNemar

Each item is scored for the base and for the adapter, so the two scores are paired. The test looks only at the items where the two disagree: items the adapter loses and items it gains. If losses outnumber gains by more than chance explains, the adapter has regressed.

The rule is the exact one-sided McNemar test on paired items, written in the report as `exact one-sided McNemar on paired items, fail when p < alpha`. The constant is `PAIRED_RULE` in `crates/vox-eval/src/reasoning_slice.rs`. A metric fails when its p-value is below alpha, and alpha is 0.05 in `collateral_damage.alpha` of the policy file.

The test is exact, so it does not rely on a large-sample approximation. It is one-sided because only a drop matters.

The test can miss small drops at these sizes. The power table in the policy file shows that a 20 percent relative drop is caught reliably when the three slices are pooled, and a 5 percent drop is not.

### Pinned slices

A report is evidence only for the items it was computed on. The policy pins each slice by the BLAKE3 hash of its items, under `collateral_damage.slices.<name>.blake3`, and the report records the hash it used as `slice_blake3`.

A report whose hash differs from the pin is refused, not reinterpreted. The same holds when the report's paired rule or alpha differs from the policy, or when its `grader` id differs from the grader in the running code. The current grader id is `GRADER_ID` in `crates/vox-eval/src/qwen_reasoning.rs`.

An earlier rule used 32-item slices and a 5 percent relative drop. A report from that rule is not evidence under the current one.

### State legend

A model is described by three independent facts. Each card states each fact once, in the status line under its title.

**Trained.** `trained` means the adapter weights exist and `train-record.json` says the run finished. `not trained` means they do not.

**Spoke.** The spoke is the job the adapter was trained for: `vox-lang` today. `harness: tool-selection`, `harness: argument-generation` and `rust` are planned and have no adapter.

**Gate.** The gate has four values, computed from `gate_receipt.json` and `collateral_damage_report.json` against the current policy:

- `passed`: the adapter was measured under the current rule and met it.
- `needs re-gate`: the report passed under a rule that is no longer current. A report counts as current only when its slice pins, its paired rule, its alpha and its `grader` id all match the policy and the running grader.
- `failed`: a current-rule evaluation measured the adapter and it did not pass.
- `not evaluated`: the model is trained but a required current-rule evaluation is missing.

The gate part of the status line names what blocks it, for example the rule the old report passed under.

## Milestone `v9.7` Spoke Baselines, Bake-Off & Blocking Gate Status

Milestone `v9.7` activated live `candle-metal` spoke evaluation (`72`-episode `agent_episodes`, `40`-item `rust_bench`, and `22/22` offline `salvage`), flipped both spoke gates to blocking (`block: true`), and measured four unadapted candidate bases (`contracts/reports/mens-v97-spoke-baselines.json`):

| Base Model | License | `agent_episodes` (`n = 72`) | `rust_bench` (`n = 40`) | Status |
|---|---|---|---|---|
| `Qwen/Qwen3.5-4B` | Apache-2.0 | `54/72` (`75.0%`) | `20/40` (`50.0%`) | Active 4B hub |
| `microsoft/FrogNano-4B-2609` | Apache-2.0 | `55/72` (`76.4%`) | `22/40` (`55.0%`) | 4B unadapted spoke leader |
| `Qwen/Qwen3.5-9B` | Apache-2.0 | `61/72` (`84.7%`) | `30/40` (`75.0%`) | 9B unadapted spoke leader |
| `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` | MIT (attribution) | `26/72` (`36.1%`) | `17/40` (`42.5%`) | Disqualified (`-48.6 pp` vs `Qwen3.5-9B` on agents) |

- **`harness` mono vs. decomposed bake-off (`contracts/reports/mens-v97-harness-bakeoff.json`):** The single `mono` harness topology won decisively on `Qwen3.5-4B`. Decomposed `tool-selection` (`28/72 = 38.9%`, `-36.11 pp`) and `argument-generation` (`44/72 = 61.1%`, `-13.89 pp`) regressed and are retired to `retrieval_only`. `Qwen3.5-4B` mono v2 (`+out_of_scope_refusal` slice) reached `55/72` (`76.4%`, `+1.39 pp`) with collateral lift on `gsm8k_think` (`+9.4 pp`, `71.9% -> 81.3%`) and `math500_think` (`+3.1 pp`, `33.6% -> 36.7%`), but was held by the blocking exact one-sided McNemar gate (`gains = 8`, `losses = 7`, `p = 0.500 >= 0.05`). Synthetic SFT regressed `FrogNano-4B-2609` (`52/72`, `-4.17 pp`) and `Qwen3.5-9B` (`57/72`, `-5.56 pp`), so production agentic routing stays on unadapted `Qwen3.5-9B` (`84.7%`) and `FrogNano-4B-2609` (`76.4%`).
- **`rust` spoke blocking gate receipts (`contracts/reports/mens-v97-rust-spoke-summary.json`):** Workspace-mined Rust SFT (`5,500` curated rows) regressed on standalone `rust_bench` for both `Qwen3.5-4B` (`16/40 = 40.0%`, `-10.0 pp`, `gains = 1 / losses = 5`, `p = 0.984`) and `Qwen3.5-9B` (`23/40 = 57.5%`, `-17.5 pp`, `gains = 2 / losses = 9`, `p = 0.994`). The blocking gate prevented shipping either regression; unadapted `Qwen3.5-9B` (`75.0%`) and `FrogNano-4B-2609` (`55.0%`) remain the Rust authoring leaders until an execution-verified standalone Rust function corpus clears `p < 0.05`.
- **Tool retrieval embedding serving:** `Qwen/Qwen3-Embedding-0.6B` is wired over `vox mens serve` `POST /v1/embeddings` and connected to `vox-search`'s `ToolRetriever` without adding a Candle dependency edge to `vox-search` (`>= 0.85` top-5 recall on `mens/data/agent_episodes/tool-catalog.v1.json`).

## Examples on the cards

A gate-passed model card showcases verified examples taken directly from the stored held-out evaluation of its own size. The rule that picks them is deterministic, so no one hand-picks flattering items:

- **Two verified wins in Examples, plus one in Use it.** Among items the adapter passes and the base fails, semantically verified, idiomatic full-stack Vox constructs (`mutation`, `query`, `page`, `component`, `action`, `workflow`, `agent`, `table`, `type`) rank first, followed by idiomatic functions, then humaneval-vox and syntax-only passes (while any output containing semicolon drift or unused-parameter/DB-free handler stubs is demoted to the bottom tier); ties break by shortest prompt and lower item id.
- **No broken adapter code on published cards.** Gate-passed model cards render only verified `Fixed` wins, while ungated local diagnostic cards additionally include the shortest remaining failure for local engineering review (ungated cards are blocked from Hugging Face push).
- **Scannable failure blocks.** Passing `vox` outputs are always shown verbatim; failed unadapted-base `text` outputs collapse runs of more than three identical repeated lines and cap long degenerate tails so cards remain scannable (full raw generations stay in `evidence/`).

The card then states the totals. An item the adapter fixes is one the adapter passes and the base fails. An item the adapter breaks is one the base passes and the adapter fails. Items both pass or both fail are in neither count.

Each example shows the prompt, the base output and the adapter output. Each output has one compiler-verdict line. The verdict comes from the stored check fields of that output and is never recomputed by the card renderer. There are six phrases:

| Phrase on a card | Meaning (from stored check fields only) |
|---|---|
| `passes` | `pass` is true: it parses, type-checks and is not a stub |
| `no code` | the output held no code to check |
| `does not parse` | `parse_ok` is false; the stored error count follows when recorded |
| `type errors` | it parses but `typecheck_ok` is false; the `diag_errors` count follows when recorded |
| `stub` | it compiles but the anti-stub check failed |
| `rejected by` | it compiles, is not a stub, and the named stored check is false |

When an output is missing from the checkpoint, the card says `no recorded output`. An example is never dropped without saying so.

The output under "Use it" on a card is the recorded output of that request's item from the held-out run. It is not a transcript of `vox mens serve`.

The serving-path rule from [Held-out pass rate](#held-out-pass-rate) applies here. An adapter output appears on a card only when the adapter checkpoint header's `inputs.model.adapter_serving` names the current serving path. Otherwise the card shows no adapter output and says why in one sentence. Base outputs are shown either way.

## Prompt protocol and training method

The held-out evaluation uses the prompt protocol `qwen3_non_thinking_codegen_v1`. On `Qwen3` bases (`0.6B` and legacy rungs), training and evaluation use the `/no_think` marker on the user turn and a prefilled empty think block; on `Qwen3.5` (`2B`, `4B`, `9B`) and `Qwen3.8` (`27B`), Hugging Face tokenizers also support `enable_thinking=False` in `apply_chat_template`. The checkpoint header and the report both record the protocol name.

The user turn is `Write a Vox program that: <description>`, where the description comes from the bench item. Decoding is greedy: temperature 0, one sample per item.

### Shared training settings

All trained sizes use the same method: QLoRA through the `candle_qlora` kernel (including native BF16 `Qwen3_5ForCausalLM` and Qwen3.8 support). They share the training data file, whose hash is recorded as `train_data_sha256` in `adapter_card.json`. They share the seed, the sequence length and the epoch count, recorded in `adapter_card.json` (`seed`), `train-record.json` (`seq_len`, `epochs`) and `training_manifest.json`.

The LoRA rank and alpha are recorded per run in `adapter_card.json` (`lora_rank`, `lora_alpha`) and in `training_manifest.json` (`rank`, `alpha`). The preset is recorded in `train-record.json` as `preset` and differs by size, as the preset follows the memory tier the size trains on. Fields that differ between sizes are stated on that size's card, not here.

The data contract is in [Mens training data contract](mens-training-data-contract.md). The training pipeline is in [Mens native training SSOT](mens-training.md).

### Why PEFT cannot load the adapters

The raw Candle adapter file `candle_qlora_adapter.safetensors` uses Candle key names (`l{n}.q.lora_a.weight` and `l{n}.q.lora_b.weight`, plus `lm_head`). `PeftModel.from_pretrained` cannot load that raw file directly because it expects HF PEFT keys and `adapter_config.json`.

To bridge both ecosystems cleanly, `vox mens hub sync` performs a zero-allocation header rewrite of the Candle weights into standard HF PEFT files (`adapter_model.safetensors` + `adapter_config.json`) under `peft/` alongside complete merged CausalLM checkpoints (`model.safetensors` / shards, tokenizer, `chat_template.jinja`) or at repo root for adapter-only pushes. Complete gated checkpoints set `library_name: transformers` and serve via Hugging Face Inference Router (`:auto` / `:featherless-ai`), `transformers`, `vLLM`, `PEFT`, `Ollama`, and `vox mens serve` (see [Mens local serving SSOT](mens-serving-ssot.md)).

## How the cards are made

Cards are generated from the run records by `vox mens hub sync`. The renderer reads the records, builds one facts object per rung, and fills one Askama template (for example "assets/banner.jpg" per rung and "assets/overview.jpg" on `vox-mens-index`). All wording is in the templates and in `mens/config/hub-cards.yaml`. Every ladder card, from 0.6B through 27B, is generated from that size's run records by the same template, alongside `.eval_results/vox_mens_eval.yaml` and `external_serving_handoff_v1.json`.

Each fact is stated once. A model card states its own state and never another size's. The public `vox-mens-index` lists release-verified (`passed`) models ready for adoption, while ungated or unverified runs are automatically blocked from `--cards-only --push` and `--push`.

Nothing is pushed before review. The rendered cards are written to `mens/runs/hub_cards/<repo>/README.md`, read side by side, and only then synced.

A lint enforces that no sentence is repeated across cards. This is the rule it implements.

**The set.** The set is every card rendered for one ladder: one model card per size, and the index. From each card, drop the YAML frontmatter, every fenced code block, and the footer line. The footer is the one exception the rule allows.

**Units.** Each heading, list item and table row is its own unit. Consecutive plain lines of one paragraph join into one unit.

**Splitting.** Split each unit after `.`, `?` or `!` when a space or the end of the unit follows.

**Normalization.** Normalize each sentence in this order: keep link text and drop the URL, remove inline-code backticks and emphasis markers, turn table pipes into spaces, lowercase, collapse whitespace, drop trailing punctuation.

**Words.** A word is a whitespace-separated token holding at least one letter or digit.

**The failure.** Any sentence of four or more words that occurs twice in the set fails the build. It fails whether the two occurrences are on two cards or twice on one card.

Two consequences follow. A sentence that a template repeats for each size must name that size, because numbers alone can coincide. The per-size blurbs in `hub-cards.yaml` must differ sentence by sentence. Section headings on model cards are at most three words, so they never count as sentences, and the title names the size.

## Vox and Python bindings

Every published Vox MENS model card includes copy-pasteable starter examples for both Vox/Rust developers and Python developers.

**First Vox program.** Vox lets you define data models, database queries, mutations, and helper functions in one compiler-checked `.vox` file:

```vox
table Note {
    title: str
    done: bool
}

query list_notes() to Result[list[Note], str] {
    return db.Note.all()
}

mutation add_note(title: str) to Result[int, str] {
    return db.Note.insert({ title: title, done: false })
}

fn format_status(done: bool) to str {
    if done { return "done" }
    return "open"
}
```

Check and execute your file locally while iterating with a MENS model:

```bash
vox check main.vox
vox run --interp main.vox
vox llm prompt "Add a query to count open Note records"
```

**Vox and Rust runtime routing.** All workspace and runtime LLM calls go through the model-agnostic `vox_actor_runtime::llm::llm_chat` boundary rather than hardcoding vendor hostnames:

- **Cloud Inference (Hugging Face Router):** Set `HF_TOKEN` and `HF_CHAT_MODEL` (for example `vox-foundation/vox-mens-qwen3.5-4b:auto`), or resolve a route with `vox_actor_runtime::inference_env::resolve_huggingface_router`.
- **Local MENS serving:** Start `vox mens serve` locally (`http://127.0.0.1:11435`) and point `VOX_POPULI_LOCAL_OLLAMA_URL` (`POPULI_URL` / `OLLAMA_URL`) at it via `resolve_chat_provider_route` and `chat_route_to_llm_config`.

**Python bindings and OpenAPI SDK generation.** Use MENS models from Python in three standard ways:

1. **OpenAI-compatible Python SDK** pointing either at Hugging Face Inference Providers (`https://router.huggingface.co/v1` with `HF_TOKEN` and `:auto` / `:featherless-ai`) or your local `vox mens serve` endpoint (`http://127.0.0.1:11435/v1`).
2. **Direct Hugging Face `transformers` + `peft`** loading either merged model weights or exported PEFT LoRA adapters under the `peft/` bundle directory.
3. **Vox-managed Python environments (`[python]` in `Vox.toml`)**: declare `version` and `packages` in `Vox.toml` and run `vox py sync`, `vox py doctor`, and `vox py bind <module>` (legacy Python decorator imports are retired). For typed Python API clients, run `vox emit openapi src/main.vox --out dist/openapi.json` followed by `openapi-python-client generate --path dist/openapi.json`.

## Improving every size organically

Every size on the Vox Mens ladder (`0.8B`, `2B`, `4B`, `9B`, and `27B`) trains from the same verified corpus contract, so improving data quality lifts compact laptop models and workstation models together without changing base architectures or inflating parameter counts:

1. **Compiler, interpreter, and structural deduplication oracle (`vox check` + `vox run --interp` + `structural_dedup`).** Candidate `.vox` completions never enter training on surface plausibility alone: every code row must parse, type-check, pass `anti_stub`, and — for executable tasks — pass multi-assertion `__vox_eval_harness()` plus `wrong_stub` anti-tautology checks, while dual-stream lexical AST deduplication and Farthest-Point Sampling (`dogfood_v7`, `2,070` rows, `-47.4%` rows / `-37.2%` chars vs `dogfood_v6`) paired with Windowed Best-Fit Decreasing (`W-BFD`) sequence packing cut training wall time by `2.30x` without losing construct coverage (`14/14` construct floors).
2. **Zero held-out leakage (`assert_no_text_leakage`).** Before any run trains or passes `eval-gate`, every corpus row is checked for `< 0.35` 5-gram and `< 0.40` 8-gram containment (`post-</think>` and full-row) plus exact-prompt deduplication across all six held-out suites (`heldout_bench`, `heldout_bench_v2`, `heldout_bench_v2_canary`, `gsm8k_think`, `math500_think`, and `vox_think`).
3. **Failure-funnel diagnosis over blind scaling.** Evaluation reports separate parse errors, typecheck errors, signature drift, runtime assertion failures, and `<think>` arithmetic or literal-reading slips. New training rows target measured failure buckets rather than generic volume:
   - **Workspace `.vox` source & compiler repair turns:** real `.vox` modules (`action`, `workflow`, `page`, `actor`, `query`, `mutation`, `table`, `test`) and `200` `vox check` diagnostic-to-fix pairs (`error_correction`) teach models how to recover from compiler errors in one or two turns.
   - **Interpreter-verified `<think>` traces, `<think> -> .vox` bridges & multi-step math replay (`dogfood_v7` `v2`):** `200` `<think> -> executable .vox` bridge rows (`<= 384` reasoning tokens), `130` concrete per-statement interpreter state-table traces (`literal_debug`, `state_trace`, `invariant_check`), and `170` exact-verified 18-domain competition-math derivations preserve multi-step self-verification on large models (`9B` `math500_think` `50.8% -> 62.5%`, `vox_think` `51.6% -> 91.4%`; `27B` `vox_think` `127/128 = 99.2%`).
   - **Permissive-license RFT on weak categories:** optional teacher synthesis (`MIT` / `Apache-2.0` models routed through `vox_actor_runtime::llm`) keeps only candidates that pass `verify_completion_with_harness`, turning a few cents of compute into permanent execution-verified training signal across `0.8B`–`27B`.
4. **Open dataset & benchmark bundles on Hugging Face.** Curated training data (`vox-mens-data-vox-lang`, `v2`) and public evaluation harnesses (`vox-mens-eval-vox-lang-bench`, `v1`) are published alongside the model weights via `vox mens hub dataset` so external contributors can audit scores, run local evaluations, and contribute verified `.vox` examples.

## Release versioning and lifecycle

Vox Mens follows standard Hugging Face Git-native versioning so continuously retrained checkpoints remain reproducible without breaking downstream users:

- **One repository per base family and size.** Keep canonical filenames (`model.safetensors`, `peft/adapter_model.safetensors`, `README.md`) inside `<namespace>/vox-mens-<family>-<size>`. Mint a new repository only when the underlying base model family changes (for example `Qwen3` → `Qwen3.5` / `Qwen3.8`), and group active models, datasets, and the Playground Space inside one Hugging Face Collection.
- **`main` tracks the latest gate-passed release; `vN` tags pin immutable history.** Every gated weight promotion creates an immutable Git tag (`v1`, `v2`, `v3`, …) and records its tag and commit SHA in `ladder_index.json` and `hf_sync_manifest.json`. Production consumers pin a specific revision via `revision="v2"` or the full 40-character commit SHA; card-only documentation updates never re-tag weights.
- **Dataset versioning in lockstep.** Public evaluation (`vox-mens-eval-vox-lang-bench`) and training (`vox-mens-data-vox-lang`) dataset repos are tagged alongside major corpus and benchmark revisions so every model release remains traceable to the exact training and evaluation snapshots.
- **Superseding legacy generations.** Superseded base-family repositories (such as `vox-mens-qwen3-*`) keep their historical weights and tags intact while carrying a top-of-card notice pointing users to `vox-mens-index` and the active `Qwen3.5` / `Qwen3.8` lineup.

## Links

- [Mens native training SSOT](mens-training.md): the training pipeline, at `/reference/mens-training/`.
- [Mens training data contract](mens-training-data-contract.md): the JSONL contract, at `/reference/mens-training-data-contract/`.
- [Mens local serving SSOT](mens-serving-ssot.md): serving an adapter, at `/reference/mens-serving-ssot/`.
- [The `vox-mens-index` repository](https://huggingface.co/vox-foundation/vox-mens-index) on the Hugging Face Hub: the one place that lists every size.
- [The `vox-mens-playground` Space](https://huggingface.co/spaces/vox-foundation/vox-mens-playground) on the Hugging Face Hub: the interactive browser explorer and local server runner synced automatically alongside `vox-mens-index`.

This page links to those pages and does not copy their content.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-eval" -->
- **Crate:** `vox-eval` · **Layer:** `L2` · **Kind:** `library` · **Manifest:** [`crates/vox-eval/Cargo.toml`](../../../crates/vox-eval/Cargo.toml) · **API:** [`vox-eval`](../api/vox-eval.generated.md)
- **Description:** Evaluation metrics for model outputs and Vox code samples: deterministic scoring heuristics (format/safety/quality/parse) + MENS CompileVerdict. Not the interpreter — the `--interp` evaluator lives in vox-compiler/src/eval/.

| Kind | Symbol | Source Anchor |
|---|---|---|
| `struct` | `EvalMetrics` | [`crates/vox-eval/src/lib.rs#L36-L47`](../../../crates/vox-eval/src/lib.rs#L36-L47) |
| `fn` | `format_validity_score` | [`crates/vox-eval/src/lib.rs#L58-L68`](../../../crates/vox-eval/src/lib.rs#L58-L68) |
| `fn` | `is_safety_rejection` | [`crates/vox-eval/src/lib.rs#L71-L74`](../../../crates/vox-eval/src/lib.rs#L71-L74) |
| `fn` | `detect_constructs` | [`crates/vox-eval/src/lib.rs#L205-L213`](../../../crates/vox-eval/src/lib.rs#L205-L213) |
| `fn` | `construct_coverage_score` | [`crates/vox-eval/src/lib.rs#L220-L224`](../../../crates/vox-eval/src/lib.rs#L220-L224) |
| `fn` | `scope_compliance_score` | [`crates/vox-eval/src/lib.rs#L234-L249`](../../../crates/vox-eval/src/lib.rs#L234-L249) |
| `struct` | `CollateralDamageReport` | [`crates/vox-eval/src/lib.rs#L273-L286`](../../../crates/vox-eval/src/lib.rs#L273-L286) |
| `struct` | `CollateralDamageConfig` | [`crates/vox-eval/src/lib.rs#L290-L293`](../../../crates/vox-eval/src/lib.rs#L290-L293) |
| `fn` | `eval_collateral_damage` | [`crates/vox-eval/src/lib.rs#L311`](../../../crates/vox-eval/src/lib.rs#L311) |
| `fn` | `eval_collateral_damage_suite` | [`crates/vox-eval/src/lib.rs#L337`](../../../crates/vox-eval/src/lib.rs#L337) |
| `fn` | `cargo_build_reward` | [`crates/vox-eval/src/lib.rs#L355-L392`](../../../crates/vox-eval/src/lib.rs#L355-L392) |
| `fn` | `cargo_test_reward` | [`crates/vox-eval/src/lib.rs#L397-L434`](../../../crates/vox-eval/src/lib.rs#L397-L434) |

_Showing top 12 of 15 exported symbols from [`crates/vox-eval/src/lib.rs`](../../../crates/vox-eval/src/lib.rs)._
<!-- openwiki:auto:end -->
