//! The pre-registered offline scorer (664-07), fixed before any model output is scored.
//!
//! Normalize to lower case, split on non-alphanumeric characters, drop tokens shorter than 3
//! characters and a fixed stop-word list; F1 is the harmonic mean of precision and recall of the
//! multiset overlap of content tokens. An item passes when the filtered prediction is non-empty
//! and its best F1 over the item's references (over every chip for `reply_chips`) is at least
//! [`F1_PASS`]. Changing the rule requires a new [`SCORER_ID`], which the gate treats as stale.

use std::collections::BTreeMap;

use super::predict_core::{Kind, echo_prediction};
use super::predict_set::SetItem;

pub const SCORER_ID: &str = "predict_score v1: content-token F1 >= 0.25";
pub const F1_PASS: f64 = 0.25;

/// Sorted. Every entry has at least 3 characters (shorter tokens are dropped anyway).
const STOP_WORDS: &[&str] = &[
    "about", "all", "also", "and", "any", "are", "been", "but", "can", "could", "did", "does",
    "for", "from", "had", "has", "have", "her", "here", "him", "his", "how", "into", "its", "just",
    "like", "may", "not", "now", "our", "out", "she", "should", "that", "the", "their", "them",
    "then", "there", "these", "they", "this", "those", "too", "was", "were", "what", "when",
    "which", "who", "will", "with", "would", "you", "your",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemScore {
    pub f1: f64,
    pub passed: bool,
    /// True when no prediction had any visible text (an automatic fail).
    pub empty: bool,
}

fn content_tokens(text: &str) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for tok in text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 3 && STOP_WORDS.binary_search(t).is_err())
    {
        *out.entry(tok.to_string()).or_insert(0) += 1;
    }
    out
}

/// F1 of the multiset overlap of content tokens; 0.0 when either side has none.
#[must_use]
pub fn f1(prediction: &str, reference: &str) -> f64 {
    let (p, r) = (content_tokens(prediction), content_tokens(reference));
    let (np, nr): (usize, usize) = (p.values().sum(), r.values().sum());
    if np == 0 || nr == 0 {
        return 0.0;
    }
    let overlap: usize = p
        .iter()
        .map(|(t, c)| (*c).min(r.get(t).copied().unwrap_or(0)))
        .sum();
    2.0 * overlap as f64 / (np + nr) as f64
}

/// Score the filtered predictions (one for the single-line kinds, up to three chips) against the
/// item's references: the best F1 over every prediction and reference pair decides.
#[must_use]
pub fn score_item(predictions: &[String], references: &[String]) -> ItemScore {
    let empty = predictions.iter().all(|p| p.trim().is_empty());
    if empty {
        return ItemScore {
            f1: 0.0,
            passed: false,
            empty: true,
        };
    }
    let best = predictions
        .iter()
        .flat_map(|p| references.iter().map(move |r| f1(p, r)))
        .fold(0.0_f64, f64::max);
    ItemScore {
        f1: best,
        passed: best >= F1_PASS,
        empty: false,
    }
}

/// How many of `items` the last-message-echo baseline passes under the same filter and scorer.
#[must_use]
pub fn echo_passed(kind: Kind, items: &[SetItem]) -> usize {
    items
        .iter()
        .filter(|i| {
            let echo = echo_prediction(kind, &i.context, i.draft.as_deref());
            score_item(&echo, &i.references).passed
        })
        .count()
}

#[cfg(test)]
#[path = "predict_score_tests.rs"]
mod tests;
