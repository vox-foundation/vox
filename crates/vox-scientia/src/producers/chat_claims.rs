//! Chat-claims signal producer.
//!
//! Scans recent assistant turns in `conversation_messages` for substantive
//! technical claims using cheap deterministic heuristics (no LLM): a
//! claim-like sentence must show at least two of {code identifier / path,
//! quantitative result, causal language}. Each qualifying message becomes one
//! `FindingCandidateV1`, keyed by a digest of the claim excerpt so reruns and
//! repeated claims do not duplicate.

use async_trait::async_trait;
use vox_research_events::ResearchEvent;
use vox_research_events::schema_types::{
    DiscoverySignal, DiscoverySignalFamily, DiscoverySignalStrength, FindingCandidateClass,
    FindingCandidateV1, SignalProvenance,
};

use super::producer::{Producer, ProducerContext};

const PRODUCER_NAME: &str = "chat_claims";
/// Most recent assistant messages scanned per run.
// ponytail: fixed recency window; add a created_at cursor if chats outgrow it.
const SCAN_LIMIT: i64 = 200;
/// Claim sentences kept per message.
const MAX_CLAIMS_PER_MESSAGE: usize = 3;
const MIN_SENTENCE_CHARS: usize = 30;
const EXCERPT_MAX_CHARS: usize = 400;

/// One chat turn as read from `conversation_messages`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatMessageSnapshot {
    pub conversation_id: i64,
    pub message_id: i64,
    pub role: String,
    pub content: String,
}

fn has_identifier_or_path(s: &str) -> bool {
    s.contains('`')
        || s.contains("::")
        || s.split_whitespace().any(|w| {
            let w =
                w.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '/' && c != '.');
            (w.contains('_') && w.chars().any(char::is_alphabetic))
                || (w.contains('/') && w.len() > 3)
                || [".rs", ".ts", ".vox", ".toml", ".md"]
                    .iter()
                    .any(|e| w.ends_with(e))
        })
}

fn has_quantity(s: &str) -> bool {
    const UNITS: &[&str] = &[
        "%", "x", "ms", "s ", "us", "µs", "ns", "kb", "mb", "gb", "tokens", "times", "faster",
        "slower", "fewer", "lines", "tests",
    ];
    let lower = s.to_lowercase();
    let b = lower.as_bytes();
    (0..b.len()).any(|i| {
        b[i].is_ascii_digit() && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) && {
            let rest = lower[i..]
                .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',')
                .trim_start();
            UNITS.iter().any(|u| rest.starts_with(u))
        }
    })
}

fn has_causal(s: &str) -> bool {
    const KEYS: &[&str] = &[
        "because",
        "causes",
        "caused by",
        "due to",
        "results in",
        "resulted in",
        "leads to",
        "therefore",
        "which means",
        "root cause",
        "as a result",
        "reduces",
        "improves",
        "fixes",
        "so that",
    ];
    let l = s.to_lowercase();
    KEYS.iter().any(|k| l.contains(k))
}

fn is_claim_sentence(s: &str) -> bool {
    if s.trim_end().ends_with('?') || s.chars().count() < MIN_SENTENCE_CHARS {
        return false;
    }
    [has_identifier_or_path(s), has_quantity(s), has_causal(s)]
        .into_iter()
        .filter(|b| *b)
        .count()
        >= 2
}

fn claim_sentences(content: &str) -> Vec<String> {
    content
        .lines()
        .flat_map(|line| line.split(". "))
        .map(str::trim)
        .filter(|s| is_claim_sentence(s))
        .take(MAX_CLAIMS_PER_MESSAGE)
        .map(str::to_string)
        .collect()
}

