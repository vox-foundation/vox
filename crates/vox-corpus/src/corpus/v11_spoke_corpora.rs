//! Phase 607 (`SPOKE-03`, `SPOKE-04`): Compiler/oracle-verified `v11.0` spoke corpora builders,
//! `16`-suite `HeldoutFirewall` zero-leak validator, and exact McNemar paired `p < 0.05` gate evaluator.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::corpus::corpus_readiness::verify_vox_admission;
use crate::corpus::v7::decontaminate::{DecontaminateThresholds, HeldoutFirewall};
use crate::corpus::v7::normalize_jsonl_row;
use crate::training::spoke_roundtrip::verify_rust_roundtrip;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct V11SpokeCorpusRow {
    pub id: String,
    pub prompt: String,
    pub response: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rejected: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_error_code: Option<String>,
    pub messages: Vec<serde_json::Value>,
    pub instruction: String,
    pub output: String,
    pub category: String,
    pub source: String,
    pub origin: String,
    pub rating: u8,
    pub schema_version: String,
    pub lane: String,
    pub response_mode: String,
    pub task_family: String,
    pub training_eligible: bool,
}

impl V11SpokeCorpusRow {
    #[allow(clippy::too_many_arguments)]
    fn new_sft(
        id: impl Into<String>,
        prompt: impl Into<String>,
        response: impl Into<String>,
        category: impl Into<String>,
        source: impl Into<String>,
        lane: impl Into<String>,
        task_family: impl Into<String>,
    ) -> Self {
        let prompt = prompt.into();
        let response = response.into();
        let messages = vec![
            json!({ "role": "user", "content": prompt }),
            json!({ "role": "assistant", "content": response }),
        ];
        Self {
            id: id.into(),
            prompt: prompt.clone(),
            response: response.clone(),
            chosen: None,
            rejected: None,
            expected_error_code: None,
            messages,
            instruction: prompt,
            output: response,
            category: category.into(),
            source: source.into(),
            origin: "v11_verified_synth".to_string(),
            rating: 5,
            schema_version: "vox_dogfood_v1".to_string(),
            lane: lane.into(),
            response_mode: "code_only".to_string(),
            task_family: task_family.into(),
            training_eligible: true,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn new_dpo(
        id: impl Into<String>,
        prompt: impl Into<String>,
        chosen: impl Into<String>,
        rejected: impl Into<String>,
        expected_error_code: impl Into<String>,
        source: impl Into<String>,
        lane: impl Into<String>,
        task_family: impl Into<String>,
    ) -> Self {
        let chosen = chosen.into();
        let rejected = rejected.into();
        let mut row = Self::new_sft(
            id,
            prompt,
            chosen.clone(),
            "forbidden_error_to_fix_dpo",
            source,
            lane,
            task_family,
        );
        row.chosen = Some(chosen);
        row.rejected = Some(rejected);
        row.expected_error_code = Some(expected_error_code.into());
        row
    }
}

/// Contingency table over a paired held-out evaluation (`N = both_pass + b + c + both_fail`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct McNemarContingency {
    pub both_pass: usize,
    /// Passed baseline Arm A, failed candidate Arm B (`b`).
    pub baseline_only_pass: usize,
    /// Failed baseline Arm A, passed candidate Arm B (`c`).
    pub candidate_only_pass: usize,
    pub both_fail: usize,
}

impl McNemarContingency {
    #[must_use]
    pub const fn total(&self) -> usize {
        self.both_pass + self.baseline_only_pass + self.candidate_only_pass + self.both_fail
    }

    #[must_use]
    pub fn baseline_accuracy(&self) -> f64 {
        let total = self.total();
        if total == 0 {
            return 0.0;
        }
        (self.both_pass + self.baseline_only_pass) as f64 / total as f64
    }

    #[must_use]
    pub fn candidate_accuracy(&self) -> f64 {
        let total = self.total();
        if total == 0 {
            return 0.0;
        }
        (self.both_pass + self.candidate_only_pass) as f64 / total as f64
    }
}

/// Gate evaluation outcome for one spoke in `contracts/reports/mens-v11-spoke-summary.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McNemarGateVerdict {
    pub spoke: String,
    pub suite: String,
    pub baseline_arm: String,
    pub candidate_arm: String,
    pub contingency: McNemarContingency,
    pub baseline_accuracy: f64,
    pub candidate_accuracy: f64,
    pub exact_two_sided_p_value: f64,
    pub collateral_delta: f64,
    pub promoted: bool,
    pub rejection_reason: Option<String>,
}

/// Schema matching `contracts/reports/mens-v11-spoke-summary.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MensV11SpokeSummaryReport {
    pub schema_version: String,
    pub generated_at: String,
    pub p_value_threshold: f64,
    pub verdicts: Vec<McNemarGateVerdict>,
}

/// Exact two-sided McNemar p-value via binomial tail `2 * sum_{k=0..=min(b,c)} C(n, k) 0.5^n`
/// using an $O(n)$ precomputed log-factorial table.
#[must_use]
pub fn exact_mcnemar_two_sided_p(baseline_only_pass: usize, candidate_only_pass: usize) -> f64 {
    let n = baseline_only_pass.saturating_add(candidate_only_pass);
    if n == 0 {
        return 1.0;
    }
    let m = baseline_only_pass.min(candidate_only_pass);
    let mut ln_fact = Vec::with_capacity(n + 1);
    ln_fact.push(0.0f64);
    let mut acc = 0.0f64;
    for k in 1..=n {
        acc += (k as f64).ln();
        ln_fact.push(acc);
    }
    let ln_n_fact = ln_fact[n];
    let ln_half_pow_n = -(n as f64) * std::f64::consts::LN_2;
    let mut one_sided = 0.0f64;
    for k in 0..=m {
        let ln_comb = ln_n_fact - ln_fact[k] - ln_fact[n - k];
        one_sided += (ln_comb + ln_half_pow_n).exp();
    }
    (2.0 * one_sided).clamp(0.0, 1.0)
}

/// Evaluate paired baseline vs candidate contingency under strict `p < max_p` and non-negative collateral.
/// Fails closed (`promoted = false`) if any floating-point input or derived p-value is non-finite (`NaN`/`Inf`).
#[must_use]
pub fn evaluate_mcnemar_gate(
    spoke: &str,
    suite: &str,
    baseline_arm: &str,
    candidate_arm: &str,
    contingency: McNemarContingency,
    collateral_delta: f64,
    max_p: f64,
) -> McNemarGateVerdict {
    let p_val = exact_mcnemar_two_sided_p(
        contingency.baseline_only_pass,
        contingency.candidate_only_pass,
    );
    let baseline_accuracy = contingency.baseline_accuracy();
    let candidate_accuracy = contingency.candidate_accuracy();

    let mut rejection_reason = None;
    let mut promoted = true;
    if !max_p.is_finite() || !collateral_delta.is_finite() || !p_val.is_finite() {
        promoted = false;
        rejection_reason = Some(format!(
            "non-finite gate metric rejected (p_val={p_val}, max_p={max_p}, collateral_delta={collateral_delta})"
        ));
    } else if max_p <= 0.0 {
        promoted = false;
        rejection_reason = Some(format!("invalid p-value threshold max_p={max_p} <= 0.0"));
    } else if contingency.candidate_only_pass <= contingency.baseline_only_pass {
        promoted = false;
        rejection_reason = Some(format!(
            "candidate did not outperform baseline on discordant pairs (c={} <= b={})",
            contingency.candidate_only_pass, contingency.baseline_only_pass
        ));
    } else if p_val >= max_p {
        promoted = false;
        rejection_reason = Some(format!(
            "McNemar exact p={p_val:.6} did not beat threshold < {max_p}"
        ));
    } else if collateral_delta < 0.0 {
        promoted = false;
        rejection_reason = Some(format!(
            "collateral regression detected: collateral_delta={collateral_delta:.4} < 0.0"
        ));
    }

    McNemarGateVerdict {
        spoke: spoke.to_string(),
        suite: suite.to_string(),
        baseline_arm: baseline_arm.to_string(),
        candidate_arm: candidate_arm.to_string(),
        contingency,
        baseline_accuracy,
        candidate_accuracy,
        exact_two_sided_p_value: p_val,
        collateral_delta,
        promoted,
        rejection_reason,
    }
}

