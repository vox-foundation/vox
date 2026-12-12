//! Served-model identity check. Behaviour arrives in the next task of plan 04; the engine
//! already carries the cache so its signature does not change.

/// Empty until the model-check task.
#[derive(Debug, Default)]
pub struct ModelCheckCache;

impl ModelCheckCache {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}
