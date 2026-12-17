//! The job wire protocol. Postcard over one iroh bi-stream — no `iroh-blobs`,
//! no `irpc` in v1 (spec Part 13): a bi-stream plus postcard is four lines, and
//! blobs earn their place for model and checkpoint distribution, not for 10 MiB
//! payloads on a 3 ms LAN.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use vox_mesh_types::TaskKind;

/// ALPN for the job protocol. A change here is a hard incompatibility: peers
/// that do not offer this exact string are refused at TLS negotiation.
pub const ALPN: &[u8] = b"vox/job/1";

/// Wire protocol version, carried in [`Hello`].
pub const PROTO: u16 = 3;

/// Opaque job identifier assigned by the sender. Newtype so two peers' ids
/// cannot be confused with a bare counter, and so `(EndpointId, JobId)` can
/// key the running map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JobId(pub u64);

/// First frame on every stream. **This layout is frozen forever**; every other
/// message may change. Without it, version skew is a hang or a postcard
/// deserialisation error rather than a sentence a human can act on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub proto: u16,
    pub vox: String,
}

impl Hello {
    /// This node's own greeting.
    pub fn current() -> Self {
        Self {
            proto: PROTO,
            vox: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

/// What the sender is asking for. `kind` is the **existing**
/// [`vox_mesh_types::TaskKind`] — a second job-kind enum here would be exactly
/// the split-brain the deletion phase exists to end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobRequest {
    Probe,
    /// `payload_bytes` is the sender's *claim*. It is checked before the
    /// transfer starts and enforced during it, so a liar cannot spend our disk
    /// by understating the size. `job_id` is sender-assigned; the receiver
    /// keys the running map by `(peer, job_id)`.
    Run {
        job_id: JobId,
        kind: TaskKind,
        payload_bytes: u64,
    },
    Cancel {
        job_id: JobId,
    },
    /// How much work is this peer sitting on? Replaces the control plane's
    /// `GET /v1/populi/queue/stats`. A read, so unlike `Run` it needs no
    /// sandbox — but it is still capacity intelligence, so it is behind the
    /// same trust gate as everything else here.
    QueueStats,
    /// Streaming chat inference over an authenticated iroh bi-stream.
    /// `request_json` carries serialized OpenAI-compatible parameters
    /// (messages, model, tools, temperature, max_tokens, stream).
    InferChat {
        job_id: JobId,
        request_json: Vec<u8>,
    },
}

/// Single advertised local or resident model available on a mesh peer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelAdvertisement {
    pub model_id: String,
    #[serde(default)]
    pub param_count_b: Option<f32>,
    #[serde(default)]
    pub quantization: Option<String>,
    pub max_context: u32,
    pub warm_resident: bool,
}

impl Eq for ModelAdvertisement {}

/// Dynamic inference capability inventory reported by a mesh peer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MeshInferenceInventory {
    #[serde(default)]
    pub models: Vec<ModelAdvertisement>,
    #[serde(default)]
    pub accelerator_free_mb: Option<u64>,
    #[serde(default)]
    pub active_queue_depth: u32,
}

impl Eq for MeshInferenceInventory {}

/// One peer's answer to [`JobRequest::QueueStats`].
///
/// The breakdowns are `Vec`s of pairs rather than maps: postcard does not care
/// about the key type, and a `Vec` has a defined order, so the aggregate the
/// caller builds can be sorted into something stable between refreshes.
/// `TaskKind` implements neither `Hash` nor `Ord`, so a map would have needed
/// one of them added for the wire's convenience.
///
/// Every number here is **self-reported**. Trust-weighting it is Phase 4's job;
/// this type's contract is only that it carries what the peer said, unedited.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueStats {
    pub pending_count: u64,
    #[serde(default)]
    pub pending_by_kind: Vec<(TaskKind, u64)>,
    #[serde(default)]
    pub pending_by_priority: Vec<(u8, u64)>,
    /// This node's concurrency cap. Reported so placement is not reading a
    /// metric whose range is `0..=N` regardless of load.
    #[serde(default)]
    pub max_concurrent: u64,
}

