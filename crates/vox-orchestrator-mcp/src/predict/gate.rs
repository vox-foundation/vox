//! The offline-result gate (664-07, PRED-06): a kind is served only when a recorded offline
//! result for the pinned base model is fresh against what this build embeds. The decision is
//! `vox_populi::mens::predict_offline::kind_enabled`; this file maps its refusals onto the
//! engine's three and wires the embedded inputs. Every doubt is a refusal.

use vox_populi::mens::predict_base::PREDICT_BASE_PIN;
use vox_populi::mens::predict_offline::{
    self as offline, EmbeddedInputs, GateRefusal as Offline, OfflineFile,
};

use super::PredictKind;
use super::refusal::GateRefusal;

/// Engine refusal for an offline refusal: no result, or a result that is not about this model
/// and kind, is `NoOfflineResult`; a result that cannot be read or does not add up is
/// `Unreadable`; a result recorded against other inputs is `Stale`.
#[must_use]
pub fn engine_refusal(r: Offline) -> GateRefusal {
    match r {
        Offline::NoOfflineResult | Offline::NoBasePin | Offline::NoKindEntry => {
            GateRefusal::NoOfflineResult
        }
        Offline::Unreadable | Offline::Malformed => GateRefusal::Unreadable,
        Offline::StaleSet
        | Offline::StalePrompt
        | Offline::StaleCaps
        | Offline::StaleLogic
        | Offline::StaleScorer => GateRefusal::Stale,
    }
}

/// A gate over a result file's text (`None` when there is no file) and the build's embedded
/// inputs. The text is parsed once; a parse failure refuses every kind.
pub fn gate_with(
    text: Option<&str>,
    inputs: EmbeddedInputs,
) -> impl Fn(PredictKind) -> Result<(), GateRefusal> + Send + Sync + use<> {
    let parsed: Option<Result<OfflineFile, Offline>> = text.map(offline::parse_offline);
    move |kind| {
        let file = match &parsed {
            None => None,
            Some(Err(e)) => return Err(engine_refusal(*e)),
            Some(Ok(f)) => Some(f),
        };
        offline::kind_enabled(file, kind.core(), PREDICT_BASE_PIN, &inputs)
            .map(|_| ())
            .map_err(engine_refusal)
    }
}

/// The production gate: the result file this build embeds, over the inputs it embeds. The
/// committed file records nothing until a real measurement is recorded, so every kind is refused
/// (`NoOfflineResult`); a kind opens only when a fresh, self-consistent result is committed.
pub fn production(kind: PredictKind) -> Result<(), GateRefusal> {
    let e = offline::embedded();
    offline::kind_enabled_from_text(
        Some(e.offline_text),
        kind.core(),
        PREDICT_BASE_PIN,
        &e.inputs,
    )
    .map(|_| ())
    .map_err(engine_refusal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_refusals_map_onto_the_engine_refusals() {
        use Offline::*;
        for (o, e) in [
            (NoOfflineResult, GateRefusal::NoOfflineResult),
            (NoBasePin, GateRefusal::NoOfflineResult),
            (NoKindEntry, GateRefusal::NoOfflineResult),
            (Unreadable, GateRefusal::Unreadable),
            (Malformed, GateRefusal::Unreadable),
            (StaleSet, GateRefusal::Stale),
            (StalePrompt, GateRefusal::Stale),
            (StaleCaps, GateRefusal::Stale),
            (StaleLogic, GateRefusal::Stale),
            (StaleScorer, GateRefusal::Stale),
        ] {
            assert_eq!(engine_refusal(o), e, "{o:?}");
        }
    }
}
