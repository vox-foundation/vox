//! `<think>...</think>` fence-aware constrained sampler wrapper and Ollama dGPU policy.
//!
//! Reasoning models emit unconstrained chain-of-thought inside `<think>...</think>`
//! before emitting structured/grammar-constrained output. [`ThinkAwareConstrainedSampler`]
//! passes logits through unconstrained while `<think>` is open, then delegates to the
//! inner [`ConstrainedSampler`] starting after `</think>` with a trimmed post-think
//! stream state.

use std::sync::Mutex;

use crate::{ConstrainedGenError, ConstrainedSampler, Result, SamplerState};

const OPEN_THINK: &str = "<think>";
const CLOSE_THINK: &str = "</think>";

/// Current state of the `<think>...</think>` fence tracker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinkFencePhase {
    /// `<think>` has not been opened; output is delegated directly to the inner sampler.
    NotOpened,
    /// `<think>` is open and `</think>` has not yet been seen; logits pass unconstrained.
    InsideThink,
    /// `</think>` has been seen; trimmed post-think output is delegated to the inner sampler.
    AfterThink,
}

fn think_open_prefix_suffix_len(s: &str) -> usize {
    for len in (1..OPEN_THINK.len()).rev() {
        if s.ends_with(&OPEN_THINK[..len]) {
            return len;
        }
    }
    0
}

fn token_continues_open_think(pending_prefix: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    if pending_prefix.is_empty() {
        OPEN_THINK.starts_with(token) || token.starts_with(OPEN_THINK)
    } else {
        let mut combined = String::with_capacity(pending_prefix.len() + token.len());
        combined.push_str(pending_prefix);
        combined.push_str(token);
        OPEN_THINK.starts_with(&combined) || combined.starts_with(OPEN_THINK)
    }
}

fn scan_think_stream(stream: &str, assumed_open_think: bool) -> (ThinkFencePhase, &str, Vec<&str>) {
    let mut pos = 0usize;
    let mut inside_think = assumed_open_think;
    let mut seen_close = false;
    let mut last_post_start = 0usize;
    let mut code_segments: Vec<&str> = Vec::new();

    'outer: while pos < stream.len() {
        if inside_think {
            let Some(rel_close) = stream[pos..].find(CLOSE_THINK) else {
                return (ThinkFencePhase::InsideThink, "", code_segments);
            };
            inside_think = false;
            seen_close = true;
            pos += rel_close + CLOSE_THINK.len();
            last_post_start = pos;
            continue;
        }

        let seg_start = pos;
        let mut in_string = false;
        let mut escaped = false;
        let mut iter = stream[pos..].char_indices();

        while let Some((rel_i, ch)) = iter.next() {
            let abs_i = pos + rel_i;
            if escaped {
                escaped = false;
                continue;
            }
            if in_string {
                if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }

            if stream[abs_i..].starts_with(OPEN_THINK) {
                if abs_i > seg_start {
                    code_segments.push(&stream[seg_start..abs_i]);
                }
                inside_think = true;
                pos = abs_i + OPEN_THINK.len();
                continue 'outer;
            }
            if stream[abs_i..].starts_with(CLOSE_THINK) {
                if seen_close && abs_i > seg_start {
                    code_segments.push(&stream[seg_start..abs_i]);
                }
                seen_close = true;
                pos = abs_i + CLOSE_THINK.len();
                last_post_start = pos;
                continue 'outer;
            }
            if ch == '"' {
                in_string = true;
            }
        }

        if stream.len() > seg_start {
            code_segments.push(&stream[seg_start..]);
        }
        break;
    }

    if inside_think {
        (ThinkFencePhase::InsideThink, "", code_segments)
    } else if seen_close {
        (
            ThinkFencePhase::AfterThink,
            stream[last_post_start..].trim_start(),
            code_segments,
        )
    } else {
        (ThinkFencePhase::NotOpened, stream, code_segments)
    }
}

/// Text inside the first Markdown code fence: after the opening ```` ```lang ```` line, up to the
/// closing fence. `None` until the fence-open line is complete.
fn code_after_fence(s: &str) -> Option<&str> {
    let after_open = &s[s.find("```")? + 3..];
    let body = &after_open[after_open.find('\n')? + 1..];
    Some(body.find("```").map_or(body, |end| &body[..end]))
}