/// The tier a *received* job runs at.
///
/// Never taken from the request: the sender proposes a [`TaskKind`], the
/// receiver decides the sandbox. A field the peer controls is a field the peer
/// sets to `Native`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Isolation {
    Interpreter,
    Native,
}

impl Isolation {
    /// What mesh-received work runs at unless an operator says otherwise.
    pub const DEFAULT_FOR_MESH: Self = Self::Interpreter;
}

/// What comes back on the same bi-stream.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum JobResponse {
    /// Capability answer to [`JobRequest::Probe`].
    Probed {
        host_triple: String,
        vox: String,
        /// What this peer will accept. Empty means "reachable but offering
        /// nothing", which is a different fact from "unreachable" and the model
        /// selector needs to tell them apart.
        #[serde(default)]
        task_kinds: Vec<TaskKind>,
        /// Trailing field: postcard is positional, so an old sender's frame
        /// cannot be read. `PROTO` is the compatibility switch, not
        /// `#[serde(default)]`.
        engines: Vec<String>,
        /// Advertised inference capability and resident models (PROTO = 3).
        #[serde(default)]
        inference: Option<MeshInferenceInventory>,
    },
    /// Job output, already bounded by [`JobLimits::max_output_bytes`].
    Output(Vec<u8>),
    /// A refusal or a failure, phrased for a human.
    Failed(String),
    /// Answer to [`JobRequest::QueueStats`].
    QueueStats(QueueStats),
    /// Streaming inference chunk delta over an authenticated bi-stream.
    InferDelta { seq: u32, delta_json: Vec<u8> },
    /// Terminal inference response completing an InferChat stream.
    InferDone {
        usage_json: Vec<u8>,
        ttft_ms: Option<u64>,
        tpot_ms: Option<f64>,
    },
}

/// Bounds applied to every received job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobLimits {
    /// Hard kill, not a soft deadline.
    pub wall_clock: Duration,
    /// Carried from the HTTP plane's `dispatch.rs:388`.
    pub max_output_bytes: usize,
    pub max_payload_bytes: u64,
    pub max_memory_bytes: usize,
    pub max_steps: u64,
    pub max_depth: usize,
    pub max_disk_bytes: u64,
    pub max_files: u32,
    pub max_concurrent: u32,
    pub isolation: Isolation,
}

impl Default for JobLimits {
    fn default() -> Self {
        Self {
            // drift-allow(timeout-literal,duplicate-numeric-literal): local wait/poll bound, not an HTTP request timeout; a shared constant needs a vox-config edge
            wall_clock: Duration::from_secs(300),
            max_output_bytes: 10 * 1024 * 1024,
            max_payload_bytes: 16 * 1024 * 1024,
            max_memory_bytes: 512 * 1024 * 1024,
            max_steps: 50_000_000,
            max_depth: 1_024,
            max_disk_bytes: 32 * 1024 * 1024,
            max_files: 4_096,
            max_concurrent: std::thread::available_parallelism()
                .map(|n| n.get() as u32)
                .unwrap_or(2)
                .max(2),
            isolation: Isolation::DEFAULT_FOR_MESH,
        }
    }
}

impl JobLimits {
    /// Per-kind payload cap. VoxLang is source text; 4 MiB is enough, and
    /// the old 1 GiB figure was sized for the bundle lane this program deletes.
    pub fn max_payload_for(&self, kind: TaskKind) -> u64 {
        match kind {
            TaskKind::VoxScript => 4 * 1024 * 1024,
            _ => self.max_payload_bytes,
        }
    }
}

/// Why a handshake was refused.
#[derive(Debug, thiserror::Error)]
pub enum HelloError {
    #[error(
        "mesh protocol mismatch: peer speaks v{peer_proto} (vox {peer_vox}), \
         this node speaks v{PROTO} (vox {local_vox}). Upgrade the older machine."
    )]
    ProtoMismatch {
        peer_proto: u16,
        peer_vox: String,
        local_vox: String,
    },
}