fn parse_expect_error_code(raw: &str) -> String {
    raw.lines()
        .find_map(|l| l.trim().strip_prefix("// expect-error:"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "vox/vuv/unspecified".to_string())
}

fn strip_expect_error_header(raw: &str) -> String {
    raw.lines()
        .filter(|l| !l.trim_start().starts_with("// expect-error:"))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Build the `vox-lang` (`v11.0`) VUV v2 + `examples/forbidden/` DPO corpus.
pub fn build_v11_vox_lang_corpus(repo_root: &Path) -> anyhow::Result<Vec<V11SpokeCorpusRow>> {
    let mut rows = Vec::new();

    // Part A: Real `examples/forbidden/` compile-error -> repair DPO pairs (completely distinct from vuv_v2_bench!)
    let dpo_repairs: [(&str, &str, &str); 36] = [
        (
            "vuv2_banned_emoji_in_button.vox",
            "Replace the banned pictographic emoji inside this synthesizer patch button with an accessible VUV v2 icon primitive.",
            "component SynthTriggerPatch() {\n    state triggered: int = 0\n    view: button(radius=\"md\", on_click={fn() { triggered = triggered + 1 }}) {\n        icon(name=\"zap\") {}\n        text() { \"Fire Patch\" }\n    }\n}",
        ),
        (
            "vuv2_bracketed_placeholder_button.vox",
            "Replace bracketed placeholder button copy with concrete actionable UI wording.",
            "component MixdownExportBtn() {\n    state exported: int = 0\n    view: button(radius=\"md\", on_click={fn() { exported = exported + 1 }}) { \"Export Mixdown\" }\n}",
        ),
        (
            "vuv2_digital_sky_hue_leak.vox",
            "Remove banned digital sky color on a warm dark surface using semantic surface styling.",
            "component MasteringMeterCard() {\n    state armed: bool = false\n    view: panel(surface=\"arcane\", bg=\"zinc.900\", border_color=\"amber.600\", pad=\"4\") {\n        text() { \"Analog peak meter safe margin\" }\n        button(radius=\"md\", on_click={fn() { armed = not armed }}) { \"Arm Meter\" }\n    }\n}",
        ),
        (
            "vuv2_digital_violet_clash.vox",
            "Eliminate neon violet clash inside a studio rack strip by relying on canonical surface tokens.",
            "component RackEqModule() {\n    state bypass: bool = false\n    view: card(surface=\"slate\", pad=\"4\") {\n        text() { \"Parametric 4-band equalizer\" }\n        button(radius=\"md\", on_click={fn() { bypass = not bypass }}) { \"Toggle Bypass\" }\n    }\n}",
        ),
        (
            "vuv2_fixed_chart_size.vox",
            "Fix hardcoded pixel chart box dimensions using `fill_parent=true` inside a `bento_card`.",
            "component AudioSpectrumPanel() {\n    state paused: bool = false\n    view: bento_card(surface=\"slate\", pad=\"4\") {\n        area_chart(fill_parent=true) { text() { \"Live spectrum curve\" } }\n        button(radius=\"md\", on_click={fn() { paused = not paused }}) { \"Freeze Spectrum\" }\n    }\n}",
        ),
        (
            "vuv2_font_family_sprawl.vox",
            "Consolidate disparate display font families to at most `sans` and `mono` inside a telemetry tile.",
            "component ClockDriftReadout() {\n    state synced: bool = true\n    view: card(surface=\"arcane\", pad=\"4\") {\n        heading(level=3, font_family=\"sans\") { \"PTP Grandmaster Clock\" }\n        text(font_family=\"mono\", size=\"sm\") { \"offset +0.02 ms\" }\n        button(radius=\"md\", on_click={fn() { synced = true }}) { \"Calibrate\" }\n    }\n}",
        ),
        (
            "vuv2_hollow_click_handler.vox",
            "Replace a hollow noop click lambda with an actual state mutation on a hardware stepper control.",
            "component StepperAdvanceBtn() {\n    state step_pos: int = 0\n    view: row(wrap=true, gap=\"2\") {\n        text() { \"Step index\" }\n        button(radius=\"md\", on_click={fn() { step_pos = step_pos + 1 }}) { \"Advance Step\" }\n    }\n}",
        ),
        (
            "vuv2_nested_surface_header.vox",
            "Flatten a nested `surface_header` inside an embedded drawer pane into a simple `heading`.",
            "component SubInspectorPanel() {\n    state expanded: bool = false\n    view: panel(embedded=true, surface=\"slate\", pad=\"4\") {\n        heading(level=3) { \"Routing Matrix\" }\n        button(radius=\"md\", on_click={fn() { expanded = not expanded }}) { \"Expand Matrix\" }\n    }\n}",
        ),
        (
            "vuv2_overlay_duplicate_z.vox",
            "Assign separate semantic overlay layers (`z=\"modal\"` vs `z=\"toast\"`) for dialog and toast alerts.",
            "component ExportProgressOverlays() {\n    state modal_up: bool = false\n    state toast_up: bool = true\n    view: column(gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { modal_up = true }}) { \"Show Stem Settings\" }\n        if modal_up {\n            modal(z=\"modal\", surface=\"arcane\") {\n                card(pad=\"4\") {\n                    text() { \"Bit Depth 24-bit\" }\n                    button(radius=\"md\", on_click={fn() { modal_up = false }}) { \"Done\" }\n                }\n            }\n        }\n        if toast_up {\n            toast(position=\"bottom-right\", z=\"toast\", surface=\"slate\") {\n                text() { \"Stems rendered cleanly\" }\n            }\n        }\n    }\n}",
        ),
        (
            "vuv2_overlay_loose_numeric_z.vox",
            "Replace arbitrary numeric `z` index layers with canonical semantic overlay z-layers.",
            "component ConfirmPresetDialog() {\n    state shown: bool = false\n    view: column(gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { shown = true }}) { \"Load Bank\" }\n        if shown {\n            modal(z=\"modal\", surface=\"slate\") {\n                card(pad=\"4\") {\n                    text() { \"Overwrite synth bank?\" }\n                    button(radius=\"md\", on_click={fn() { shown = false }}) { \"Confirm\" }\n                }\n            }\n        }\n    }\n}",
        ),
        (
            "vuv2_overlay_position_conflict.vox",
            "Resolve toast corner placement collision by assigning distinct corners to separate status notices.",
            "component DualStatusToasts() {\n    state show_a: bool = true\n    state show_b: bool = true\n    view: column(gap=\"2\") {\n        if show_a {\n            toast(position=\"top-right\", z=\"toast\", surface=\"arcane\") { text() { \"DSP online\" } }\n        }\n        if show_b {\n            toast(position=\"bottom-right\", z=\"toast\", surface=\"slate\") { text() { \"MIDI linked\" } }\n        }\n    }\n}",
        ),
        (
            "vuv2_paper_button_no_handler.vox",
            "Attach a stateful `on_click` handler to a dead paper button in a soundboard pad.",
            "component LiveTriggerPad() {\n    state hits: int = 0\n    view: column(pad=\"3\", gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { hits = hits + 1 }}) { \"Trigger Sample\" }\n    }\n}",
        ),
        (
            "vuv2_paper_input_no_bind.vox",
            "Bind a reactive `str` state variable via `bind=` onto a previously stateless text field.",
            "component BoundPresetRename() {\n    state patch_name: str = \"WarmBrass\"\n    view: panel(surface=\"slate\", pad=\"3\") {\n        input(placeholder=\"Patch label\", bind=patch_name)\n        button(radius=\"md\", on_click={fn() { patch_name = \"Default\" }}) { \"Reset\" }\n    }\n}",
        ),
        (
            "vuv2_paper_switch_no_bind.vox",
            "Attach real reactive toggle state and accessible `aria_label` to an unbound `switch`.",
            "component PhantomPowerSwitch() {\n    state phantom_on: bool = false\n    view: row(wrap=true, gap=\"3\", items=\"center\") {\n        text() { \"48V Phantom Power\" }\n        switch(aria_label=\"Toggle 48V phantom power\", on_click={fn() { phantom_on = not phantom_on }}) { \"48V\" }\n    }\n}",
        ),
        (
            "vuv2_raw_backtick_in_heading.vox",
            "Remove literal backticks from inside a heading label and display technical tokens in a `badge`.",
            "component TelemetryNodeTitle() {\n    state checked: int = 0\n    view: row(wrap=true, gap=\"2\", items=\"center\") {\n        heading(level=3) { \"Audio Engine Transport\" }\n        badge(font_family=\"mono\") { \"alsa-jack\" }\n        button(radius=\"md\", on_click={fn() { checked = checked + 1 }}) { \"Ping\" }\n    }\n}",
        ),
        (
            "vuv2_raw_native_select.vox",
            "Replace a raw unstyled native `<select>` element with an accessible bound VUV v2 `combobox`.",
            "component SampleRatePicker() {\n    state rate: str = \"48kHz\"\n    view: panel(surface=\"arcane\", pad=\"4\") {\n        combobox(aria_label=\"Sample rate chooser\", bind=rate) { text() { rate } }\n    }\n}",
        ),
        (
            "vuv2_row_nowrap_overflow_desktop.vox",
            "Eliminate desktop horizontal overflow on a fixed-width `row(wrap=false)` by enabling `wrap=true`.",
            "component DesktopCueDeck() {\n    state played: int = 0\n    view: row(wrap=true, gap=\"3\", pad=\"3\") {\n        panel(min_w=\"280px\", pad=\"3\") { text() { \"Cue Deck A\" } }\n        panel(min_w=\"280px\", pad=\"3\") { text() { \"Cue Deck B\" } }\n        button(radius=\"md\", on_click={fn() { played = played + 1 }}) { \"Sync Decks\" }\n    }\n}",
        ),
        (
            "vuv2_row_nowrap_overflow_mobile.vox",
            "Allow wrapping and safe-area insets on mobile cards to prevent `375px` viewport clipping.",
            "component TabletSceneDeck() {\n    state active_scene: int = 1\n    view: row(wrap=true, safe_area=\"all\", gap=\"3\") {\n        panel(min_w=\"140px\", pad=\"3\") { text() { \"Scene Alpha\" } }\n        panel(min_w=\"140px\", pad=\"3\") { text() { \"Scene Beta\" } }\n        button(min_h=\"44px\", radius=\"md\", on_click={fn() { active_scene = active_scene + 1 }}) { \"Next Scene\" }\n    }\n}",
        ),
        (
            "vuv2_sub_floor_9px_text.vox",
            "Bump sub-floor 9px metadata copy up to accessible `size=\"xs\"` typography.",
            "component ReadableGainScale() {\n    state reset_cnt: int = 0\n    view: panel(surface=\"slate\", pad=\"3\") {\n        text(size=\"xs\") { \"Headroom -12 dBFS nominal\" }\n        button(radius=\"md\", on_click={fn() { reset_cnt = reset_cnt + 1 }}) { \"Zero\" }\n    }\n}",
        ),
        (
            "vuv2_theme_matrix_contrast.vox",
            "Fix dual-theme contrast violation by letting the semantic surface pair manage `--fg` ink automatically.",
            "component MatrixContrastMeter() {\n    state armed: bool = true\n    view: panel(surface=\"arcane\", pad=\"4\") {\n        text() { \"Dual-theme legibility preserved\" }\n        button(radius=\"md\", on_click={fn() { armed = not armed }}) { \"Toggle\" }\n    }\n}",
        ),
        (
            "vuv2_toolbar_unprioritized_wrap.vox",
            "Prevent toolbar overflow by setting `collapse_priority=2` on secondary badges and permitting clean wrapping.",
            "component TransportActionBar() {\n    state playing: bool = false\n    view: row(wrap=true, gap=\"2\", pad=\"2\", items=\"center\") {\n        button(radius=\"md\", on_click={fn() { playing = not playing }}) { \"Play\" }\n        badge(collapse_priority=2) { \"120 BPM\" }\n        badge(collapse_priority=3) { \"4/4\" }\n    }\n}",
        ),
        (
            "vuv2_touch_target_too_small_button.vox",
            "Increase undersized desktop icon button target dimensions to accessible touch/click bounds (`min_h=\"44px\"`).",
            "component AccessibleRecordButton() {\n    state recording: bool = false\n    view: button(min_h=\"44px\", min_w=\"44px\", radius=\"md\", on_click={fn() { recording = not recording }}) { \"Rec\" }\n}",
        ),
        (
            "vuv2_touch_target_too_small_mobile.vox",
            "Ensure mobile transport controls honor `safe_area=\"bottom\"` and >= 44pt target height.",
            "component MobileTransportButtons() {\n    state playing: bool = false\n    view: status_bar(safe_area=\"bottom\", surface=\"slate\") {\n        button(min_h=\"48px\", radius=\"md\", on_click={fn() { playing = not playing }}) { \"Transport\" }\n    }\n}",
        ),
        (
            "vuv2_unbeveled_button_rounded_none.vox",
            "Restore tactile `radius=\"md\"` beveling onto flat `radius=\"none\"` action triggers.",
            "component BeveledTriggerSwitch() {\n    state armed: int = 0\n    view: row(wrap=true, gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { armed = armed + 1 }}) { \"Engage\" }\n    }\n}",
        ),
        (
            "vuv2_unbounded_skeleton.vox",
            "Add `loading_fallback=true` and explicit bounds onto a standalone loading `skeleton` node.",
            "component BoundedWaveformSkeleton() {\n    state reloads: int = 0\n    view: column(gap=\"2\", pad=\"3\") {\n        skeleton(w=\"full\", h=\"80px\", loading_fallback=true) { text() { \"Decoding waveform\" } }\n        button(radius=\"md\", on_click={fn() { reloads = reloads + 1 }}) { \"Retry Decode\" }\n    }\n}",
        ),
        (
            "vuv2_untyped_tauri_invoke.vox",
            "Replace raw string `invoke(...)` with a strongly typed `.vox` `mutation` RPC.",
            "mutation trigger_audio_bounce(format: str) to Result[str] {\n    return Ok(format)\n}\n\ncomponent TypedBouncePanel() {\n    state fmt: str = \"wav\"\n    view: button(radius=\"md\", on_click={fn() { trigger_audio_bounce(fmt) }}) { \"Bounce Audio\" }\n}",
        ),
        (
            "absolute_in_partition.vox",
            "Avoid absolute positioning inside a dock partition by using flow alignment in `stack`.",
            "component FlowAlignedDockTile() {\n    state pinned: bool = false\n    view: stack(surface=\"slate\", pad=\"4\", gap=\"2\") {\n        text() { \"Docked safely without overlap\" }\n        button(radius=\"md\", on_click={fn() { pinned = not pinned }}) { \"Pin Tile\" }\n    }\n}",
        ),
        (
            "contrast_gray_on_white.vox",
            "Eliminate low-contrast gray-on-white body copy using surface semantic foreground pairing.",
            "component ContrastSafeLegend() {\n    state visible: bool = true\n    view: panel(surface=\"arcane\", pad=\"4\") {\n        text(size=\"sm\") { \"High-contrast calibrated legend\" }\n        button(radius=\"md\", on_click={fn() { visible = not visible }}) { \"Hide\" }\n    }\n}",
        ),
        (
            "modal_inside_toast.vox",
            "Move nested `modal` out of `toast` into a sibling overlay slot with explicit `z=\"modal\"`.",
            "component SiblingOverlaySlotFix() {\n    state dialog_on: bool = false\n    view: column(gap=\"2\") {\n        toast(position=\"top-right\", z=\"toast\", surface=\"slate\") { text() { \"Clip saved\" } }\n        button(radius=\"md\", on_click={fn() { dialog_on = true }}) { \"Inspect Clip\" }\n        if dialog_on {\n            modal(z=\"modal\", surface=\"arcane\") {\n                card(pad=\"4\") {\n                    text() { \"Clip metadata\" }\n                    button(radius=\"md\", on_click={fn() { dialog_on = false }}) { \"Close\" }\n                }\n            }\n        }\n    }\n}",
        ),
        (
            "raw_class_occlusion.vox",
            "Remove raw positioning escape classes causing overlapping siblings and arrange via `row(wrap=true)`.",
            "component NonOccludingControlStrip() {\n    state count: int = 0\n    view: row(wrap=true, gap=\"3\", pad=\"3\") {\n        badge() { \"Channel 1\" }\n        button(radius=\"md\", on_click={fn() { count = count + 1 }}) { \"Solo\" }\n    }\n}",
        ),
        (
            "raw_z_index.vox",
            "Replace hardcoded z-index layers with VUV semantic `z=\"popover\"` overlay ordering.",
            "component SemanticPopoverOverlay() {\n    state open: bool = false\n    view: column(gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { open = not open }}) { \"Routing Popover\" }\n        if open {\n            popover(position=\"bottom\", z=\"popover\", surface=\"slate\") {\n                text() { \"Bus A -> Master\" }\n            }\n        }\n    }\n}",
        ),
        (
            "system_overlay_reserved.vox",
            "Use `modal(z=\"modal\")` instead of attempting to author into reserved system overlay tiers.",
            "component UserSpaceDialogSurface() {\n    state open: bool = false\n    view: column(gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { open = true }}) { \"Preferences\" }\n        if open {\n            modal(z=\"modal\", surface=\"arcane\") {\n                card(pad=\"4\") {\n                    text() { \"Studio preferences\" }\n                    button(radius=\"md\", on_click={fn() { open = false }}) { \"Save\" }\n                }\n            }\n        }\n    }\n}",
        ),
        (
            "tier_inversion_modal_in_chrome.vox",
            "Keep dialogs at `z=\"modal\"` rather than inverting them inside window chrome layers.",
            "component CleanTopLevelDialog() {\n    state open: bool = false\n    view: column(gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { open = true }}) { \"About Synth\" }\n        if open {\n            modal(z=\"modal\", surface=\"slate\") {\n                card(pad=\"4\") {\n                    text() { \"Vox Synth v1.0\" }\n                    button(radius=\"md\", on_click={fn() { open = false }}) { \"OK\" }\n                }\n            }\n        }\n    }\n}",
        ),
        (
            "tokens_low_contrast_pair.vox",
            "Ensure light-surface cards inherit high-contrast ink tokens rather than manual low-contrast pairs.",
            "component ContrastCheckedTokenPanel() {\n    state active: bool = true\n    view: card(surface=\"slate\", pad=\"4\") {\n        text() { \"Token contrast meets WCAG threshold\" }\n        button(radius=\"md\", on_click={fn() { active = not active }}) { \"Verify\" }\n    }\n}",
        ),
        (
            "unknown_color.vox",
            "Replace invented unverified color token names with canonical surface/palette tokens.",
            "component ValidTokenColorBadge() {\n    state count: int = 0\n    view: panel(surface=\"arcane\", border_color=\"amber.600\", pad=\"3\") {\n        badge() { \"Calibrated\" }\n        button(radius=\"md\", on_click={fn() { count = count + 1 }}) { \"Tick\" }\n    }\n}",
        ),
        (
            "unknown_kwarg_typo.vox",
            "Fix misspelled primitive kwarg typos using canonical `pad=\"4\"` spacing kwargs.",
            "component CanonicalPaddingPanel() {\n    state clicks: int = 0\n    view: panel(surface=\"slate\", pad=\"4\", radius=\"md\") {\n        text() { \"Canonical pad kwarg applied\" }\n        button(radius=\"md\", on_click={fn() { clicks = clicks + 1 }}) { \"Apply\" }\n    }\n}",
        ),
    ];

    for (filename, prompt_txt, chosen_src) in dpo_repairs {
        let fpath = repo_root.join("examples/forbidden").join(filename);
        let raw_forbidden = std::fs::read_to_string(&fpath)
            .with_context(|| format!("read forbidden fixture {}", fpath.display()))?;
        let code = parse_expect_error_code(&raw_forbidden);
        let rejected_body = strip_expect_error_header(&raw_forbidden);
        let full_prompt = format!(
            "{prompt_txt}\n\nRejected `.vox` fixture (`{code}` from `{filename}`):\n```vox\n{rejected_body}\n```"
        );
        rows.push(V11SpokeCorpusRow::new_dpo(
            format!("v11_dpo_{filename}"),
            full_prompt,
            chosen_src,
            rejected_body,
            code,
            format!("examples/forbidden/{filename}"),
            "vox_codegen",
            "vuv2_forbidden_dpo",
        ));
    }

    // Part B: 16 distinct non-held-out VUV v2 & FMWK full-stack SFT examples (distinct domains: audio synth, medical tablet, CNC, astronomy, etc.)
    let sft_defs: [(&str, &str, &str); 16] = [
        (
            "v11_sft_synth_01",
            "Build a `.vox` modular synthesizer rack component `SynthModularRack` using `dock_shell`, `rotary_knob`, and `slider`.",
            "component SynthModularRack() {\n    state cutoff: int = 440\n    state resonance: int = 35\n    view: dock_shell(surface=\"arcane\", pad=\"4\") {\n        surface_header() { heading(level=2) { \"Analog Filter Bank\" } }\n        row(wrap=true, gap=\"4\", items=\"center\") {\n            rotary_knob(aria_label=\"Resonance\", bind=resonance) {}\n            slider(aria_label=\"Cutoff frequency\", bind=cutoff) {}\n        }\n    }\n}",
        ),
        (
            "v11_sft_cnc_02",
            "Write a `.vox` CNC spindle telemetry card `CncSpindleBento` with `bento_grid(cols=2)`, `stat_kpi`, and `sparkline(fill_parent=true)`.",
            "component CncSpindleBento() {\n    state halted: bool = false\n    view: bento_grid(cols=2, gap=\"4\") {\n        bento_card(surface=\"slate\", pad=\"4\") {\n            stat_kpi() {\n                text(size=\"xs\") { \"Spindle RPM\" }\n                heading(level=3) { \"18,400\" }\n            }\n        }\n        bento_card(surface=\"slate\", pad=\"4\") {\n            sparkline(fill_parent=true) { text() { \"Torque load\" } }\n            button(radius=\"md\", on_click={fn() { halted = not halted }}) { \"Feed Hold\" }\n        }\n    }\n}",
        ),
        (
            "v11_sft_route_03",
            "Author a typed `.vox` `/tracks` route with search `{ genre: str = \"ambient\", bpm: int = 90 }`, `loader`, and `navigate` control.",
            "query list_tracks(genre: str, bpm: int) to list[str] {\n    return [\"Solar Drift\"]\n}\n\ncomponent TrackTableView(data: list[str]) {\n    view: column(gap=\"3\", pad=\"4\") {\n        button(radius=\"md\", on_click={fn() { navigate(\"/tracks\", { genre: \"synth\", bpm: 124 }) }}) { \"Filter Upbeat\" }\n        for tr in data key=tr { badge() { tr } }\n    }\n}\n\nroutes {\n    \"/tracks\" to TrackTableView with (loader: list_tracks, search: { genre: str = \"ambient\", bpm: int = 90 })\n}",
        ),
        (
            "v11_sft_live_04",
            "Define a `@live` stream `watch_telemetry_frames` returning `Stream[str]` paired with an oscilloscope terminal view.",
            "@live\nquery watch_telemetry_frames(bus: str) to Stream[str] {\n    return [\"frame:ready\"]\n}\n\ncomponent ScopeFeedPanel() {\n    state frozen: bool = false\n    view: column(gap=\"2\", pad=\"3\") {\n        terminal_well(pad=\"3\") { text() { \"Bus live samples\" } }\n        button(radius=\"md\", on_click={fn() { frozen = not frozen }}) { \"Freeze\" }\n    }\n}",
        ),
        (
            "v11_sft_cache_05",
            "Implement a `@cache(ttl: \"120s\", tags: [\"presets\"])` query invalidated by `mutation(invalidates: [load_presets]) store_preset`.",
            "@cache(ttl: \"120s\", tags: [\"presets\"])\nquery load_presets() to list[str] {\n    return [\"Init Saw\"]\n}\n\nmutation(invalidates: [load_presets]) store_preset(title: str) to Result[str] {\n    invalidate_tag(\"presets\")\n    return Ok(title)\n}\n\ncomponent PresetSaverCard(data: list[str]) {\n    state name_val: str = \"Lead\"\n    view: panel(surface=\"arcane\", pad=\"4\") {\n        input(placeholder=\"Preset name\", bind=name_val)\n        button(radius=\"md\", on_click={fn() { store_preset(name_val) }}) { \"Save Preset\" }\n    }\n}",
        ),
        (
            "v11_sft_auth_cache_06",
            "Write an authenticated `@cache(ttl: \"90s\", tags: [\"keys\"], vary: [\"user\"]) @auth(\"jwt\")` endpoint + viewer component.",
            "@cache(ttl: \"90s\", tags: [\"keys\"], vary: [\"user\"])\n@auth(\"jwt\")\nquery list_vault_labels() to list[str] {\n    return [\"studio-key-1\"]\n}\n\ncomponent VaultLabelsList(data: list[str]) {\n    view: list(pad=\"3\") {\n        for k in data key=k { list_item() { text() { k } } }\n    }\n}",
        ),
        (
            "v11_sft_med_07",
            "Create a mobile triage tablet header `TriageTabletShell` using `safe_area=\"all\"`, `min_h=\"48px\"` action buttons, and `surface=\"slate\"`.",
            "component TriageTabletShell() {\n    state mode: str = \"vitals\"\n    view: app_shell(safe_area=\"all\", surface=\"slate\") {\n        column(flex=\"1\", pad=\"4\") {\n            heading(level=2) { \"Ward 3 Vitals\" }\n            text() { mode }\n        }\n        status_bar(safe_area=\"bottom\") {\n            button(min_h=\"48px\", radius=\"md\", on_click={fn() { mode = \"vitals\" }}) { \"Vitals\" }\n            button(min_h=\"48px\", radius=\"md\", on_click={fn() { mode = \"notes\" }}) { \"Notes\" }\n        }\n    }\n}",
        ),
        (
            "v11_sft_split_08",
            "Build an astronomical observation split pane `SkyMapSplitWorkbench` with `split_pane(orientation=\"horizontal\")`.",
            "component SkyMapSplitWorkbench() {\n    state tracking: bool = true\n    view: split_pane(orientation=\"horizontal\", surface=\"arcane\", pad=\"3\") {\n        panel(pad=\"4\") { text() { \"RA 18h 36m\" } }\n        panel(pad=\"4\") {\n            button(radius=\"md\", on_click={fn() { tracking = not tracking }}) { \"Toggle Sidereal\" }\n        }\n    }\n}",
        ),
        (
            "v11_sft_palette_09",
            "Implement an instrument quick-jump `InstrumentCommandPalette` using `command_palette(z=\"modal\")` and bound search text.",
            "component InstrumentCommandPalette() {\n    state cmd_q: str = \"\"\n    state visible: bool = false\n    view: column(gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { visible = true }}) { \"Jump Command\" }\n        if visible {\n            command_palette(z=\"modal\", surface=\"slate\") {\n                column(pad=\"4\", gap=\"2\") {\n                    input(placeholder=\"Search patches...\", bind=cmd_q)\n                    button(radius=\"md\", on_click={fn() { visible = false }}) { \"Dismiss\" }\n                }\n            }\n        }\n    }\n}",
        ),
        (
            "v11_sft_drawer_10",
            "Build an audio plugin parameter sheet using `drawer(position=\"right\", z=\"modal\")` with bound dry/wet textarea notes.",
            "component PluginNotesDrawer() {\n    state open: bool = false\n    state notes: str = \"\"\n    view: column(gap=\"3\", pad=\"3\") {\n        button(radius=\"md\", on_click={fn() { open = not open }}) { \"Show Notes\" }\n        if open {\n            drawer(position=\"right\", z=\"modal\", surface=\"arcane\") {\n                column(pad=\"4\", gap=\"3\") {\n                    textarea(placeholder=\"Session patch notes\", bind=notes)\n                    button(radius=\"md\", on_click={fn() { open = false }}) { \"Close Notes\" }\n                }\n            }\n        }\n    }\n}",
        ),
        (
            "v11_sft_empty_11",
            "Create a friendly `EmptySampleLibrary` onboarding view using `empty_state` and an import trigger button.",
            "component EmptySampleLibrary() {\n    state scans: int = 0\n    view: empty_state(surface=\"slate\", pad=\"6\") {\n        heading(level=2) { \"Sample Library Empty\" }\n        text() { \"Point Studio at an audio folder to index stems.\" }\n        button(radius=\"md\", on_click={fn() { scans = scans + 1 }}) { \"Scan Folder\" }\n    }\n}",
        ),
        (
            "v11_sft_tabs_12",
            "Author a `MixerBusTabs` component with `tabs` switching between `Drums`, `Bass`, and `Master` buses.",
            "component MixerBusTabs() {\n    state bus: str = \"Master\"\n    view: column(gap=\"3\", pad=\"4\") {\n        tabs() {\n            tab(on_click={fn() { bus = \"Drums\" }}) { \"Drums\" }\n            tab(on_click={fn() { bus = \"Bass\" }}) { \"Bass\" }\n            tab(on_click={fn() { bus = \"Master\" }}) { \"Master\" }\n        }\n        panel(surface=\"arcane\", pad=\"3\") { text() { bus } }\n    }\n}",
        ),
        (
            "v11_sft_table_13",
            "Build a `CueSheetDataTable` displaying sorted cue items inside `scroll_area` and `data_table`.",
            "component CueSheetDataTable(cues: list[str]) {\n    state locked: bool = false\n    view: card(surface=\"slate\", pad=\"4\") {\n        button(radius=\"md\", on_click={fn() { locked = not locked }}) { \"Lock Cues\" }\n        scroll_area(max_h=\"260px\") {\n            data_table() {\n                for c in cues key=c { list_item() { text() { c } } }\n            }\n        }\n    }\n}",
        ),
        (
            "v11_sft_dropdown_14",
            "Implement a `MidiPortDropdown` using `dropdown_menu(z=\"popover\")` with explicit port selection handlers.",
            "component MidiPortDropdown() {\n    state open: bool = false\n    state port: str = \"Port-1\"\n    view: column(gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { open = not open }}) { \"Select MIDI Port\" }\n        if open {\n            dropdown_menu(z=\"popover\", surface=\"arcane\") {\n                column(pad=\"2\", gap=\"1\") {\n                    button(radius=\"md\", on_click={fn() { port = \"Port-1\"; open = false }}) { \"Port-1\" }\n                }\n            }\n        }\n    }\n}",
        ),
        (
            "v11_sft_skeleton_15",
            "Add pending `skeleton(loading_fallback=true)` and `error` panes for a `/recordings` route table.",
            "query fetch_recordings() to list[str] {\n    return [\"take-01.wav\"]\n}\n\ncomponent RecordingsWait() {\n    view: skeleton(w=\"full\", h=\"72px\", loading_fallback=true) { text() { \"Indexing takes\" } }\n}\n\ncomponent RecordingsErr() {\n    view: card() { text() { \"Disk offline\" } }\n}\n\ncomponent RecordingsList(data: list[str]) {\n    view: list() {\n        for t in data key=t { list_item() { text() { t } } }\n    }\n}\n\nroutes {\n    \"/recordings\" to RecordingsList with (loader: fetch_recordings, pending: RecordingsWait, error: RecordingsErr)\n}",
        ),
        (
            "v11_sft_chip_16",
            "Build a horizontal mobile tag scrubber `GenreChipStrip` using `row(scroll=\"horizontal\")` and >= 44px touch buttons.",
            "component GenreChipStrip() {\n    state tag: str = \"jazz\"\n    view: row(scroll=\"horizontal\", gap=\"2\", safe_area=\"top\", pad=\"2\") {\n        button(min_h=\"44px\", radius=\"md\", on_click={fn() { tag = \"jazz\" }}) { \"Jazz\" }\n        button(min_h=\"44px\", radius=\"md\", on_click={fn() { tag = \"folk\" }}) { \"Folk\" }\n        button(min_h=\"44px\", radius=\"md\", on_click={fn() { tag = \"dub\" }}) { \"Dub\" }\n    }\n}",
        ),
    ];
    for (id, prompt_txt, body) in sft_defs {
        // Normalize statement separator in `v11_sft_dropdown_14` if multi-statement
        let normalized_body = body.replace(
            "port = \"Port-1\"; open = false",
            "port = \"Port-1\"\nopen = false",
        );
        rows.push(V11SpokeCorpusRow::new_sft(
            id,
            prompt_txt,
            normalized_body,
            "vuv2_fullstack_sft",
            format!("crates/vox-corpus/v11_sft/{id}.vox"),
            "vox_codegen",
            "vuv2_sft",
        ));
    }

    // Part C: every VUV v2 primitive in several layouts (syntax coverage).
    for r in crate::corpus::v11_vuv2_coverage::rows() {
        let source = format!("crates/vox-corpus/v11_coverage/{}.vox", r.id);
        rows.push(V11SpokeCorpusRow::new_sft(
            r.id,
            r.prompt,
            r.response,
            "vuv2_primitive_coverage",
            source,
            "vox_codegen",
            "vuv2_sft",
        ));
    }

    // Verify EVERY single chosen .vox response with verify_vox_admission!
    for r in &rows {
        let receipt = verify_vox_admission(&r.response);
        if !receipt.passed {
            bail!(
                "v11_vox_lang row {} failed verify_vox_admission ({}): {:?}",
                r.id,
                receipt.stage,
                receipt.diagnostics
            );
        }
    }

    Ok(rows)
}

/// Build the `40`-row oracle-verified `vox-arch` workspace + Tauri 2 Rust corpus.
pub fn build_v11_vox_arch_corpus() -> anyhow::Result<Vec<V11SpokeCorpusRow>> {
    let specs: [(&str, &str, &str); 40] = [
        (
            "arch_c_01",
            "Write `fold_noncrypto_bucket_key(tag: &str, bytes: &[u8]) -> u64` deterministic non-cryptographic bucket fingerprint helper.",
            "pub fn fold_noncrypto_bucket_key(tag: &str, bytes: &[u8]) -> u64 {\n    let mut h = 0x9e37_79b9_7f4a_7c15u64;\n    for &b in tag.as_bytes().iter().chain(bytes.iter()) {\n        h = h.rotate_left(7) ^ u64::from(b);\n    }\n    h\n}",
        ),
        (
            "arch_c_02",
            "Write `fold_noncrypto_byte_diff_zero(lhs: &[u8], rhs: &[u8]) -> bool` non-cryptographic bitwise slice comparison helper.",
            "pub fn fold_noncrypto_byte_diff_zero(lhs: &[u8], rhs: &[u8]) -> bool {\n    if lhs.len() != rhs.len() {\n        return false;\n    }\n    lhs.iter().zip(rhs.iter()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0\n}",
        ),
        (
            "arch_c_03",
            "Implement `check_aead_tag_len(tag: &[u8]) -> Result<(), &'static str>` requiring 16-byte Poly1305 tags.",
            "pub fn check_aead_tag_len(tag: &[u8]) -> Result<(), &'static str> {\n    if tag.len() != 16 {\n        return Err(\"expected 128-bit Poly1305 tag\");\n    }\n    Ok(())\n}",
        ),
        (
            "arch_c_04",
            "Implement `format_clavis_secret_alias(name: &str) -> String` prefixing platform secrets with `VOX_`.",
            "pub fn format_clavis_secret_alias(name: &str) -> String {\n    let upper = name.trim().to_ascii_uppercase();\n    if upper.starts_with(\"VOX_\") { upper } else { format!(\"VOX_{upper}\") }\n}",
        ),
        (
            "arch_c_05",
            "Implement `redact_credential_tail(tok: &str) -> String` shielding full bearer values from logs.",
            "pub fn redact_credential_tail(tok: &str) -> String {\n    let trimmed = tok.trim();\n    if trimmed.chars().count() <= 6 {\n        return \"***\".to_string();\n    }\n    let prefix: String = trimmed.chars().take(3).collect();\n    format!(\"{prefix}***\")\n}",
        ),
        (
            "arch_c_06",
            "Write `allowlist_safe_env_var(name: &str) -> bool` permitting only non-secret config vars like `NO_PROXY`.",
            "pub fn allowlist_safe_env_var(name: &str) -> bool {\n    matches!(name.trim(), \"NO_PROXY\" | \"VOX_HOME\" | \"VOX_PROFILE\")\n}",
        ),
        (
            "arch_c_07",
            "Implement `validate_store_table_name(table: &str) -> Result<(), &'static str>` for `vox-db` store ops.",
            "pub fn validate_store_table_name(table: &str) -> Result<(), &'static str> {\n    if table.is_empty() || !table.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {\n        return Err(\"store table name must be ascii snake_case\");\n    }\n    Ok(())\n}",
        ),
        (
            "arch_c_08",
            "Write `bounded_trace_limit(req: usize) -> usize` clamping `vox-db` session trace fetches to `[1, 1000]`.",
            "pub fn bounded_trace_limit(req: usize) -> usize {\n    req.clamp(1, 1000)\n}",
        ),
        (
            "arch_c_09",
            "Implement `detect_sql_bypass_pattern(src: &str) -> bool` checking normalized source without calling raw SQL.",
            "pub fn detect_sql_bypass_pattern(src: &str) -> bool {\n    let compact: String = src.split_whitespace().collect();\n    compact.contains(\"connection().query\") || compact.contains(\"connection().execute\")\n}",
        ),
        (
            "arch_c_10",
            "Write `build_model_activity_label(provider: &str, model: &str) -> String` for `vox_actor_runtime::llm` telemetry.",
            "pub fn build_model_activity_label(provider: &str, model: &str) -> String {\n    format!(\"llm_{}_{}\", provider.trim(), model.trim())\n}",
        ),
        (
            "arch_c_11",
            "Implement `select_cheaper_route_usd(cost_a: f64, cost_b: f64) -> &'static str` comparing candidate prices.",
            "pub fn select_cheaper_route_usd(cost_a: f64, cost_b: f64) -> &'static str {\n    if cost_a <= cost_b { \"arm_a\" } else { \"arm_b\" }\n}",
        ),
        (
            "arch_c_12",
            "Write `exponential_retry_wait_ms(retry: u32, floor_ms: u64, ceil_ms: u64) -> u64` using checked shifts.",
            "pub fn exponential_retry_wait_ms(retry: u32, floor_ms: u64, ceil_ms: u64) -> u64 {\n    let mult = 1u64.checked_shl(retry.min(12)).unwrap_or(u64::MAX);\n    floor_ms.saturating_mul(mult).min(ceil_ms)\n}",
        ),
        (
            "arch_c_13",
            "Implement `compute_prefix_kv_savings(total: usize, shared: usize) -> f64` for `oMLX` cache reporting.",
            "pub fn compute_prefix_kv_savings(total: usize, shared: usize) -> f64 {\n    if total == 0 { 0.0 } else { shared.min(total) as f64 / total as f64 }\n}",
        ),
        (
            "arch_c_14",
            "Write `layer_inversion_detected(src_layer: u8, dst_layer: u8, whitelisted: bool) -> bool` for `layers.toml`.",
            "pub fn layer_inversion_detected(src_layer: u8, dst_layer: u8, whitelisted: bool) -> bool {\n    src_layer < dst_layer && !whitelisted\n}",
        ),
        (
            "arch_c_15",
            "Implement `remaining_loc_headroom(current: usize, cap: usize) -> Option<usize>` checking crate LoC budgets.",
            "pub fn remaining_loc_headroom(current: usize, cap: usize) -> Option<usize> {\n    cap.checked_sub(current)\n}",
        ),
        (
            "arch_c_16",
            "Write `format_tauri_ipc_frame(seq: u64, event: &str) -> String` for `tauri::ipc::Channel` status chunks.",
            "pub fn format_tauri_ipc_frame(seq: u64, event: &str) -> String {\n    format!(\"{{\\\"seq\\\":{seq},\\\"event\\\":\\\"{}\\\"}}\", event.trim())\n}",
        ),
        (
            "arch_c_17",
            "Write `verify_tauri_command_slug(name: &str) -> Result<(), &'static str>` ensuring snake_case command identifiers.",
            "pub fn verify_tauri_command_slug(name: &str) -> Result<(), &'static str> {\n    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {\n        return Err(\"tauri command must be lowercase snake_case\");\n    }\n    Ok(())\n}",
        ),
        (
            "arch_c_18",
            "Implement `is_scoped_tauri_permission(perm: &str) -> bool` disallowing wildcard `*` capability strings.",
            "pub fn is_scoped_tauri_permission(perm: &str) -> bool {\n    let p = perm.trim();\n    !p.is_empty() && !p.contains('*')\n}",
        ),
        (
            "arch_c_19",
            "Write `validate_metal_page_size(bytes: usize) -> usize` aligning tensors to Apple 4096-byte Metal page bounds.",
            "pub fn validate_metal_page_size(bytes: usize) -> usize {\n    bytes.div_ceil(4096).saturating_mul(4096)\n}",
        ),
        (
            "arch_c_20",
            "Implement `can_launch_candle_metal_job(omlx_loaded_gb: f64, free_unified_gb: f64) -> bool` guarding 1-GPU exclusion.",
            "pub fn can_launch_candle_metal_job(omlx_loaded_gb: f64, free_unified_gb: f64) -> bool {\n    omlx_loaded_gb <= 0.01 && free_unified_gb >= 12.0\n}",
        ),
        (
            "arch_c_21",
            "Write `map_candle_tensor_to_mlx(key: &str) -> String` converting `.lora_a.weight` suffixes to `.lora_a`.",
            "pub fn map_candle_tensor_to_mlx(key: &str) -> String {\n    if let Some(stem) = key.strip_suffix(\".weight\") {\n        return stem.to_string();\n    }\n    key.to_string()\n}",
        ),
        (
            "arch_c_22",
            "Implement `compute_mcnemar_chi2_cc(b: usize, c: usize) -> f64` continuity-corrected paired test statistic.",
            "pub fn compute_mcnemar_chi2_cc(b: usize, c: usize) -> f64 {\n    let n = b + c;\n    if n == 0 { return 0.0; }\n    let adj = ((b as f64 - c as f64).abs() - 1.0).max(0.0);\n    (adj * adj) / (n as f64)\n}",
        ),
        (
            "arch_c_23",
            "Write `verify_adapter_manifest_files(has_cfg: bool, has_weights: bool) -> Result<(), &'static str>` for MLX bundles.",
            "pub fn verify_adapter_manifest_files(has_cfg: bool, has_weights: bool) -> Result<(), &'static str> {\n    if !has_cfg || !has_weights {\n        return Err(\"incomplete MLX adapter directory\");\n    }\n    Ok(())\n}",
        ),
        (
            "arch_c_24",
            "Write `normalize_crlf_line_endings(input: &str) -> String` enforcing LF line endings for `vox ci line-endings`.",
            "pub fn normalize_crlf_line_endings(input: &str) -> String {\n    input.replace(\"\\r\\n\", \"\\n\")\n}",
        ),
        (
            "arch_c_25",
            "Implement `strip_utf8_bom_prefix(raw: &[u8]) -> &[u8]` ensuring clean JSON/YAML config parsing.",
            "pub fn strip_utf8_bom_prefix(raw: &[u8]) -> &[u8] {\n    raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw)\n}",
        ),
        (
            "arch_c_26",
            "Write `parse_cv_mode_str(mode: Option<&str>) -> &'static str` normalizing chat CV policy strings.",
            "pub fn parse_cv_mode_str(mode: Option<&str>) -> &'static str {\n    match mode.unwrap_or(\"auto\").trim() {\n        \"off\" => \"off\",\n        \"dom\" => \"dom\",\n        \"vlm\" => \"vlm\",\n        \"deep_audit\" => \"deep_audit\",\n        _ => \"auto\",\n    }\n}",
        ),
        (
            "arch_c_27",
            "Implement `resolve_clutch_pass_budget(clutch: &str) -> u8` returning pass caps for Free/Efficiency/Balanced/Genius.",
            "pub fn resolve_clutch_pass_budget(clutch: &str) -> u8 {\n    match clutch.trim().to_ascii_lowercase().as_str() {\n        \"off\" | \"free\" => 0,\n        \"efficiency\" => 1,\n        \"balanced\" => 2,\n        \"genius\" => 4,\n        _ => 1,\n    }\n}",
        ),
        (
            "arch_c_28",
            "Write `compute_psnr_db_estimate(score: f64) -> f64` bounding PSNR estimation cleanly into `[15.0, 48.0]`.",
            "pub fn compute_psnr_db_estimate(score: f64) -> f64 {\n    let err = (1.0 - score.clamp(0.0, 0.999)).max(0.0005);\n    (10.0 * (1.0 / err).log10()).clamp(15.0, 48.0)\n}",
        ),
        (
            "arch_c_29",
            "Implement `is_test_only_artifact_path(path: &str) -> bool` flagging `.planning/` or scratch leakage into prod.",
            "pub fn is_test_only_artifact_path(path: &str) -> bool {\n    let p = path.replace('\\\\', \"/\");\n    p.contains(\"/tests/\") || p.starts_with(\".planning/\") || p.contains(\"scratch/\")\n}",
        ),
        (
            "arch_c_30",
            "Write `canonical_surface_slug(raw: &str) -> String` converting React view filenames into VUV surface IDs.",
            "pub fn canonical_surface_slug(raw: &str) -> String {\n    raw.trim().trim_end_matches(\".tsx\").trim_end_matches(\".vox\").to_string()\n}",
        ),
        (
            "arch_c_31",
            "Implement `check_port_in_loopback_range(port: u16) -> bool` validating local IPC ports above privileged 1024.",
            "pub fn check_port_in_loopback_range(port: u16) -> bool {\n    port >= 1024\n}",
        ),
        (
            "arch_c_32",
            "Write `estimate_lora_vram_mb(hidden_dim: usize, rank: usize, layers: usize) -> usize` for Metal sizing.",
            "pub fn estimate_lora_vram_mb(hidden_dim: usize, rank: usize, layers: usize) -> usize {\n    let bytes = hidden_dim.saturating_mul(rank).saturating_mul(layers).saturating_mul(8);\n    bytes.div_ceil(1024 * 1024)\n}",
        ),
        (
            "arch_c_33",
            "Write `clamp_window_dimensions(w: u32, h: u32) -> (u32, u32)` ensuring desktop minimums >= `375x600`.",
            "pub fn clamp_window_dimensions(w: u32, h: u32) -> (u32, u32) {\n    (w.max(375), h.max(600))\n}",
        ),
        (
            "arch_c_34",
            "Implement `has_valid_vox_skill_slug(name: &str) -> bool` enforcing `[a-z0-9-]` directory skill naming.",
            "pub fn has_valid_vox_skill_slug(name: &str) -> bool {\n    !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')\n}",
        ),
        (
            "arch_c_35",
            "Write `dedup_sorted_ids(ids: Vec<String>) -> Vec<String>` deterministically sorting and deduping catalog lists.",
            "pub fn dedup_sorted_ids(mut ids: Vec<String>) -> Vec<String> {\n    ids.sort();\n    ids.dedup();\n    ids\n}",
        ),
        (
            "arch_c_36",
            "Implement `calculate_iou_overlap(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> i32` detecting box occlusion area.",
            "pub fn calculate_iou_overlap(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> i32 {\n    let x_ov = (a.2.min(b.2) - a.0.max(b.0)).max(0);\n    let y_ov = (a.3.min(b.3) - a.1.max(b.1)).max(0);\n    x_ov.saturating_mul(y_ov)\n}",
        ),
        (
            "arch_c_37",
            "Write `format_audit_jsonl_line(schema: &str, kind: &str, code: &str) -> String` for `vox audit` compliance.",
            "pub fn format_audit_jsonl_line(schema: &str, kind: &str, code: &str) -> String {\n    let esc = |s: &str| -> String {\n        let mut out = String::with_capacity(s.len());\n        for ch in s.chars() {\n            match ch {\n                '\"' => out.push_str(\"\\\\\\\"\"),\n                '\\\\' => out.push_str(\"\\\\\\\\\"),\n                '\\n' => out.push_str(\"\\\\n\"),\n                '\\r' => out.push_str(\"\\\\r\"),\n                '\\t' => out.push_str(\"\\\\t\"),\n                c if (c as u32) < 0x20 => out.push_str(&format!(\"\\\\u{:04x}\", c as u32)),\n                c => out.push(c),\n            }\n        }\n        out\n    };\n    format!(\"{{\\\"schema_version\\\":\\\"{}\\\",\\\"kind\\\":\\\"{}\\\",\\\"code\\\":\\\"{}\\\"}}\", esc(schema), esc(kind), esc(code))\n}",
        ),
        (
            "arch_c_38",
            "Implement `is_forbidden_spoke_id(spoke: &str) -> bool` checking compiler-owned deterministic targets.",
            "pub fn is_forbidden_spoke_id(spoke: &str) -> bool {\n    matches!(spoke.trim(), \"css\" | \"tailwind\" | \"sql\" | \"openapi\" | \"dockerfile\" | \"tauri-json\" | \"mermaid\" | \"visus-vlm\")\n}",
        ),
        (
            "arch_c_39",
            "Write `count_compact_digest_tokens(json_str: &str) -> usize` bounding Stage 1 CV repair digests.",
            "pub fn count_compact_digest_tokens(json_str: &str) -> usize {\n    json_str.split_whitespace().count().max(json_str.len().div_ceil(4))\n}",
        ),
        (
            "arch_c_40",
            "Implement `verify_non_empty_digest_prefix(digest: &str) -> bool` requiring `xxh3_128:` or `sha256:` prefix.",
            "pub fn verify_non_empty_digest_prefix(digest: &str) -> bool {\n    digest.starts_with(\"xxh3_128:\") || digest.starts_with(\"sha256:\")\n}",
        ),
    ];

    let mut rows = Vec::with_capacity(specs.len());
    for (id, prompt, code) in specs {
        syn::parse_file(code).with_context(|| format!("syn parse failed for {id}"))?;
        let receipt = verify_rust_roundtrip(id, prompt, code);
        if !receipt.syntax_valid || !receipt.semantic_valid || !receipt.execution_passed {
            bail!(
                "v11_vox_arch row {id} failed verify_rust_roundtrip: {}",
                receipt.stdout_or_result
            );
        }
        rows.push(V11SpokeCorpusRow::new_sft(
            id,
            prompt,
            code,
            "vox_workspace_arch",
            format!("crates/vox-corpus/v11_arch/{id}.rs"),
            "vox_rust_authoring",
            "vox_arch_sft",
        ));
    }

    Ok(rows)
}

/// Build the `40`-row `ui-interop` Arm B corpus (distinct non-held-out scenarios; `.vox` verified by compiler).
pub fn build_v11_ui_interop_corpus() -> anyhow::Result<Vec<V11SpokeCorpusRow>> {
    let entries: [(&str, &str, &str, bool); 40] = [
        (
            "ui_c_01",
            "Refactor Svelte 4 `export let step = 1` + `$: next = step + 1` into Svelte 5 runes.",
            "<script lang=\"ts\">\n  let { step = 1 }: { step?: number } = $props();\n  const next = $derived(step + 1);\n</script>\n<span>{next}</span>",
            false,
        ),
        (
            "ui_c_02",
            "Build a Svelte 5 `$state` collapsible drawer toggle with accessible button semantics.",
            "<script lang=\"ts\">\n  let collapsed = $state(true);\n</script>\n<button type=\"button\" onclick={() => { collapsed = !collapsed; }}>{collapsed ? 'Expand' : 'Collapse'}</button>",
            false,
        ),
        (
            "ui_c_03",
            "Author an inline `{#snippet statusPill(ok)}` block in Svelte 5 and render it twice without legacy slot fragments.",
            "{#snippet statusPill(ok: boolean)}\n  <span class=\"pill\">{ok ? 'Verified' : 'Pending'}</span>\n{/snippet}\n<div class=\"flex gap-2\">{@render statusPill(true)}{@render statusPill(false)}</div>",
            false,
        ),
        (
            "ui_c_04",
            "Author a Svelte 5 `$effect` listener syncing document title to active route slug.",
            "<script lang=\"ts\">\n  let { title }: { title: string } = $props();\n  $effect(() => {\n    document.title = title;\n  });\n</script>",
            false,
        ),
        (
            "ui_c_05",
            "Use Svelte 5 `$derived.by` to compute bounded CV progress percentage cleanly.",
            "<script lang=\"ts\">\n  let { pass, cap }: { pass: number; cap: number } = $props();\n  const pct = $derived.by(() => (cap > 0 ? Math.min(100, Math.round((pass / cap) * 100)) : 0));\n</script>\n<span>{pct}%</span>",
            false,
        ),
        (
            "ui_c_06",
            "Expose two-way search term using `$bindable('')` inside a Svelte 5 search box.",
            "<script lang=\"ts\">\n  let { term = $bindable('') }: { term?: string } = $props();\n</script>\n<input bind:value={term} aria-label=\"Query\" />",
            false,
        ),
        (
            "ui_c_07",
            "Author a Svelte 5 `.svelte.ts` rune store tracking active audio bus solo flag.",
            "export function createSoloStore() {\n  let solo = $state(false);\n  return { get solo() { return solo; }, toggle() { solo = !solo; } };\n}",
            false,
        ),
        (
            "ui_c_08",
            "Render keyed rows in Svelte 5 `{#each tracks as t (t.slug)}` with `onclick` handler.",
            "<script lang=\"ts\">\n  let { tracks, select }: { tracks: { slug: string }[]; select: (s: string) => void } = $props();\n</script>\n{#each tracks as t (t.slug)}\n  <button type=\"button\" onclick={() => select(t.slug)}>{t.slug}</button>\n{/each}",
            false,
        ),
        (
            "ui_c_09",
            "Upgrade Tauri v1 `invoke` import to Tauri v2 `@tauri-apps/api/core` calling `list_models`.",
            "import { invoke } from '@tauri-apps/api/core';\nexport async function listModels(): Promise<string[]> {\n  return invoke<string[]>('list_models');\n}",
            false,
        ),
        (
            "ui_c_10",
            "Stream progress chunks over Tauri v2 `Channel<number>` from `@tauri-apps/api/core`.",
            "import { Channel, invoke } from '@tauri-apps/api/core';\nexport async function streamExport(onPct: (n: number) => void): Promise<void> {\n  const ch = new Channel<number>();\n  ch.onmessage = onPct;\n  await invoke('export_adapter', { onProgress: ch });\n}",
            false,
        ),
        (
            "ui_c_11",
            "Author least-privilege Tauri v2 `capabilities/studio.json` allowing only main window core & clip read.",
            "{\n  \"identifier\": \"studio\",\n  \"windows\": [\"main\"],\n  \"permissions\": [\"core:default\", \"clipboard-manager:allow-read-text\"]\n}",
            false,
        ),
        (
            "ui_c_12",
            "Write Tauri v2 `#[tauri::command]` validating clutch tier strings before persistence.",
            "#[tauri::command]\npub async fn update_clutch(clutch: String) -> Result<(), String> {\n    match clutch.as_str() {\n        \"free\" | \"efficiency\" | \"balanced\" | \"genius\" => Ok(()),\n        _ => Err(\"unsupported clutch profile\".to_string()),\n    }\n}",
            false,
        ),
        (
            "ui_c_13",
            "Pick workspace directories using `@tauri-apps/plugin-dialog` `open()` instead of removed Tauri v1 dialog API.",
            "import { open } from '@tauri-apps/plugin-dialog';\nexport async function pickFolder(): Promise<string | null> {\n  const selected = await open({ directory: true, multiple: false });\n  return typeof selected === 'string' ? selected : null;\n}",
            false,
        ),
        (
            "ui_c_14",
            "Enforce desktop minimum window geometry via `@tauri-apps/api/window` `LogicalSize`.",
            "import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';\nexport async function enforceDesktopMinSize(): Promise<void> {\n  await getCurrentWindow().setMinSize(new LogicalSize(900, 600));\n}",
            false,
        ),
        (
            "ui_c_15",
            "Send structured progress payloads using `tauri::ipc::Channel<String>` in a Rust command.",
            "#[tauri::command]\npub async fn push_stage_status(ch: tauri::ipc::Channel<String>, msg: String) -> Result<(), String> {\n    ch.send(msg).map_err(|e| e.to_string())\n}",
            false,
        ),
        (
            "ui_c_16",
            "Configure Tauri v2 `bundle.targets` and `app.withGlobalTauri` flag cleanly in desktop settings.",
            "{\n  \"build\": { \"devUrl\": \"http://127.0.0.1:5173\", \"frontendDist\": \"../dist\" },\n  \"bundle\": { \"active\": true, \"targets\": \"all\" },\n  \"app\": { \"withGlobalTauri\": false }\n}",
            false,
        ),
        (
            "ui_c_17",
            "Declare Tailwind v4 `@theme` warm bronze surface colors replacing legacy JS tailwind configs.",
            "@import \"tailwindcss\";\n@theme {\n  --color-bronze-bg: #161310;\n  --color-bronze-edge: #c4933f;\n}",
            false,
        ),
        (
            "ui_c_18",
            "Add Tailwind v4 `@utility card-bevel` defining rounded-md border radius and surface framing.",
            "@import \"tailwindcss\";\n@utility card-bevel {\n  border-radius: 0.375rem;\n  border: 1px solid var(--color-bronze-edge);\n}",
            false,
        ),
        (
            "ui_c_19",
            "Define Tailwind v4 `--font-display` and `--font-code` variables inside `@theme` keeping <= 2 families.",
            "@import \"tailwindcss\";\n@theme {\n  --font-display: \"Inter\", system-ui, sans-serif;\n  --font-code: \"JetBrains Mono\", monospace;\n}",
            false,
        ),
        (
            "ui_c_20",
            "Set Tailwind v4 semantic z-layer tokens (`--z-modal`, `--z-toast`) inside `@theme`.",
            "@import \"tailwindcss\";\n@theme {\n  --z-dropdown: 30;\n  --z-modal: 50;\n  --z-toast: 70;\n}",
            false,
        ),
        (
            "ui_c_21",
            "Define Tailwind v4 `@custom-variant high-contrast` targeting `[data-contrast=\"high\"]`.",
            "@import \"tailwindcss\";\n@custom-variant high-contrast (&:where([data-contrast=\"high\"]));",
            false,
        ),
        (
            "ui_c_22",
            "Guard desktop root scrolling cleanly inside Tailwind v4 `@layer base`.",
            "@import \"tailwindcss\";\n@layer base {\n  body { overflow-x: hidden; margin: 0; }\n}",
            false,
        ),
        (
            "ui_c_23",
            "Add safe-area bottom spacing tokens in Tailwind v4 `@theme` for iOS/Android WebViews.",
            "@import \"tailwindcss\";\n@theme {\n  --spacing-safe-b: env(safe-area-inset-bottom, 0px);\n}",
            false,
        ),
        (
            "ui_c_24",
            "Register explicit template scan globs with Tailwind v4 `@source` directives in `app.css`.",
            "@import \"tailwindcss\";\n@source \"../src/**/*.svelte\";\n@source \"../src/**/*.tsx\";",
            false,
        ),
        (
            "ui_c_25",
            "Stream large NDJSON telemetry logs in Node `.mjs` via `node:readline` and `createReadStream`.",
            "import { createReadStream } from 'node:fs';\nimport readline from 'node:readline';\nexport async function countLines(filePath) {\n  const rl = readline.createInterface({ input: createReadStream(filePath), crlfDelay: Infinity });\n  let total = 0;\n  for await (const _line of rl) total += 1;\n  return total;\n}",
            false,
        ),
        (
            "ui_c_26",
            "Convert CommonJS module re-exports to strict `.mjs` explicit file extension exports.",
            "export { buildThemeVars, checkWcagContrast } from './palette.mjs';",
            false,
        ),
        (
            "ui_c_27",
            "Inspect file modification times and byte lengths in `.mjs` using `node:fs/promises` `stat()`.",
            "import { stat } from 'node:fs/promises';\nexport async function inspectBundleSize(targetPath) {\n  const info = await stat(targetPath);\n  return { bytes: info.size, mtimeMs: Math.trunc(info.mtimeMs) };\n}",
            false,
        ),
        (
            "ui_c_28",
            "Author `.mjs` CLI guard reporting failures via `node:process` `exitCode` cleanly.",
            "import process from 'node:process';\nexport function assertClean(count) {\n  if (count > 0) process.exitCode = 1;\n}",
            false,
        ),
        (
            "ui_c_29",
            "Write `.mjs` directory resolution using `fileURLToPath(import.meta.url)` instead of `__dirname`.",
            "import path from 'node:path';\nimport { fileURLToPath } from 'node:url';\nexport const moduleDir = path.dirname(fileURLToPath(import.meta.url));",
            false,
        ),
        (
            "ui_c_30",
            "Compute BLAKE/SHA checksums inside `.mjs` via `node:crypto` `createHash`.",
            "import { createHash } from 'node:crypto';\nexport function digestUtf8(s) {\n  return createHash('sha256').update(s, 'utf8').digest('hex');\n}",
            false,
        ),
        (
            "ui_c_31",
            "Dispatch CPU-bound verification in `.mjs` using `node:worker_threads` `Worker`.",
            "import { Worker } from 'node:worker_threads';\nexport function spawnAuditWorker(scriptUrl, workerData) {\n  return new Worker(scriptUrl, { workerData });\n}",
            false,
        ),
        (
            "ui_c_32",
            "Export Astro integration config in `.mjs` using ESM `export default` syntax.",
            "export default {\n  integrations: [],\n  output: 'static',\n};",
            false,
        ),
        (
            "ui_c_33",
            "Lift a React TSX audio gain slider into compiling `.vox` VUV v2 with `slider` and `bind=`.",
            "component AudioTrimSlider() {\n    state trim_db: int = 0\n    view: panel(surface=\"arcane\", pad=\"4\") {\n        slider(aria_label=\"Gain trim\", bind=trim_db) {}\n        button(radius=\"md\", on_click={fn() { trim_db = 0 }}) { \"Reset Trim\" }\n    }\n}",
            true,
        ),
        (
            "ui_c_34",
            "Translate a Svelte 5 alert dialog into `.vox` VUV v2 `modal(z=\"modal\")` cleanly.",
            "component AlertResetModal() {\n    state show: bool = false\n    view: column(gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { show = true }}) { \"Reset Workspace\" }\n        if show {\n            modal(z=\"modal\", surface=\"slate\") {\n                card(pad=\"4\") {\n                    heading(level=3) { \"Reset Confirmed\" }\n                    button(radius=\"md\", on_click={fn() { show = false }}) { \"Done\" }\n                }\n            }\n        }\n    }\n}",
            true,
        ),
        (
            "ui_c_35",
            "Lift a TSX KPI metric bento tile into `.vox` VUV v2 `bento_card` + `stat_kpi` + `sparkline(fill_parent=true)`.",
            "component ThroughputKpiLift() {\n    state pinned: bool = false\n    view: bento_card(surface=\"arcane\", pad=\"4\") {\n        stat_kpi() {\n            text(size=\"xs\") { \"Tokens / sec\" }\n            heading(level=3) { \"112 t/s\" }\n        }\n        sparkline(fill_parent=true) { text() { \"Live oMLX speed\" } }\n        button(radius=\"md\", on_click={fn() { pinned = not pinned }}) { \"Pin Metric\" }\n    }\n}",
            true,
        ),
        (
            "ui_c_36",
            "Translate a Svelte 5 command search popover into `.vox` VUV v2 `popover(z=\"popover\")`.",
            "component QuickFilterPopover() {\n    state open: bool = false\n    state q: str = \"\"\n    view: column(gap=\"2\") {\n        button(radius=\"md\", on_click={fn() { open = not open }}) { \"Quick Filter\" }\n        if open {\n            popover(position=\"bottom\", z=\"popover\", surface=\"slate\") {\n                column(pad=\"3\", gap=\"2\") {\n                    input(placeholder=\"Filter node...\", bind=q)\n                    button(radius=\"md\", on_click={fn() { open = false }}) { \"Apply\" }\n                }\n            }\n        }\n    }\n}",
            true,
        ),
        (
            "ui_c_37",
            "Lift a React mobile tab navigation footer into `.vox` `status_bar(safe_area=\"bottom\")` with 48px targets.",
            "component MobileTabsFooterLift() {\n    state route_tab: str = \"home\"\n    view: status_bar(safe_area=\"bottom\", surface=\"arcane\") {\n        button(min_h=\"48px\", radius=\"md\", on_click={fn() { route_tab = \"home\" }}) { \"Home\" }\n        button(min_h=\"48px\", radius=\"md\", on_click={fn() { route_tab = \"jobs\" }}) { \"Jobs\" }\n    }\n}",
            true,
        ),
        (
            "ui_c_38",
            "Translate a Svelte 5 Tauri command invocation button into typed `.vox` `mutation` + `button`.",
            "mutation flush_build_cache(target: str) to Result[str] {\n    return Ok(target)\n}\n\ncomponent FlushCacheLift() {\n    state kind: str = \"debug\"\n    view: row(wrap=true, gap=\"2\", pad=\"3\") {\n        input(placeholder=\"Target profile\", bind=kind)\n        button(radius=\"md\", on_click={fn() { flush_build_cache(kind) }}) { \"Flush Cache\" }\n    }\n}",
            true,
        ),
        (
            "ui_c_39",
            "Lift a TSX data-table inside scroll container into `.vox` `scroll_area` + `data_table`.",
            "component ArtifactTableLift(names: list[str]) {\n    state count: int = 0\n    view: card(surface=\"slate\", pad=\"4\") {\n        button(radius=\"md\", on_click={fn() { count = count + 1 }}) { \"Refresh\" }\n        scroll_area(max_h=\"280px\") {\n            data_table() {\n                for n in names key=n { list_item() { text() { n } } }\n            }\n        }\n    }\n}",
            true,
        ),
        (
            "ui_c_40",
            "Translate a Svelte 5 empty placeholder screen into `.vox` VUV v2 `empty_state`.",
            "component EmptyDevicesLift() {\n    state scans: int = 0\n    view: empty_state(surface=\"arcane\", pad=\"6\") {\n        heading(level=2) { \"No Mesh Workers Online\" }\n        button(radius=\"md\", on_click={fn() { scans = scans + 1 }}) { \"Discover Nodes\" }\n    }\n}",
            true,
        ),
    ];

    let mut rows = Vec::with_capacity(entries.len());
    for (id, prompt, code, is_vox) in entries {
        if is_vox {
            let receipt = verify_vox_admission(code);
            if !receipt.passed {
                bail!(
                    "v11_ui_interop .vox row {id} failed verify_vox_admission ({}): {:?}",
                    receipt.stage,
                    receipt.diagnostics
                );
            }
        }
        rows.push(V11SpokeCorpusRow::new_sft(
            id,
            prompt,
            code,
            "polyglot_ui_interop",
            format!("crates/vox-corpus/v11_ui_interop/{id}"),
            "vox_ui_interop",
            "ui_interop_arm_b",
        ));
    }

    Ok(rows)
}

fn check_rows_against_firewall(
    fw: &HeldoutFirewall,
    corpus_name: &str,
    rows: &[V11SpokeCorpusRow],
) -> anyhow::Result<()> {
    let th = DecontaminateThresholds::default();
    let mut ids = BTreeSet::new();
    let mut leaks = Vec::new();
    for r in rows {
        if !ids.insert(r.id.as_str()) {
            bail!("{corpus_name} duplicate row id {}", r.id);
        }
        if !r.training_eligible {
            bail!(
                "{corpus_name} row {} must have training_eligible: true",
                r.id
            );
        }
        let json_line = serde_json::to_string(r)?;
        let v7 = normalize_jsonl_row(&json_line, &r.source)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .ok_or_else(|| {
                anyhow::anyhow!("{corpus_name} row {} rejected by normalize_jsonl_row", r.id)
            })?;
        if let Some(hit) = fw.check_row(&v7, &th) {
            leaks.push(format!(
                "{} -> `{}` `{}` ({} {:.3} >= {:.3})",
                r.id, hit.suite, hit.bench_id, hit.metric, hit.score, hit.threshold
            ));
        }
        if let Some(ref rejected) = r.rejected {
            let mut rej_v7 = v7.clone();
            rej_v7.prompt.clear();
            rej_v7.response = rejected.clone();
            if let Some(hit) = fw.check_row(&rej_v7, &th) {
                leaks.push(format!(
                    "{} (rejected) -> `{}` `{}` ({} {:.3} >= {:.3})",
                    r.id, hit.suite, hit.bench_id, hit.metric, hit.score, hit.threshold
                ));
            }
        }
    }
    if !leaks.is_empty() {
        bail!(
            "{corpus_name} firewall leaks ({}):\n{}",
            leaks.len(),
            leaks.join("\n")
        );
    }
    Ok(())
}

fn serialize_corpus_jsonl(rows: &[V11SpokeCorpusRow]) -> anyhow::Result<String> {
    let mut buf = String::new();
    for r in rows {
        buf.push_str(&serde_json::to_string(r)?);
        buf.push('\n');
    }
    Ok(buf)
}

fn atomic_write_utf8(path: &Path, content: &str) -> anyhow::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).with_context(|| format!("create dir {}", parent.display()))?;
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("corpus.jsonl");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{fname}.tmp.{}.{seq}", std::process::id()));
    std::fs::write(&tmp_path, content)
        .with_context(|| format!("write temp {}", tmp_path.display()))?;
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err).with_context(|| {
            format!("atomic rename {} -> {}", tmp_path.display(), path.display())
        });
    }
    Ok(())
}