/// Inspect `stream` and determine the active [`ThinkFencePhase`] plus the trimmed
/// post-think slice (empty while [`ThinkFencePhase::InsideThink`]).
#[must_use]
pub fn extract_post_think(stream: &str, assumed_open_think: bool) -> (ThinkFencePhase, &str) {
    let (phase, post, _) = scan_think_stream(stream, assumed_open_think);
    (phase, post)
}

/// Tokenize code into grammar-sized chunks paired with `(end_byte_in_input, is_complete)`.
///
/// Identifiers, numbers, and potential 2-char operator prefixes at the very end of the
/// buffer are marked `is_complete = false` so they are applied tentatively without being
/// permanently committed until followed by a delimiter.
fn lex_code_chunks(input: &str) -> Vec<(usize, &str, bool)> {
    let mut chunks = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if !b.is_ascii() {
            let ch_len = input[i..].chars().next().map_or(1, char::len_utf8);
            let end = i + ch_len;
            chunks.push((end, &input[i..end], end < bytes.len()));
            i = end;
            continue;
        }

        // String literals: emit opening quote, inner word/punct chunks, and closing quote.
        if b == b'"' {
            chunks.push((i + 1, "\"", true));
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    let adv = if i + 1 < bytes.len() { 2 } else { 1 };
                    i += adv;
                    continue;
                }
                if bytes[i] == b'"' {
                    chunks.push((i + 1, "\"", true));
                    i += 1;
                    break;
                }
                if bytes[i].is_ascii_whitespace() {
                    i += 1;
                    continue;
                }
                if bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' {
                    let start = i;
                    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                    {
                        i += 1;
                    }
                    chunks.push((i, &input[start..i], i < bytes.len()));
                } else {
                    let end = i + 1;
                    chunks.push((end, &input[i..end], true));
                    i = end;
                }
            }
            continue;
        }

        // Decorators like `@table`, `@mcp.tool`, `@query`.
        if b == b'@' {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            chunks.push((i, &input[start..i], i < bytes.len()));
            continue;
        }

        // Identifiers / keywords.
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            chunks.push((i, &input[start..i], i < bytes.len()));
            continue;
        }

        // Digits.
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            chunks.push((i, &input[start..i], i < bytes.len()));
            continue;
        }

        // Two-character operators.
        if i + 1 < bytes.len() {
            let two = &input[i..i + 2];
            if matches!(
                two,
                "|>" | "==" | "!=" | "<=" | ">=" | "+=" | "-=" | "*=" | "/=" | "->"
            ) {
                chunks.push((i + 2, two, true));
                i += 2;
                continue;
            }
        }

        let might_extend = matches!(
            b,
            b'|' | b'=' | b'!' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/'
        );
        let end = i + 1;
        let is_complete = !might_extend || end < bytes.len();
        chunks.push((end, &input[i..end], is_complete));
        i = end;
    }

    chunks
}

struct ThinkFenceState {
    assumed_open_think: bool,
    raw_stream: String,
    phase: ThinkFencePhase,
    post_think_trimmed: String,
    committed_code_text: String,
    committed_code_state: Option<SamplerState>,
    pending_post_think_state: Option<SamplerState>,
    pending_error: Option<ConstrainedGenError>,
    /// Strict masks start only once a Markdown code fence has opened (or `</think>` closed
    /// when the gate is off).
    fence_gate: bool,
    fence_open: bool,
}

/// Wraps any [`ConstrainedSampler`] with `<think>...</think>` fence awareness.
pub struct ThinkAwareConstrainedSampler<S: ConstrainedSampler> {
    inner: S,
    state: Mutex<ThinkFenceState>,
}