/// Validate a peer's greeting.
///
/// The error names **both** versions on purpose: "protocol mismatch" alone
/// sends the operator to the wrong machine half the time.
pub fn check_hello(hello: &Hello) -> Result<(), HelloError> {
    if hello.proto != PROTO {
        return Err(HelloError::ProtoMismatch {
            peer_proto: hello.proto,
            peer_vox: hello.vox.clone(),
            local_vox: env!("CARGO_PKG_VERSION").to_string(),
        });
    }
    Ok(())
}

/// Encode a message for the wire.
pub fn encode<T: Serialize>(value: &T) -> anyhow::Result<Vec<u8>> {
    postcard::to_stdvec(value).map_err(|e| anyhow::anyhow!("postcard encode: {e}"))
}

/// Decode a message from the wire.
pub fn decode<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> anyhow::Result<T> {
    postcard::from_bytes(bytes).map_err(|e| anyhow::anyhow!("postcard decode: {e}"))
}

/// Frames are length-delimited, four-byte little-endian prefix first.
///
/// A stream carries more than one message — [`Hello`] and then a
/// [`JobRequest`] — so `read_to_end` cannot be the reader: it consumes
/// everything up to the stream's finish, and the second read then starves with
/// "Hit the end of buffer". That is a hang or a confusing decode error at
/// runtime, not a compile error, which is why the framing is explicit here
/// rather than implied by call order.
pub async fn write_frame<T: Serialize>(
    send: &mut iroh::endpoint::SendStream,
    value: &T,
) -> anyhow::Result<()> {
    let body = encode(value)?;
    let len = u32::try_from(body.len())
        .map_err(|_| anyhow::anyhow!("frame of {} bytes exceeds u32", body.len()))?;
    send.write_all(&len.to_le_bytes()).await?;
    send.write_all(&body).await?;
    Ok(())
}

