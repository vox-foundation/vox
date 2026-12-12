//! The single outbound call site of the prediction engine.

use std::time::{Duration, Instant};

use futures_util::StreamExt;
use vox_actor_runtime::llm::{LlmChatMessage, LlmConfig};
use vox_orchestrator::models::ModelRegistry;

use super::messages::build_messages;
use super::route::{
    CloudDenied, PredictPrivacyCfg, RouteRefusal, evaluate_cloud_grant, select_cloud_route,
    select_local_route,
};
use super::{PredictContext, PredictKind};

/// One prediction request. Everything that decides where it may go is in `privacy`.
pub struct DispatchRequest<'a> {
    pub kind: PredictKind,
    pub context: &'a PredictContext,
    pub draft: Option<&'a str>,
    pub registry: &'a ModelRegistry,
    pub privacy: &'a PredictPrivacyCfg,
    /// Per attempt: the local attempt and, when allowed, the cloud attempt each get this long.
    pub deadline: Duration,
    /// The local endpoint is not confirmed to serve the pinned model: skip the local attempt and
    /// go straight to the grant-checked cloud attempt.
    pub skip_local: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Local,
    Cloud,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dispatched {
    pub text: String,
    pub source: Source,
    pub model_id: String,
    /// Milliseconds from sending the request to the first non-empty content delta of a local
    /// answer; `None` when no content arrived (and always for a cloud answer).
    pub first_chunk_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchError {
    /// No local route could be built (nothing was sent).
    Route(RouteRefusal),
    /// The local attempt failed.
    Local(String),
    /// The local attempt was skipped (`skip_local`); nothing was sent to it.
    LocalSkipped,
    /// The attempt exceeded its deadline.
    Timeout,
    /// The local attempt failed and no grant exists for the cloud; `local` is why it failed.
    /// Nothing cloud-side was built.
    CloudDenied {
        local: Box<DispatchError>,
        why: CloudDenied,
    },
    /// The granted cloud attempt failed.
    Cloud(String),
}

enum SendFailure {
    Failed(String),
    Timeout,
}

/// Collects streamed pieces and decides when a single-line kind has its line. A newline inside a
/// still-open reasoning block, or before any visible character, is not the end of the answer.
#[derive(Debug)]
pub struct LineCollector {
    buf: String,
    single_line: bool,
}

impl LineCollector {
    #[must_use]
    pub fn new(single_line: bool) -> Self {
        Self {
            buf: String::new(),
            single_line,
        }
    }

    /// Append `piece`; true when nothing more is needed (single-line kinds only).
    pub fn push(&mut self, piece: &str) -> bool {
        self.buf.push_str(piece);
        if !self.single_line {
            return false;
        }
        let from = match self.buf.rfind("</think>") {
            Some(i) => i + "</think>".len(),
            None if self.buf.contains("<think>") => return false,
            None => 0,
        };
        let tail = &self.buf[from..];
        let lead = tail.len() - tail.trim_start().len();
        match tail[lead..].find(['\n', '\r']) {
            Some(nl) => {
                self.buf.truncate(from + lead + nl);
                true
            }
            None => false,
        }
    }

    #[must_use]
    pub fn finish(self) -> String {
        self.buf
    }
}

/// `live_ghost` and `next_prompt` are one line; `reply_chips` keeps every line.
fn single_line(kind: PredictKind) -> bool {
    !matches!(kind, PredictKind::ReplyChips)
}

/// Record the time of the first non-empty piece, once.
fn note_first_chunk(first: &mut Option<u32>, piece: &str, started: Instant) {
    if first.is_none() && !piece.is_empty() {
        *first = Some(u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX));
    }
}

/// The only function in this module that touches the network. The text and the time to the
/// first content chunk.
async fn send(
    config: LlmConfig,
    messages: Vec<LlmChatMessage>,
    deadline: Duration,
    single_line: bool,
) -> Result<(String, Option<u32>), SendFailure> {
    let run = async {
        let started = Instant::now();
        let mut stream = vox_actor_runtime::llm::llm_stream(messages, config)
            .await
            .map_err(SendFailure::Failed)?;
        let mut lines = LineCollector::new(single_line);
        let mut first = None;
        while let Some(piece) = stream.next().await {
            let piece = piece.map_err(SendFailure::Failed)?;
            note_first_chunk(&mut first, &piece, started);
            if lines.push(&piece) {
                break; // dropping the stream closes the connection: the cancel signal
            }
        }
        Ok::<_, SendFailure>((lines.finish(), first))
    };
    tokio::time::timeout(deadline, run)
        .await
        .unwrap_or(Err(SendFailure::Timeout))
}

