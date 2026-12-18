//! Prompt assembly. The text and the layout are `vox_populi::mens::predict_core::build_messages`
//! (shared with the offline evaluation); everything before the last message is identical for a
//! given context across kinds and drafts, so the local server's prefix cache is reused (PRED-04).

use vox_actor_runtime::llm::LlmChatMessage;

use super::{PredictContext, PredictKind};

fn msg(role: &str, content: String) -> LlmChatMessage {
    LlmChatMessage {
        role: role.to_string(),
        content,
        ..Default::default()
    }
}

/// System, context, instruction. The draft is placed in the instruction, and only for
/// `live_ghost`; callers pass an already scrubbed draft (`context::scrub_draft`).
#[must_use]
pub fn build_messages(
    kind: PredictKind,
    context: &PredictContext,
    draft: Option<&str>,
) -> Vec<LlmChatMessage> {
    vox_populi::mens::predict_core::build_messages(kind.core(), &context.last_turn, draft)
        .into_iter()
        .map(|m| msg(m.role, m.content))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> PredictContext {
        PredictContext {
            last_turn: "Here is the plan.".into(),
            turn_id: "t1".into(),
            redactions: 0,
        }
    }

    #[test]
    fn prefix_is_byte_identical_across_kinds_and_drafts() {
        let c = ctx();
        let base = build_messages(PredictKind::NextPrompt, &c, None);
        assert_eq!(base.len(), 3);
        for (kind, draft) in [
            (PredictKind::ReplyChips, None),
            (PredictKind::LiveGhost, Some("let me ")),
            (PredictKind::LiveGhost, Some("a completely different draft")),
        ] {
            let m = build_messages(kind, &c, draft);
            assert_eq!(m.len(), 3);
            for i in 0..2 {
                assert_eq!(m[i].role, base[i].role);
                assert_eq!(m[i].content, base[i].content, "message {i} for {kind:?}");
            }
            assert_ne!(
                m[2].content, base[2].content,
                "last message carries the kind"
            );
        }
    }

    #[test]
    fn the_draft_appears_only_in_the_last_message_and_only_for_live_ghost() {
        let c = ctx();
        let m = build_messages(PredictKind::LiveGhost, &c, Some("DRAFT-XYZ"));
        assert!(m[2].content.contains("DRAFT-XYZ"));
        assert!(!m[0].content.contains("DRAFT-XYZ") && !m[1].content.contains("DRAFT-XYZ"));
        for kind in [PredictKind::NextPrompt, PredictKind::ReplyChips] {
            for msg in build_messages(kind, &c, Some("DRAFT-XYZ")) {
                assert!(
                    !msg.content.contains("DRAFT-XYZ"),
                    "{kind:?} must ignore a draft"
                );
            }
        }
    }

    #[test]
    fn the_context_block_holds_only_the_scrubbed_turn() {
        let m = build_messages(PredictKind::NextPrompt, &ctx(), None);
        assert!(m[1].content.ends_with("Here is the plan."));
        assert_eq!(m[0].role, "system");
        assert_eq!(m[2].role, "user");
    }
}