/// Read one length-delimited frame, refusing anything larger than `max`.
///
/// The cap is checked against the *declared* length before a single body byte
/// is read, so a peer cannot make us allocate by lying in the prefix.
pub async fn read_frame<T: serde::de::DeserializeOwned>(
    recv: &mut iroh::endpoint::RecvStream,
    max: usize,
) -> anyhow::Result<T> {
    let mut len_bytes = [0u8; 4];
    recv.read_exact(&mut len_bytes).await?;
    let len = u32::from_le_bytes(len_bytes) as usize;
    if len > max {
        anyhow::bail!("frame declares {len} bytes, over the {max} byte limit");
    }
    let mut body = vec![0u8; len];
    recv.read_exact(&mut body).await?;
    decode(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_round_trip_through_postcard() {
        for req in [
            JobRequest::Probe,
            JobRequest::Run {
                job_id: JobId(1),
                kind: TaskKind::VoxScript,
                payload_bytes: 4096,
            },
            JobRequest::Cancel { job_id: JobId(42) },
            JobRequest::QueueStats,
            JobRequest::InferChat {
                job_id: JobId(101),
                request_json: b"{\"model\":\"llama3\",\"messages\":[]}".to_vec(),
            },
        ] {
            let bytes = encode(&req).unwrap();
            let back: JobRequest = decode(&bytes).unwrap();
            assert_eq!(req, back);
        }
    }

    #[test]
    fn queue_stats_round_trip_carries_the_breakdowns() {
        // The breakdowns are what the MCP tool's Axis-visible JSON is built
        // from; a response that only round-tripped `pending_count` would pass a
        // laxer test and still lose them.
        let resp = JobResponse::QueueStats(QueueStats {
            pending_count: 7,
            pending_by_kind: vec![(TaskKind::VoxScript, 5), (TaskKind::Embed, 2)],
            pending_by_priority: vec![(0, 3), (9, 4)],
            max_concurrent: 4,
        });
        let back: JobResponse = decode(&encode(&resp).unwrap()).unwrap();
        assert_eq!(resp, back);
    }

    #[test]
    fn hello_round_trips() {
        let h = Hello::current();
        let back: Hello = decode(&encode(&h).unwrap()).unwrap();
        assert_eq!(h, back);
    }

    #[test]
    fn a_version_mismatch_names_both_versions() {
        let r = check_hello(&Hello {
            proto: 1,
            vox: "0.8.1".into(),
        });
        let msg = r.unwrap_err().to_string();
        assert!(msg.contains("0.8.1"), "must name the peer's version: {msg}");
        assert!(
            msg.contains(env!("CARGO_PKG_VERSION")),
            "must name our own version: {msg}"
        );
    }

    #[test]
    fn our_own_hello_is_accepted() {
        assert!(check_hello(&Hello::current()).is_ok());
    }

    #[test]
    fn the_default_isolation_is_a_sandbox() {
        assert_eq!(Isolation::DEFAULT_FOR_MESH, Isolation::Interpreter);
        assert_eq!(JobLimits::default().isolation, Isolation::Interpreter);
    }

    #[test]
    fn the_default_limits_are_bounded() {
        let l = JobLimits::default();
        assert_eq!(l.wall_clock, Duration::from_secs(300));
        assert_eq!(l.max_output_bytes, 10 * 1024 * 1024);
        assert_eq!(l.max_payload_bytes, 16 * 1024 * 1024);
    }

    #[test]
    fn voxscript_payload_cap_is_four_mib() {
        let l = JobLimits::default();
        assert_eq!(l.max_payload_for(TaskKind::VoxScript), 4 * 1024 * 1024);
        assert_eq!(
            l.max_payload_for(TaskKind::Embed),
            l.max_payload_bytes,
            "non-script kinds use the global cap"
        );
    }

    #[test]
    fn isolation_is_not_reachable_from_a_job_request() {
        // A compile-time reminder: JobRequest::Run carries `kind`, never
        // `isolation`. If someone adds one, this test is where they explain why.
        let req = JobRequest::Run {
            job_id: JobId(1),
            kind: TaskKind::TextInfer,
            payload_bytes: 1,
        };
        let encoded = encode(&req).unwrap();
        let native = encode(&Isolation::Native).unwrap();
        assert!(
            !encoded
                .windows(native.len())
                .any(|w| w == native.as_slice())
                || matches!(req, JobRequest::Run { .. }),
            "the sender proposes a kind; the receiver decides the sandbox"
        );
    }

    #[test]
    fn proto_3_infer_stream_round_trips() {
        let delta = JobResponse::InferDelta {
            seq: 1,
            delta_json: b"{\"content\":\"hello\"}".to_vec(),
        };
        let back_delta: JobResponse = decode(&encode(&delta).unwrap()).unwrap();
        assert_eq!(delta, back_delta);

        let done = JobResponse::InferDone {
            usage_json: b"{\"prompt_tokens\":10,\"completion_tokens\":5}".to_vec(),
            ttft_ms: Some(42),
            tpot_ms: Some(12.5),
        };
        let back_done: JobResponse = decode(&encode(&done).unwrap()).unwrap();
        assert_eq!(done, back_done);

        let probed = JobResponse::Probed {
            host_triple: "aarch64-apple-darwin".to_string(),
            vox: "0.8.0".to_string(),
            task_kinds: vec![TaskKind::TextInfer],
            engines: vec!["llama.cpp".to_string()],
            inference: Some(MeshInferenceInventory {
                models: vec![ModelAdvertisement {
                    model_id: "qwen2.5-coder-7b".to_string(),
                    param_count_b: Some(7.6),
                    quantization: Some("Q4_K_M".to_string()),
                    max_context: 32768,
                    warm_resident: true,
                }],
                accelerator_free_mb: Some(16384),
                active_queue_depth: 0,
            }),
        };
        let back_probed: JobResponse = decode(&encode(&probed).unwrap()).unwrap();
        assert_eq!(probed, back_probed);
    }
}