/// Map chat turns to finding candidates (pure, testable). Candidate ids derive
/// only from the claim digest, so identical claims collapse across reruns,
/// days and messages.
#[must_use]
pub fn candidates_from_chat_messages(
    messages: &[ChatMessageSnapshot],
    ctx: &ProducerContext,
) -> Vec<ResearchEvent> {
    let mut out: Vec<ResearchEvent> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for m in messages.iter().filter(|m| m.role == "assistant") {
        let claims = claim_sentences(&m.content);
        if claims.is_empty() {
            continue;
        }
        let excerpt: String = claims.join(" ").chars().take(EXCERPT_MAX_CHARS).collect();
        let normalized = excerpt
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let digest: String = crate::compliance_hash_hex(normalized.as_bytes())
            .chars()
            .take(16)
            .collect();
        if !seen.insert(digest.clone()) {
            continue;
        }
        let finding_id = format!("chat-{digest}");
        let strength = if claims.len() >= 2 {
            DiscoverySignalStrength::Strong
        } else {
            DiscoverySignalStrength::Supporting
        };
        let candidate = FindingCandidateV1 {
            schema_version: 1,
            candidate_id: finding_id.clone(),
            candidate_class: FindingCandidateClass::Other,
            internal_signals: vec![DiscoverySignal {
                code: "CHAT-CLAIM-01".to_string(),
                summary: format!(
                    "conversation {} message {}: {excerpt}",
                    m.conversation_id, m.message_id
                ),
                strength,
                family: DiscoverySignalFamily::FindingCandidateSignal,
                source_ref: Some(format!(
                    "conversation:{}/message:{}",
                    m.conversation_id, m.message_id
                )),
                provenance: SignalProvenance {
                    origin: Some("chat_claims.rs".to_string()),
                    repo_path: None,
                    metric_type: Some("chat_claim".to_string()),
                    run_id: Some(ctx.session_id.clone()),
                    recorded_at_ms: Some(ctx.now_ms),
                    digest: Some(digest),
                },
            }],
            created_at_ms: ctx.now_ms,
            publication_id: None,
            title_hint: Some(claims[0].chars().take(120).collect()),
            novelty_evidence_bundle_id: None,
            worthiness_decision_ref: None,
            confidence: None,
            updated_at_ms: None,
        };
        out.push(ResearchEvent::FindingCandidateProposed {
            finding_id,
            claim_ids: vec![],
            worthiness_score: (0.3 + 0.15 * claims.len() as f64).clamp(0.0, 0.75),
            session_id: ctx.session_id.clone(),
            finding_candidate: serde_json::to_value(candidate).ok(),
        });
    }
    out
}

pub struct ChatClaimsProducer {
    codex: vox_db::VoxDb,
}

impl ChatClaimsProducer {
    pub fn new(codex: vox_db::VoxDb) -> Self {
        Self { codex }
    }

    async fn recent_assistant_messages(
        &self,
    ) -> Result<Vec<ChatMessageSnapshot>, vox_db::StoreError> {
        let mut rows = self
            .codex
            .connection()
            .query(
                "SELECT conversation_id, id, role, content_text FROM conversation_messages \
                 WHERE role = 'assistant' ORDER BY id DESC LIMIT ?1",
                turso::params![SCAN_LIMIT],
            )
            .await
            .map_err(vox_db::StoreError::Turso)?;
        let mut out = Vec::new();
        while let Some(r) = rows.next().await.map_err(vox_db::StoreError::Turso)? {
            out.push(ChatMessageSnapshot {
                conversation_id: r.get(0).map_err(vox_db::StoreError::Turso)?,
                message_id: r.get(1).map_err(vox_db::StoreError::Turso)?,
                role: r.get(2).map_err(vox_db::StoreError::Turso)?,
                content: r.get(3).map_err(vox_db::StoreError::Turso)?,
            });
        }
        // Oldest first so the earliest message owns a repeated claim's provenance.
        out.reverse();
        Ok(out)
    }
}