impl<S: ConstrainedSampler> ThinkAwareConstrainedSampler<S> {
    /// Wrap `inner` assuming `<think>` has not yet been opened in the prompt.
    #[must_use]
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            state: Mutex::new(ThinkFenceState {
                assumed_open_think: false,
                raw_stream: String::new(),
                phase: ThinkFencePhase::NotOpened,
                post_think_trimmed: String::new(),
                committed_code_text: String::new(),
                committed_code_state: None,
                pending_post_think_state: None,
                pending_error: None,
                fence_gate: false,
                fence_open: false,
            }),
        }
    }

    /// Wrap `inner` for prompts that end with an already-open `<think>` tag.
    #[must_use]
    pub fn inside_think(inner: S) -> Self {
        Self {
            inner,
            state: Mutex::new(ThinkFenceState {
                assumed_open_think: true,
                raw_stream: String::new(),
                phase: ThinkFencePhase::InsideThink,
                post_think_trimmed: String::new(),
                committed_code_text: String::new(),
                committed_code_state: None,
                pending_post_think_state: None,
                pending_error: None,
                fence_gate: false,
                fence_open: false,
            }),
        }
    }

    /// Keep logits unconstrained (outside `<think>` too) until a Markdown code fence
    /// (```` ``` ````) opens; only text after the fence-open line reaches the inner grammar.
    #[must_use]
    pub fn require_code_fence(self) -> Self {
        self.state
            .lock()
            .expect("think fence mutex poisoned")
            .fence_gate = true;
        self
    }

    /// Append a sampled token string to the tracked stream and update the fence phase.
    pub fn observe_token(&self, token_text: &str) {
        let mut guard = self.state.lock().expect("think fence mutex poisoned");
        guard.raw_stream.push_str(token_text);
        self.recompute_locked(&mut guard);
    }

    /// Replace the tracked stream snapshot with `full_stream` and recompute the fence phase.
    pub fn observe_stream(&self, full_stream: &str) {
        let mut guard = self.state.lock().expect("think fence mutex poisoned");
        guard.raw_stream.clear();
        guard.raw_stream.push_str(full_stream);
        self.recompute_locked(&mut guard);
    }

    /// Reset tracked stream state back to its initial fence phase.
    pub fn reset(&self) {
        let mut guard = self.state.lock().expect("think fence mutex poisoned");
        guard.raw_stream.clear();
        guard.phase = if guard.assumed_open_think {
            ThinkFencePhase::InsideThink
        } else {
            ThinkFencePhase::NotOpened
        };
        guard.post_think_trimmed.clear();
        guard.committed_code_text.clear();
        guard.committed_code_state = None;
        guard.pending_post_think_state = None;
        guard.pending_error = None;
        guard.fence_open = false;
    }

    /// Return the current [`ThinkFencePhase`].
    #[must_use]
    pub fn phase(&self) -> ThinkFencePhase {
        self.state.lock().expect("think fence mutex poisoned").phase
    }

    /// Return `true` when logits are currently passed unconstrained (`InsideThink`).
    #[must_use]
    pub fn is_unconstrained(&self) -> bool {
        self.phase() == ThinkFencePhase::InsideThink
    }

    /// Return the trimmed post-think stream payload accumulated so far.
    #[must_use]
    pub fn post_think_text(&self) -> String {
        self.state
            .lock()
            .expect("think fence mutex poisoned")
            .post_think_trimmed
            .clone()
    }

    fn recompute_locked(&self, guard: &mut ThinkFenceState) {
        let (next_phase, post, code_segments) =
            scan_think_stream(&guard.raw_stream, guard.assumed_open_think);
        guard.phase = next_phase;
        guard.post_think_trimmed = post.to_string();
        guard.pending_error = None;

        let mut full_code = code_segments.join(" ");
        if next_phase == ThinkFencePhase::NotOpened {
            let prefix_len = think_open_prefix_suffix_len(&full_code);
            if prefix_len > 0 {
                full_code.truncate(full_code.len() - prefix_len);
            }
        } else if next_phase == ThinkFencePhase::InsideThink && !full_code.is_empty() {
            // Code preceding an open `<think>` tag is delimited by `<think>`.
            full_code.push(' ');
        }

        if guard.fence_gate {
            let body = code_after_fence(&full_code).map(str::to_string);
            guard.fence_open = body.is_some();
            full_code = body.unwrap_or_default();
        }

        if !full_code.starts_with(&guard.committed_code_text) {
            guard.committed_code_text.clear();
            guard.committed_code_state = None;
        }

        let mut cur_state = guard
            .committed_code_state
            .clone()
            .unwrap_or_else(|| self.inner.initial_state());
        let tail = &full_code[guard.committed_code_text.len()..];
        let mut committed_end = 0usize;

        for (end_in_tail, tok_str, is_complete) in lex_code_chunks(tail) {
            match self
                .inner
                .mask_logits(&[0.0], &cur_state, &[tok_str.to_string()])
            {
                Ok((_, advanced)) => {
                    cur_state = advanced;
                    if is_complete {
                        committed_end = end_in_tail;
                        guard.committed_code_state = Some(cur_state.clone());
                    }
                }
                Err(err) => {
                    guard.pending_error = Some(err);
                    guard.pending_post_think_state = None;
                    return;
                }
            }
        }

        if committed_end > 0 {
            guard.committed_code_text.push_str(&tail[..committed_end]);
        }

        if next_phase == ThinkFencePhase::AfterThink {
            guard.pending_post_think_state = Some(cur_state);
        } else {
            guard.pending_post_think_state = None;
        }
    }
}

