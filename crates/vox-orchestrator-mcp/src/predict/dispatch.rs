//! The single outbound call site of the prediction engine.

use std::time::Duration;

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
    /// No local route could be built (nothing was sent).
    Route(RouteRefusal),
    /// The local attempt failed.
    Local(String),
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

/// The only function in this module that touches the network.
async fn send(
    config: LlmConfig,
    messages: Vec<LlmChatMessage>,
    deadline: Duration,
) -> Result<String, SendFailure> {
    let run = async {
        let mut stream = vox_actor_runtime::llm::llm_stream(messages, config)
            .await
            .map_err(SendFailure::Failed)?;
        let mut out = String::new();
        while let Some(piece) = stream.next().await {
            out.push_str(&piece.map_err(SendFailure::Failed)?);
        }
        Ok::<String, SendFailure>(out)
    };
    tokio::time::timeout(deadline, run)
        .await
        .unwrap_or(Err(SendFailure::Timeout))
}

/// Local first. A cloud route is built only after the local attempt failed or was refused AND
/// [`evaluate_cloud_grant`] issued a grant; a local success never reaches the cloud path.
pub async fn dispatch(req: &DispatchRequest<'_>) -> Result<Dispatched, DispatchError> {
    let messages = build_messages(req.kind, req.context, req.draft);

    let local_failure = match select_local_route(req.registry, req.privacy) {
        Err(refusal) => DispatchError::Route(refusal),
        Ok(route) => {
            let route = route.tuned(req.kind, req.deadline);
            match send(route.config().clone(), messages.clone(), req.deadline).await {
                Ok(text) => {
                    return Ok(Dispatched {
                        text,
                        source: Source::Local,
                        model_id: route.model_id().to_string(),
                    });
                }
                Err(SendFailure::Timeout) => DispatchError::Timeout,
                Err(SendFailure::Failed(e)) => DispatchError::Local(e),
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
    match send(route.config().clone(), messages, req.deadline).await {
        Ok(text) => Ok(Dispatched {
            text,
            source: Source::Cloud,
            model_id: route.model_id().to_string(),
        }),
        Err(SendFailure::Timeout) => Err(DispatchError::Timeout),
        Err(SendFailure::Failed(e)) => Err(DispatchError::Cloud(e)),
    }
}
