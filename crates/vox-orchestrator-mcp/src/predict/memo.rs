//! Per-turn memo of finished predictions. Behaviour arrives in the next task of plan 04; the
//! engine already carries it so its signature does not change.

/// Empty until the memo task.
#[derive(Debug, Default)]
pub struct Memo;

impl Memo {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}