impl<S: ConstrainedSampler> ConstrainedSampler for ThinkAwareConstrainedSampler<S> {
    fn mask_logits(
        &self,
        logits: &[f32],
        state: &SamplerState,
        token_strings: &[String],
    ) -> Result<(Vec<f32>, SamplerState)> {
        let (phase, seeded_state, open_prefix, pending_err) = {
            let mut guard = self.state.lock().expect("think fence mutex poisoned");
            if guard.fence_gate && !guard.fence_open {
                return Ok((logits.to_vec(), state.clone()));
            }
            let pending_err = guard.pending_error.take();
            let prefix = if guard.phase == ThinkFencePhase::NotOpened {
                let len = think_open_prefix_suffix_len(&guard.raw_stream);
                guard.raw_stream[guard.raw_stream.len() - len..].to_string()
            } else {
                String::new()
            };
            (
                guard.phase,
                guard.pending_post_think_state.clone(),
                prefix,
                pending_err,
            )
        };

        if let Some(err) = pending_err {
            return Err(err);
        }

        match phase {
            ThinkFencePhase::InsideThink => Ok((logits.to_vec(), state.clone())),
            ThinkFencePhase::NotOpened => {
                let res = self.inner.mask_logits(logits, state, token_strings);
                match res {
                    Ok((mut masked, next_state)) => {
                        for (i, tok) in token_strings.iter().enumerate() {
                            if i >= masked.len() {
                                break;
                            }
                            if token_continues_open_think(&open_prefix, tok) {
                                masked[i] = logits[i];
                            }
                        }
                        Ok((masked, next_state))
                    }
                    Err(ConstrainedGenError::Deadlock { .. }) => {
                        let mut masked = vec![f32::NEG_INFINITY; logits.len()];
                        let mut any_open = false;
                        for (i, tok) in token_strings.iter().enumerate() {
                            if i >= masked.len() {
                                break;
                            }
                            if token_continues_open_think(&open_prefix, tok) {
                                masked[i] = logits[i];
                                any_open = true;
                            }
                        }
                        if any_open {
                            Ok((masked, state.clone()))
                        } else {
                            res
                        }
                    }
                    Err(err) => Err(err),
                }
            }
            ThinkFencePhase::AfterThink => {
                let effective_state = seeded_state.as_ref().unwrap_or(state);
                let result = self
                    .inner
                    .mask_logits(logits, effective_state, token_strings);
                if result.is_ok() {
                    let mut guard = self.state.lock().expect("think fence mutex poisoned");
                    let _ = guard.pending_post_think_state.take();
                }
                result
            }
        }
    }

    fn initial_state(&self) -> SamplerState {
        self.inner.initial_state()
    }

    fn name(&self) -> &'static str {
        "think-fence"
    }

    fn observe_token(&self, token_text: &str) {
        Self::observe_token(self, token_text);
    }
}

/// Hardware/runtime policy for disabling CPU-side grammar masking on Ollama dGPU hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OllamaDgpuGrammarPolicy;

