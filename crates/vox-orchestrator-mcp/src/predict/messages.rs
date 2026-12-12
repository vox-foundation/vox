//! Prompt assembly. Everything before the last message is identical for a given context across
//! kinds and drafts, so the local server's prefix cache is reused (PRED-04).

use vox_actor_runtime::llm::LlmChatMessage;

use super::{PredictContext, PredictKind};

const SYSTEM: &str = "You help a person write the next message in a chat with an AI assistant. \
You are shown the assistant's last message. Reply with the requested text only: no quotes, \
no labels, no commentary.";

const NEXT_PROMPT: &str = "Write the single most likely next message the person would send. \
One sentence.";
const REPLY_CHIPS: &str = "Write one short reply the person could send, at most eight words.";
const LIVE_GHOST: &str = "The person has started typing this draft:";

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
    let instruction = match kind {
        PredictKind::NextPrompt => NEXT_PROMPT.to_string(),
        PredictKind::ReplyChips => REPLY_CHIPS.to_string(),
        PredictKind::LiveGhost => format!(
            "{LIVE_GHOST}\n{}\nContinue the draft with the next few words only.",
            draft.unwrap_or_default()
        ),
    };
    vec![
        msg("system", SYSTEM.to_string()),
        msg(
            "user",
            format!("The assistant's last message:\n{}", context.last_turn),
        ),
        msg("user", instruction),
    ]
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