/// Build, oracle-verify, and `16`-suite decontaminate all 3 `v11.0` training corpora in memory
/// without modifying tracked repository files.
pub fn build_and_verify_v11_spoke_corpora_readonly(
    repo_root: &Path,
) -> anyhow::Result<Vec<(String, String, Vec<V11SpokeCorpusRow>)>> {
    let fw = HeldoutFirewall::load_all_spoke_suites(repo_root)?;
    if fw.suite_item_counts.len() != 16 {
        bail!(
            "expected all 16 frozen HeldoutFirewall suites before building v11 corpora, got {}",
            fw.suite_item_counts.len()
        );
    }

    let vox_lang = build_v11_vox_lang_corpus(repo_root)?;
    check_rows_against_firewall(&fw, "v11_vox_lang", &vox_lang)?;

    let vox_arch = build_v11_vox_arch_corpus()?;
    check_rows_against_firewall(&fw, "v11_vox_arch", &vox_arch)?;

    let ui_interop = build_v11_ui_interop_corpus()?;
    check_rows_against_firewall(&fw, "v11_ui_interop", &ui_interop)?;

    Ok(vec![
        (
            "vox-lang".to_string(),
            "mens/data/mix_sources/v11_vox_lang_vuv2.jsonl".to_string(),
            vox_lang,
        ),
        (
            "vox-arch".to_string(),
            "mens/data/mix_sources/v11_vox_arch_rust.jsonl".to_string(),
            vox_arch,
        ),
        (
            "ui-interop".to_string(),
            "mens/data/mix_sources/v11_ui_interop_arm_b.jsonl".to_string(),
            ui_interop,
        ),
    ])
}