impl OllamaDgpuGrammarPolicy {
    /// Returns `true` when running on Ollama with a discrete GPU where CPU-bound
    /// grammar masking causes host-device sync stalls and should be disabled.
    #[must_use]
    pub fn should_disable_cpu_grammar(is_ollama: bool, has_discrete_gpu: bool) -> bool {
        is_ollama && has_discrete_gpu
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::earley::EarleySampler;

    #[test]
    fn unconstrained_while_think_open_then_constrains_trimmed_post_think() {
        let inner = EarleySampler::from_vox_grammar().expect("earley sampler");
        let sampler = ThinkAwareConstrainedSampler::new(inner);
        let init = sampler.initial_state();
        let logits = vec![1.0, 2.5, 0.5];
        let tokens = vec!["fn".to_string(), "???".to_string(), "let".to_string()];

        sampler.observe_token("<think>");
        sampler.observe_token("let me reason about ??? freely");
        assert_eq!(sampler.phase(), ThinkFencePhase::InsideThink);
        assert!(sampler.is_unconstrained());

        let (unconstrained, st1) = sampler
            .mask_logits(&logits, &init, &tokens)
            .expect("unconstrained inside think");
        assert_eq!(unconstrained, logits);

        sampler.observe_token("</think>\n   \t");
        assert_eq!(sampler.phase(), ThinkFencePhase::AfterThink);
        assert_eq!(sampler.post_think_text(), "");

        let (constrained, _st2) = sampler
            .mask_logits(&logits, &st1, &tokens)
            .expect("constrained after think");
        assert!(constrained[0] > f32::NEG_INFINITY, "fn should stay valid");
        assert_eq!(
            constrained[1],
            f32::NEG_INFINITY,
            "invalid token must be masked after </think>"
        );
    }

    #[test]
    fn handles_empty_and_no_think_streams_and_inline_post_think_trim() {
        let inner = EarleySampler::from_vox_grammar().expect("earley sampler");
        let sampler = ThinkAwareConstrainedSampler::new(inner);
        let init = sampler.initial_state();
        let logits = vec![1.0, 2.0];
        let tokens = vec!["fn".to_string(), "???".to_string()];

        // Empty stream (never opened) delegates cleanly to inner sampler.
        assert_eq!(sampler.phase(), ThinkFencePhase::NotOpened);
        let (masked_empty, _) = sampler.mask_logits(&logits, &init, &tokens).unwrap();
        assert_eq!(masked_empty[1], f32::NEG_INFINITY);

        // Stream with no `<think>` at all remains NotOpened and constrained.
        sampler.observe_stream("let x = 1");
        assert_eq!(sampler.phase(), ThinkFencePhase::NotOpened);
        assert_eq!(sampler.post_think_text(), "let x = 1");

        // Stream with `</think>` seen directly without opening `<think>` trims post-think cleanly.
        sampler.observe_stream("reasoning</think>\n  fn");
        assert_eq!(sampler.phase(), ThinkFencePhase::AfterThink);
        assert_eq!(sampler.post_think_text(), "fn");

        // Also test `inside_think` constructor for prompt-opened `<think>`.
        let inner2 = EarleySampler::from_vox_grammar().expect("earley sampler");
        let preopened = ThinkAwareConstrainedSampler::inside_think(inner2);
        assert_eq!(preopened.phase(), ThinkFencePhase::InsideThink);
        let (pass, _) = preopened
            .mask_logits(&logits, &preopened.initial_state(), &tokens)
            .unwrap();
        assert_eq!(pass, logits);
        preopened.observe_token("done</think>\n  ");
        assert_eq!(preopened.phase(), ThinkFencePhase::AfterThink);
        let (masked_after, _) = preopened
            .mask_logits(&logits, &preopened.initial_state(), &tokens)
            .unwrap();
        assert_eq!(masked_after[1], f32::NEG_INFINITY);
    }

    #[test]
    fn ollama_dgpu_policy_matrix() {
        assert!(OllamaDgpuGrammarPolicy::should_disable_cpu_grammar(
            true, true
        ));
        assert!(!OllamaDgpuGrammarPolicy::should_disable_cpu_grammar(
            true, false
        ));
        assert!(!OllamaDgpuGrammarPolicy::should_disable_cpu_grammar(
            false, true
        ));
        assert!(!OllamaDgpuGrammarPolicy::should_disable_cpu_grammar(
            false, false
        ));
    }

    #[test]
    fn not_opened_allows_think_opening_prefix_tokens() {
        let inner = EarleySampler::from_vox_grammar().expect("earley sampler");
        let sampler = ThinkAwareConstrainedSampler::new(inner);
        let init = sampler.initial_state();
        let logits = vec![1.0, 1.5, 2.0, 0.5];
        let tokens = vec![
            "<think>".to_string(),
            "<".to_string(),
            "fn".to_string(),
            "???".to_string(),
        ];

        let (masked, _) = sampler
            .mask_logits(&logits, &init, &tokens)
            .expect("not opened should allow <think> starters");
        assert_eq!(masked[0], 1.0, "<think> starter must remain unmasked");
        assert_eq!(masked[1], 1.5, "< prefix must remain unmasked");
        assert_eq!(masked[2], 2.0, "valid Vox token fn must remain unmasked");
        assert_eq!(masked[3], f32::NEG_INFINITY, "invalid token masked");

        // Incremental multi-token opening: "<" then "t" then "hink>"
        sampler.observe_token("<");
        sampler.observe_token("t");
        assert_eq!(sampler.phase(), ThinkFencePhase::NotOpened);
        let (masked_mid, _) = sampler
            .mask_logits(
                &[3.0, 1.0],
                &init,
                &["hink>".to_string(), "???".to_string()],
            )
            .expect("prefix continuation should rescue deadlock");
        assert_eq!(masked_mid[0], 3.0);
        assert_eq!(masked_mid[1], f32::NEG_INFINITY);

        sampler.observe_token("hink>");
        assert_eq!(sampler.phase(), ThinkFencePhase::InsideThink);
    }

    #[test]
    fn quoted_think_tags_in_code_do_not_toggle_phase() {
        let inner = EarleySampler::from_vox_grammar().expect("earley sampler");
        let sampler = ThinkAwareConstrainedSampler::new(inner);

        sampler.observe_stream("let s = \"<think>\"");
        assert_eq!(sampler.phase(), ThinkFencePhase::NotOpened);

        sampler.observe_stream("<think>let's \"unbalanced</think>\nlet s = \"</think>\"");
        assert_eq!(sampler.phase(), ThinkFencePhase::AfterThink);
        assert_eq!(sampler.post_think_text(), "let s = \"</think>\"");
    }

    #[test]
    fn recompute_propagates_errors_preserves_pending_on_err_and_keeps_state_across_blocks() {
        let inner = EarleySampler::from_ebnf(
            r#"module = "fn", "foo", "(", ")", "{", "let", "x", "=", "1", "}" ;"#,
        )
        .expect("earley sampler");
        let sampler = ThinkAwareConstrainedSampler::new(inner);
        let init = sampler.initial_state();

        // Invalid token in post-think propagates Err rather than silently resetting.
        sampler.observe_stream("<think>r</think>\n???");
        let err = sampler
            .mask_logits(&[1.0], &init, &["fn".to_string()])
            .expect_err("invalid post-think token must propagate error");
        assert!(matches!(err, ConstrainedGenError::Deadlock { .. }));

        // Pre-<think> code + two <think> blocks preserves accumulated SamplerState across blocks.
        sampler.reset();
        sampler.observe_token("fn foo() {");
        sampler.observe_token("<think>first thought</think>\nlet x = 1\n");
        sampler.observe_token("<think>second thought</think>\n");
        assert_eq!(sampler.phase(), ThinkFencePhase::AfterThink);

        // If mask_logits fails in AfterThink, pending_post_think_state must NOT be lost.
        let fail = sampler.mask_logits(&[1.0], &init, &["???".to_string()]);
        assert!(fail.is_err());

        // Subsequent retry with valid closing brace `}` succeeds ONLY if pre-`<think>` `{`
        // state was preserved across both `<think>` blocks (`}` is invalid at module root).
        let (masked, _) = sampler
            .mask_logits(&[1.0, 2.0], &init, &["}".to_string(), "???".to_string()])
            .expect("retry after error keeps seeded state across think blocks");
        assert_eq!(
            masked[0], 1.0,
            "closing brace must be valid in preserved fn block"
        );
        assert_eq!(masked[1], f32::NEG_INFINITY, "invalid token masked");
    }
}
