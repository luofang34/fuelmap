//! Shared error types for `fuelmap-core`.

use thiserror::Error;

/// Errors returned by FuelMap catalog, blend math, community validation, and user-store APIs.
#[derive(Debug, Error)]
pub enum FuelMapError {
    /// Underlying SQLite error (never contains user secrets or raw API keys).
    #[cfg(feature = "native")]
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// Filesystem I/O or compression error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON serialization or deserialization failed.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// Invalid domain input or out-of-range calculation argument.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// Downloaded snapshot failed SHA-256 verification.
    #[error("snapshot checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch {
        /// Expected SHA-256 hex digest from manifest.
        expected: String,
        /// Computed SHA-256 hex digest.
        actual: String,
    },
    /// Downloaded SQLite database failed integrity or minimum-row validation.
    #[error("catalog validation failed: {0}")]
    InvalidCatalog(String),
    /// Loro CRDT encoding or decoding failed.
    #[error("CRDT sync error: {0}")]
    Crdt(String),
    /// End-to-end encryption or key derivation failed.
    #[error("encryption error: {0}")]
    Crypto(String),
}
