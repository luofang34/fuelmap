//! Wire DTOs matching `sokoly-cloud/crates/doc-sync` (`POST /v1/sync/docs/{doc_id}`).

use serde::{Deserialize, Serialize};

/// One encrypted client operation sent in `POST /v1/sync/docs/{doc_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncOpWire {
    /// Idempotent client-generated UUID v4 operation identifier.
    pub op_id: String,
    /// Standard Base64-encoded E2EE envelope wrapping the Loro update bytes.
    pub payload_b64: String,
}

/// Request JSON body sent to `POST /v1/sync/docs/{doc_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncPushWire {
    /// Namespaced document ID (`"fuelmap:favorites"`, `"fuelmap:notes"`, `"fuelmap:vehicles"`).
    pub doc_id: String,
    /// Last confirmed server sequence number.
    pub since_seq: u64,
    /// Pending encrypted client operations.
    pub ops: Vec<SyncOpWire>,
    /// Optional Base64-encoded E2EE compacted Loro snapshot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compact_snapshot_b64: Option<String>,
}

/// One sequenced encrypted operation returned by `doc-sync`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncServerOpWire {
    /// Monotonic server sequence number scoped to `(user_id, doc_id)`.
    pub server_seq: u64,
    /// Original client op ID.
    pub op_id: String,
    /// Standard Base64-encoded E2EE envelope.
    pub payload_b64: String,
}

/// Response JSON body returned by `POST /v1/sync/docs/{doc_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncPullWire {
    /// Namespaced document ID.
    pub doc_id: String,
    /// Highest committed server sequence number.
    pub server_seq: u64,
    /// Optional compacted snapshot envelope (`since_seq == 0`).
    #[serde(default)]
    pub snapshot_b64: Option<String>,
    /// Incremental encrypted operations ordered by ascending `server_seq`.
    #[serde(default)]
    pub ops: Vec<SyncServerOpWire>,
    /// Optional weak `ETag` echoed in body.
    #[serde(default)]
    pub etag: Option<String>,
}
