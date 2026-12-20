//! Checksum verification, zstd decompression, SQLite integrity checks, and atomic swap.

use std::fs;
use std::path::Path;

use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};

use crate::error::FuelMapError;
use crate::model::CatalogManifest;

/// Computes a lowercase hexadecimal SHA-256 digest of `bytes`.
#[must_use]
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        if let (Some(&hi), Some(&lo)) = (
            HEX.get(usize::from(byte >> 4)),
            HEX.get(usize::from(byte & 0x0f)),
        ) {
            out.push(char::from(hi));
            out.push(char::from(lo));
        }
    }
    out
}

/// Decompresses a zstd-compressed payload into memory with an upper size guard of 64 MiB.
///
/// # Errors
///
/// Returns [`FuelMapError::Io`] or [`FuelMapError::InvalidCatalog`] on corrupt input or oversize
/// output.
pub fn decompress_zstd(compressed: &[u8]) -> Result<Vec<u8>, FuelMapError> {
    const MAX_DECOMPRESSED_BYTES: u64 = 64 * 1024 * 1024;
    let decoder = zstd::stream::Decoder::new(compressed)?;
    let mut out = Vec::new();
    let mut limited = std::io::Read::take(decoder, MAX_DECOMPRESSED_BYTES + 1);
    std::io::Read::read_to_end(&mut limited, &mut out)?;
    if out.len() as u64 > MAX_DECOMPRESSED_BYTES {
        return Err(FuelMapError::InvalidCatalog(
            "decompressed snapshot exceeded 64 MiB limit".to_owned(),
        ));
    }
    Ok(out)
}

/// Verifies `compressed` against `manifest.sha256`, decompresses, runs `PRAGMA quick_check`,
/// verifies non-empty station rows, and atomically replaces `target_sqlite_path`.
///
/// On any failure, the previous file at `target_sqlite_path` is left untouched.
///
/// # Errors
///
/// Returns [`FuelMapError::ChecksumMismatch`], [`FuelMapError::InvalidCatalog`], or I/O errors.
pub fn atomic_install_compressed_snapshot(
    compressed: &[u8],
    manifest: &CatalogManifest,
    target_sqlite_path: &Path,
) -> Result<(), FuelMapError> {
    let actual_sha = compute_sha256_hex(compressed);
    if actual_sha != manifest.sha256.to_ascii_lowercase() {
        return Err(FuelMapError::ChecksumMismatch {
            expected: manifest.sha256.clone(),
            actual: actual_sha,
        });
    }
    let sqlite_bytes = decompress_zstd(compressed)?;
    let parent = target_sqlite_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp_path = parent.join(format!(".stations-tmp-{}.sqlite", uuid::Uuid::new_v4()));
    let write_res = (|| -> Result<(), FuelMapError> {
        fs::write(&tmp_path, &sqlite_bytes)?;
        let conn = Connection::open_with_flags(
            &tmp_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let check: String = conn.query_row("PRAGMA quick_check;", [], |r| r.get(0))?;
        if check != "ok" {
            return Err(FuelMapError::InvalidCatalog(format!(
                "quick_check failed: {check}"
            )));
        }
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM stations;", [], |r| r.get(0))?;
        if count <= 0 {
            return Err(FuelMapError::InvalidCatalog(
                "snapshot contains zero stations".to_owned(),
            ));
        }
        drop(conn);
        fs::rename(&tmp_path, target_sqlite_path)?;
        Ok(())
    })();
    if write_res.is_err() {
        drop(fs::remove_file(&tmp_path));
    }
    write_res
}
