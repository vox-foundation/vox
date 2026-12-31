pub mod agent_loop;
pub(crate) mod compaction_condense;
pub(crate) mod conversation;
pub mod cv_flywheel;
pub(crate) mod envelope_inspector;
pub(crate) mod envelope_scrub;
mod harness_issue_judge;
mod harness_issue_scorer;
mod history;
pub(crate) mod hydrate;
pub mod mentions;
pub mod mermaid_repair;
pub(crate) mod message;
pub mod research_intent;
pub mod research_turn;
pub mod system_prompt_vars;
pub mod term_mentions;
mod turn_events;

pub use envelope_inspector::{
    chat_compaction_get, chat_compaction_set, chat_preview_context_envelope,
};
pub use history::{
    chat_compact_up_to, chat_edit_message_in_place, chat_history, chat_queue_steer,
    chat_regenerate, chat_stream_cancel, chat_stream_resume,
};
pub use message::{chat_message, effective_model_pref};
