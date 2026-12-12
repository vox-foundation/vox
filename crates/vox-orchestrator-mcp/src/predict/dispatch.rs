//! The single outbound call site of the prediction engine.

use std::time::Duration;

use futures_util::StreamExt;
use vox_actor_runtime::llm::{LlmChatMessage, LlmConfig};
use vox_orchestrator::models::ModelRegistry;

use super::messages::build_messages;
use super::route::{PredictPrivacyCfg, PredictRoute, RouteRefusal, select_local_route};
use super::{PredictContext, PredictKind};

/// One prediction request. Everything that decides where it may go is in `privacy`.
pub struct DispatchRequest<'a> {
    pub kind: PredictKind,
    pub context: &'a PredictContext,
    pub draft: Option<&'a str>,
    pub registry: &'a ModelRegistry,
    pub privacy: &'a PredictPrivacyCfg,
    pub deadline: Duration,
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchError {
    Route(RouteRefusal),
    Local(String),
    Timeout,
}

/// The only function in this module that touches the network.
async fn send(
    config: LlmConfig,
    messages: Vec<LlmChatMessage>,
    deadline: Duration,
) -> Result<String, DispatchError> {
    let run = async {
        let mut stream = vox_actor_runtime::llm::llm_stream(messages, config)
            .await
            .map_err(DispatchError::Local)?;
        let mut out = String::new();
        while let Some(piece) = stream.next().await {
            out.push_str(&piece.map_err(DispatchError::Local)?);
        }
        Ok(out)
    };
    tokio::time::timeout(deadline, run)
        .await
        .map_err(|_| DispatchError::Timeout)?
}

/// Local first. Nothing here builds a cloud route.
pub async fn dispatch(req: &DispatchRequest<'_>) -> Result<Dispatched, DispatchError> {
    let route = select_local_route(req.registry, req.privacy)
        .map_err(DispatchError::Route)?
        .tuned(req.kind, req.deadline);
    let messages = build_messages(req.kind, req.context, req.draft);
    let text = send(route.config().clone(), messages, req.deadline).await?;
    let PredictRoute::Local { model_id, .. } = route;
    Ok(Dispatched {
        text,
        source: Source::Local,
        model_id,
    })
}