#[async_trait]
impl Producer for ChatClaimsProducer {
    fn name(&self) -> &'static str {
        PRODUCER_NAME
    }

    async fn observe(&self, ctx: &ProducerContext) -> Vec<ResearchEvent> {
        match self.recent_assistant_messages().await {
            Ok(msgs) => candidates_from_chat_messages(&msgs, ctx),
            Err(e) => {
                tracing::debug!(error = %e, "chat_claims: conversation_messages query failed");
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUBSTANTIVE: &str = "The `build_index` call in crates/vox-search/src/lib.rs was slow because it re-tokenized every document, so batching cut latency by 42% on the 10k corpus.";

    async fn db_with(messages: &[(&str, &str)]) -> (vox_db::VoxDb, i64) {
        let db = vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
            .await
            .expect("db");
        let conv = db.chat_create_conversation(None, "t").await.expect("conv");
        for (role, text) in messages {
            db.chat_append_message(conv, role, text, None)
                .await
                .expect("msg");
        }
        (db, conv)
    }

    fn ids(e: &[ResearchEvent]) -> Vec<String> {
        e.iter()
            .filter_map(|x| match x {
                ResearchEvent::FindingCandidateProposed { finding_id, .. } => {
                    Some(finding_id.clone())
                }
                _ => None,
            })
            .collect()
    }

    #[tokio::test]
    async fn substantive_assistant_turn_becomes_one_candidate_with_provenance() {
        let (db, conv) = db_with(&[("user", "why slow?"), ("assistant", SUBSTANTIVE)]).await;
        let events = ChatClaimsProducer::new(db)
            .observe(&ProducerContext::for_test())
            .await;
        assert_eq!(events.len(), 1);
        let ResearchEvent::FindingCandidateProposed {
            finding_id,
            finding_candidate,
            ..
        } = &events[0]
        else {
            panic!("unexpected event");
        };
        assert!(finding_id.starts_with("chat-"));
        let sig = &finding_candidate.as_ref().unwrap()["internal_signals"][0];
        assert_eq!(sig["source_ref"], format!("conversation:{conv}/message:2"));
        assert!(
            sig["summary"]
                .as_str()
                .unwrap()
                .contains("batching cut latency")
        );
        assert_eq!(sig["provenance"]["digest"].as_str().unwrap().len(), 16);
    }

    #[tokio::test]
    async fn chit_chat_yields_no_candidates() {
        let (db, _) = db_with(&[
            (
                "assistant",
                "Sure, happy to help! Let me know what you need.",
            ),
            ("assistant", "Thanks, that makes sense. Anything else?"),
            (
                "assistant",
                "Does `build_index` in crates/vox-search/src/lib.rs fail because of the tokenizer?",
            ),
            ("user", SUBSTANTIVE),
        ])
        .await;
        let events = ChatClaimsProducer::new(db)
            .observe(&ProducerContext::for_test())
            .await;
        assert!(events.is_empty(), "{events:?}");
    }

    #[test]
    fn single_signal_sentences_are_not_claims() {
        for s in [
            "You could open crates/vox-search/src/lib.rs and look around there.",
            "The whole run finished in about 42 ms on my laptop today overall.",
            "It broke because the config was missing for that particular setup.",
        ] {
            assert!(!is_claim_sentence(s), "{s}");
        }
        assert!(is_claim_sentence(SUBSTANTIVE));
    }

    #[tokio::test]
    async fn rerun_is_idempotent() {
        let (db, conv) = db_with(&[("assistant", SUBSTANTIVE)]).await;
        db.chat_append_message(conv, "assistant", SUBSTANTIVE, None)
            .await
            .unwrap();
        let p = ChatClaimsProducer::new(db);
        let mut ctx = ProducerContext::for_test();
        let first = p.observe(&ctx).await;
        ctx.now_ms += 86_400_000 * 3;
        let second = p.observe(&ctx).await;
        assert_eq!(ids(&first).len(), 1, "same claim twice collapses");
        assert_eq!(ids(&first), ids(&second));
    }
}
