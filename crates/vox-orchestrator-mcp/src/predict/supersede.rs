//! Newest-request-wins registry. Plan 05 gives it behaviour; it exists here so the engine's
//! dependency signature does not change.

/// Process-wide record of the latest request per session and kind (empty until plan 05).
#[derive(Debug, Default)]
pub struct SupersedeRegistry;

impl SupersedeRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

/// Handle a request holds to learn whether a newer one replaced it (empty until plan 05).
#[derive(Debug, Default)]
pub struct SupersedeToken;
