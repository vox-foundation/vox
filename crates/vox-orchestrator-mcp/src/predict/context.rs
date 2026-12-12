//! The text a prediction may carry out of the process: the scrubbed last assistant turn.

/// The only conversation text a prediction request is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredictContext {
    /// The last assistant turn, already scrubbed.
    pub last_turn: String,
    /// Id of the stored turn it came from.
    pub turn_id: String,
    /// How many spans redaction masked in it.
    pub redactions: usize,
}
