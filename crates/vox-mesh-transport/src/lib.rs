//! iroh QUIC mesh transport (ADR-047).
//!
//! Replaces the hand-rolled HTTP control plane, ed25519 envelope, and JWT auth
//! matrix that `vox populi` used to carry. iroh supplies transport, identity,
//! and NAT traversal; vox keeps capability scheduling.
//!
//! Three invariants this crate exists to hold, all of them learned the hard way
//! and recorded in [ADR-047](../../../docs/src/adr/047-iroh-transport.md):
//!
//! 1. **`presets::Minimal` only.** `presets::N0` adds pkarr publishing, DNS
//!    address lookup, and n0's relay servers. The mesh must contact no third
//!    party and must work with both machines off the internet.
//! 2. **Never `into_0rtt()`.** In the 0-RTT state `remote_id()` becomes
//!    fallible, and the `?` someone adds to satisfy the compiler quietly turns
//!    every trust check in this crate advisory.
//! 3. **Pairing grants reachability, never native execution.** A trusted peer
//!    gets a sandbox by default.

pub mod caps_spec;
pub mod directory;
pub mod endpoint;
pub mod identity;
pub mod interp_executor;
pub mod mailbox;
pub mod protocol;
pub mod trust;

pub use caps_spec::CapsSpec;
pub use directory::{MeshQueueTotals, PeerEntry, directory, queue_stats};
pub use endpoint::{
    DEFAULT_LISTENER_PORT, JobExecutor, MeshEndpoint, ReceivedJob, bind, bind_on_port, serve,
};
pub use identity::load_or_create;
pub use interp_executor::InterpExecutor;
pub use mailbox::{Inbox, MailboxLimits, Outbox};
pub use protocol::{
    ALPN, Hello, Isolation, JobId, JobLimits, JobRequest, JobResponse, MeshInferenceInventory,
    ModelAdvertisement, PROTO, check_hello,
};
pub use trust::{
    MeshTrust, TrustLevel, TrustedEndpoint, parse_peer_endpoint_id,
    sync_trusted_nodes_into_mesh_trust,
};
pub use vox_mesh_types::TaskKind;