/// Local first. A cloud route is built only after the local attempt failed or was refused AND
/// [`evaluate_cloud_grant`] issued a grant; a local success never reaches the cloud path.
pub async fn dispatch(req: &DispatchRequest<'_>) -> Result<Dispatched, DispatchError> {
    let messages = build_messages(req.kind, req.context, req.draft);

    let local_failure = if req.skip_local {
        DispatchError::LocalSkipped
    } else {
        match select_local_route(req.registry, req.privacy) {
            Err(refusal) => DispatchError::Route(refusal),
            Ok(route) => {
                let route = route.tuned(req.kind, req.deadline);
                match send(
                    route.config().clone(),
                    messages.clone(),
                    req.deadline,
                    single_line(req.kind),
                )
                .await
                {
                    Ok((text, first_chunk_ms)) => {
                        return Ok(Dispatched {
                            text,
                            source: Source::Local,
                            model_id: route.model_id().to_string(),
                            first_chunk_ms,
                        });
                    }
                    Err(SendFailure::Timeout) => DispatchError::Timeout,
                    Err(SendFailure::Failed(e)) => DispatchError::Local(e),
                }
            }
        }
    };

    let grant =
        evaluate_cloud_grant(req.kind, req.privacy).map_err(|why| DispatchError::CloudDenied {
            local: Box::new(local_failure.clone()),
            why,
        })?;
    let route = select_cloud_route(req.registry, grant)
        .map_err(DispatchError::Route)?
        .tuned(req.kind, req.deadline);
    match send(
        route.config().clone(),
        messages,
        req.deadline,
        single_line(req.kind),
    )
    .await
    {
        Ok((text, _)) => Ok(Dispatched {
            text,
            source: Source::Cloud,
            model_id: route.model_id().to_string(),
            first_chunk_ms: None,
        }),
        Err(SendFailure::Timeout) => Err(DispatchError::Timeout),
        Err(SendFailure::Failed(e)) => Err(DispatchError::Cloud(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(single: bool, pieces: &[&str]) -> (String, Vec<bool>) {
        let mut c = LineCollector::new(single);
        let stops: Vec<bool> = pieces.iter().map(|p| c.push(p)).collect();
        (c.finish(), stops)
    }

    #[test]
    fn a_single_line_kind_stops_at_the_first_newline_and_drops_the_rest() {
        let (text, stops) = feed(true, &["abc", "def\nxyz"]);
        assert_eq!(text, "abcdef");
        assert_eq!(stops, vec![false, true]);
        assert_eq!(feed(true, &["a\r\nb"]).0, "a");
    }

    #[test]
    fn reply_chips_keep_every_line() {
        let (text, stops) = feed(false, &["a\nb", "\nc"]);
        assert_eq!(text, "a\nb\nc");
        assert_eq!(stops, vec![false, false]);
    }

    #[test]
    fn a_newline_before_any_visible_text_or_inside_a_reasoning_block_is_not_the_end() {
        let (text, stops) = feed(true, &["\n\nhello", " there\nmore"]);
        assert_eq!(text, "\n\nhello there");
        assert_eq!(stops, vec![false, true]);
        let (text, stops) = feed(true, &["<think>\nhm\n", "</think>\n\nanswer\nrest"]);
        assert_eq!(text, "<think>\nhm\n</think>\n\nanswer");
        assert_eq!(stops, vec![false, true]);
    }

    #[test]
    fn the_first_chunk_is_the_first_non_empty_piece_and_is_set_once() {
        let started = Instant::now() - Duration::from_millis(300);
        let mut first = None;
        note_first_chunk(&mut first, "", started);
        assert_eq!(first, None, "an empty first delta is not a chunk");
        note_first_chunk(&mut first, "hi", started);
        let at = first.expect("content sets it");
        assert!((300..2000).contains(&at), "{at}");
        note_first_chunk(&mut first, "more", started - Duration::from_secs(5));
        assert_eq!(first, Some(at), "a later piece must not move it");
    }

    #[test]
    fn only_reply_chips_are_multi_line() {
        assert!(single_line(PredictKind::LiveGhost));
        assert!(single_line(PredictKind::NextPrompt));
        assert!(!single_line(PredictKind::ReplyChips));
    }
}
