//! SHA-256 and PMTiles v3 verified atomic installation for offline packs.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use chrono::{SecondsFormat, Utc};

use super::{InstalledOfflinePack, OfflinePackDescriptor, OfflinePackKind};
use crate::catalog::compute_sha256_hex;
use crate::error::FuelMapError;

const MAX_PACK_ID_LEN: usize = 64;
const PMTILES_HEADER_LEN: usize = 127;

fn validate_pack_id(id: &str) -> Result<(), FuelMapError> {
    if id.is_empty() || id.len() > MAX_PACK_ID_LEN {
        return Err(FuelMapError::InvalidInput(format!(
            "offline pack id length must be 1..={MAX_PACK_ID_LEN}"
        )));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(FuelMapError::InvalidInput(
            "offline pack id must contain only ASCII alphanumeric, '-', or '_'".to_owned(),
        ));
    }
    Ok(())
}

fn validate_pmtiles_v3(bytes: &[u8]) -> Result<(), FuelMapError> {
    let magic = bytes.get(0..7);
    let version = bytes.get(7).copied();
    if bytes.len() < PMTILES_HEADER_LEN
        || magic != Some(b"PMTiles".as_slice())
        || version != Some(3)
    {
        return Err(FuelMapError::InvalidInput(
            "offline tile pack is not a valid PMTiles v3 archive".to_owned(),
        ));
    }
    Ok(())
}

/// Validates checksum, byte size, and PMTiles v3 magic header, then atomically writes `bytes`
/// into `packs_dir/<id>.<ext>` and returns the persisted [`InstalledOfflinePack`] metadata.
///
/// # Errors
///
/// Returns [`FuelMapError`] if the pack ID is unsafe, checksum or byte size mismatches, PMTiles
/// v3 validation fails, or filesystem writes fail.
pub fn atomic_install_offline_pack(
    bytes: &[u8],
    descriptor: &OfflinePackDescriptor,
    packs_dir: &Path,
) -> Result<InstalledOfflinePack, FuelMapError> {
    validate_pack_id(&descriptor.id)?;

    let actual_len = bytes.len() as u64;
    if actual_len != descriptor.byte_size {
        return Err(FuelMapError::InvalidInput(format!(
            "offline pack size mismatch: expected {}, got {actual_len}",
            descriptor.byte_size
        )));
    }

    let expected_sha = descriptor.sha256.to_ascii_lowercase();
    let actual_sha = compute_sha256_hex(bytes);
    if actual_sha != expected_sha {
        return Err(FuelMapError::ChecksumMismatch {
            expected: expected_sha,
            actual: actual_sha,
        });
    }

    if matches!(
        descriptor.kind,
        OfflinePackKind::WorldBasemap
            | OfflinePackKind::RegionalTopoDem
            | OfflinePackKind::RegionalVector
    ) {
        validate_pmtiles_v3(bytes)?;
    }

    fs::create_dir_all(packs_dir)?;
    let ext = match descriptor.kind {
        OfflinePackKind::WorldBasemap
        | OfflinePackKind::RegionalTopoDem
        | OfflinePackKind::RegionalVector => "pmtiles",
        OfflinePackKind::Glyphs | OfflinePackKind::RoutingGraph => "pack",
    };
    let tmp_path = packs_dir.join(format!(".{}.tmp", descriptor.id));
    let final_path = packs_dir.join(format!("{}.{ext}", descriptor.id));

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        drop(fs::remove_file(&tmp_path));
        return Err(FuelMapError::Io(err));
    }

    if let Err(err) = fs::rename(&tmp_path, &final_path) {
        drop(fs::remove_file(&tmp_path));
        return Err(FuelMapError::Io(err));
    }

    Ok(InstalledOfflinePack {
        id: descriptor.id.clone(),
        name: descriptor.name.clone(),
        kind: descriptor.kind,
        region_code: descriptor.region_code.clone(),
        bounds: descriptor.bounds,
        min_zoom: descriptor.min_zoom,
        max_zoom: descriptor.max_zoom,
        local_path: final_path.to_string_lossy().into_owned(),
        sha256: actual_sha,
        byte_size: actual_len,
        installed_at: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
    })
}