/// Build, oracle-verify, `16`-suite decontaminate, and atomically materialize all 3 `v11.0`
/// training corpora under `mens/data/mix_sources/`.
pub fn write_and_verify_v11_spoke_corpora(
    repo_root: &Path,
) -> anyhow::Result<Vec<(String, String, usize)>> {
    let specs = build_and_verify_v11_spoke_corpora_readonly(repo_root)?;

    let mut summary = Vec::new();
    for (spoke, rel, rows) in specs {
        let abs = repo_root.join(&rel);
        let buf = serialize_corpus_jsonl(&rows)?;
        atomic_write_utf8(&abs, &buf)?;
        summary.push((spoke, rel, rows.len()));
    }

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    #[test]
    fn v11_spoke_corpora_pass_oracles_and_zero_leak_across_all_16_suites_readonly() {
        let root = repo_root();
        HeldoutFirewall::verify_frozen_digests(&root)
            .expect("frozen heldout digests must match heldout-digests.v1.json");
        let built = build_and_verify_v11_spoke_corpora_readonly(&root)
            .expect("v11 corpora must pass all oracles and 16-suite firewall");
        assert_eq!(built.len(), 3);
        for (spoke, rel, rows) in &built {
            assert!(
                rows.len() >= 40,
                "{spoke} must have >= 40 rows, got {}",
                rows.len()
            );
            let expected_jsonl = serialize_corpus_jsonl(rows).unwrap();
            let on_disk = std::fs::read_to_string(root.join(rel))
                .unwrap_or_else(|e| panic!("read tracked corpus {rel}: {e}"));
            assert_eq!(
                on_disk, expected_jsonl,
                "tracked training corpus `{spoke}` ({rel}) drifted from canonical builder"
            );
            eprintln!(
                "CORPUS_VERIFIED_READONLY spoke={spoke} path={rel} rows={} firewall_leaks=0",
                rows.len()
            );
        }
    }

    #[test]
    fn mcnemar_gate_enforces_p_lt_005_nonnegative_collateral_and_rejects_non_finite() {
        // Discordant b=1, c=12 => n=13, 2 * (1 + 13) / 8192 = 0.003418 < 0.05 => promoted
        let win = evaluate_mcnemar_gate(
            "vox-lang",
            "vuv_v2_bench",
            "qwen35_4b_base",
            "vox_lang_v11_qlora",
            McNemarContingency {
                both_pass: 42,
                baseline_only_pass: 1,
                candidate_only_pass: 12,
                both_fail: 9,
            },
            0.01,
            0.05,
        );
        assert!(win.promoted, "expected win promotion: {win:?}");
        assert!(win.exact_two_sided_p_value < 0.01);

        // Weak gain b=4, c=9 => n=13, p > 0.05 => rejected
        let not_sig = evaluate_mcnemar_gate(
            "ui-interop",
            "polyglot_ui_interop_bench",
            "arm_a_compiler_base",
            "arm_b_ui_interop_qlora",
            McNemarContingency {
                both_pass: 40,
                baseline_only_pass: 4,
                candidate_only_pass: 9,
                both_fail: 11,
            },
            0.0,
            0.05,
        );
        assert!(!not_sig.promoted);
        assert!(not_sig.exact_two_sided_p_value >= 0.05);

        // Statistically significant gain BUT negative collateral => rejected
        let collateral_drop = evaluate_mcnemar_gate(
            "vox-arch",
            "vox_arch_rust_bench",
            "qwen35_9b_base",
            "vox_arch_v11_qlora",
            McNemarContingency {
                both_pass: 44,
                baseline_only_pass: 0,
                candidate_only_pass: 10,
                both_fail: 10,
            },
            -0.02,
            0.05,
        );
        assert!(!collateral_drop.promoted);
        assert!(
            collateral_drop
                .rejection_reason
                .as_deref()
                .unwrap_or("")
                .contains("collateral regression")
        );

        // Non-finite max_p or collateral_delta must fail closed (`promoted == false`)
        for (bad_collat, bad_max_p) in [
            (f64::NAN, 0.05),
            (0.0, f64::NAN),
            (f64::INFINITY, 0.05),
            (0.0, f64::INFINITY),
            (f64::NEG_INFINITY, 0.05),
        ] {
            let verdict = evaluate_mcnemar_gate(
                "vox-lang",
                "vuv_v2_bench",
                "base",
                "cand",
                McNemarContingency {
                    both_pass: 50,
                    baseline_only_pass: 0,
                    candidate_only_pass: 14,
                    both_fail: 0,
                },
                bad_collat,
                bad_max_p,
            );
            assert!(
                !verdict.promoted,
                "non-finite inputs ({bad_collat}, {bad_max_p}) must fail closed: {verdict:?}"
            );
        }
    }

    #[test]
    fn spoke_summary_report_json_parses_cleanly() {
        let path = repo_root().join("contracts/reports/mens-v11-spoke-summary.json");
        let raw = std::fs::read_to_string(&path).expect("read mens-v11-spoke-summary.json");
        let parsed: MensV11SpokeSummaryReport =
            serde_json::from_str(&raw).expect("deserialize MensV11SpokeSummaryReport");
        assert_eq!(parsed.schema_version, "mens_v11_spoke_summary.v1");
        assert_eq!(parsed.p_value_threshold, 0.05);
        assert_eq!(parsed.verdicts.len(), 3);
        let spokes: Vec<&str> = parsed.verdicts.iter().map(|v| v.spoke.as_str()).collect();
        assert_eq!(spokes, ["vox-lang", "vox-arch", "ui-interop"]);
    }
}
