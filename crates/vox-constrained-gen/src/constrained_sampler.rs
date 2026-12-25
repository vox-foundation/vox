use crate::error::Result;
use crate::sampler_state::SamplerState;

/// A grammar-constrained logit masker.
///
/// Implementors examine the current sampler state and mask out logits for tokens
/// that would violate the grammar, returning updated logits and a new state.
pub trait ConstrainedSampler: Send + Sync {
    /// Mask `logits` so that only grammar-valid continuations remain.
    ///
    /// Returns `(masked_logits, new_state)` on success.  
    /// `masked_logits[i] = f32::NEG_INFINITY` for every token `i` that would
    /// produce an invalid parse prefix.
    fn mask_logits(
        &self,
        logits: &[f32],
        state: &SamplerState,
        token_strings: &[String],
    ) -> Result<(Vec<f32>, SamplerState)>;

    /// Reset to the initial state for a new generation.
    fn initial_state(&self) -> SamplerState;

    /// Human-readable name for logging.
    fn name(&self) -> &'static str;

    /// Feed back the text of the token the decode loop just sampled. Fence-aware wrappers
    /// use it to track `<think>` / code-fence state; the default ignores it.
    fn observe_token(&self, _token_text: &str) {}
}

impl<T: ConstrainedSampler + ?Sized> ConstrainedSampler for Box<T> {
    fn mask_logits(
        &self,
        logits: &[f32],
        state: &SamplerState,
        token_strings: &[String],
    ) -> Result<(Vec<f32>, SamplerState)> {
        (**self).mask_logits(logits, state, token_strings)
    }
    fn initial_state(&self) -> SamplerState {
        (**self).initial_state()
    }
    fn name(&self) -> &'static str {
        (**self).name()
    }
    fn observe_token(&self, token_text: &str) {
        (**self).observe_token(token_text);
    }
}
