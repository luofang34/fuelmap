//! SQLite snapshot writer producing indexed `stations.sqlite`, `.sqlite.zst`, and manifest JSON.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use chrono::Utc;
use rusqlite::{Connection, params};

use crate::catalog::sync::compute_sha256_hex;
use crate::error::FuelMapError;
use crate::model::{CatalogManifest, Station};

/// Current catalog SQLite schema version.
pub const CATALOG_SCHEMA_VERSION: u32 = 1;

const SCHEMA_SQL: &str = "
    CREATE TABLE meta (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE stations (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        latitude REAL NOT NULL,
        longitude REAL NOT NULL,
        street_address TEXT,
        city TEXT,
        state TEXT,
        zip TEXT,
        country TEXT NOT NULL,
        hours TEXT,
        phone TEXT,
        cards_accepted TEXT,
        status TEXT NOT NULL,
        access TEXT NOT NULL,
        source TEXT NOT NULL,
        status_note TEXT,
        updated_at TEXT
    );
    CREATE TABLE station_fuels (
        station_id TEXT NOT NULL,
        fuel_code TEXT NOT NULL,
        metadata_json TEXT NOT NULL,
        FOREIGN KEY (station_id) REFERENCES stations(id) ON DELETE CASCADE
    );
    CREATE INDEX idx_stations_lat_lon ON stations (latitude, longitude);
    CREATE INDEX idx_station_fuels_code ON station_fuels (fuel_code);
    CREATE INDEX idx_station_fuels_station ON station_fuels (station_id);
";

/// Writes normalized stations to an indexed SQLite snapshot plus optional zstd archive & manifest.
pub struct CatalogWriter;

impl CatalogWriter {
    /// Writes `stations` to `sqlite_path` (replacing any existing file) and returns the manifest
    /// metadata computed for an uncompressed SQLite file.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] if the database cannot be created or written.
    pub fn write_sqlite(
        sqlite_path: &Path,
        stations: &[Station],
        generated_at: Option<&str>,
    ) -> Result<CatalogManifest, FuelMapError> {
        if let Some(parent) = sqlite_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        if sqlite_path.exists() {
            fs::remove_file(sqlite_path)?;
        }
        let mut conn = Connection::open(sqlite_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF; PRAGMA foreign_keys = ON;",
        )?;
        conn.execute_batch(SCHEMA_SQL)?;

        let timestamp = generated_at
            .map(str::to_owned)
            .unwrap_or_else(|| Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        let counts = write_rows(&mut conn, stations, &timestamp)?;
        conn.execute_batch("VACUUM; ANALYZE;")?;
        drop(conn);

        let bytes = fs::read(sqlite_path)?;
        Ok(CatalogManifest {
            schema_version: CATALOG_SCHEMA_VERSION,
            generated_at: timestamp,
            sha256: compute_sha256_hex(&bytes),
            byte_size: bytes.len() as u64,
            total_stations: stations.len() as u64,
            counts,
            data_url: "stations.sqlite".to_owned(),
        })
    }

    /// Writes `stations.sqlite`, compresses to `stations.sqlite.zst` (zstd level 11), and writes
    /// `manifest.json` referencing the compressed archive inside `output_dir`.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on I/O, SQLite, compression, or serialization failure.
    pub fn write_bundle(
        output_dir: &Path,
        stations: &[Station],
        generated_at: Option<&str>,
    ) -> Result<CatalogManifest, FuelMapError> {
        fs::create_dir_all(output_dir)?;
        let sqlite_path = output_dir.join("stations.sqlite");
        let zst_path = output_dir.join("stations.sqlite.zst");
        let manifest_path = output_dir.join("manifest.json");

        let mut manifest = Self::write_sqlite(&sqlite_path, stations, generated_at)?;
        let raw = fs::read(&sqlite_path)?;
        let compressed = zstd::bulk::compress(&raw, 11)?;
        fs::write(&zst_path, &compressed)?;

        manifest.sha256 = compute_sha256_hex(&compressed);
        manifest.byte_size = compressed.len() as u64;
        manifest.data_url = "stations.sqlite.zst".to_owned();

        let manifest_json = serde_json::to_string_pretty(&manifest)?;
        fs::write(&manifest_path, manifest_json)?;
        Ok(manifest)
    }
}

fn write_rows(
    conn: &mut Connection,
    stations: &[Station],
    generated_at: &str,
) -> Result<BTreeMap<String, u64>, FuelMapError> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO meta (key, value) VALUES ('schema_version', ?1)",
        params![CATALOG_SCHEMA_VERSION.to_string()],
    )?;
    tx.execute(
        "INSERT INTO meta (key, value) VALUES ('generated_at', ?1)",
        params![generated_at],
    )?;

    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    {
        let mut st_stmt = tx.prepare(
            "INSERT INTO stations (
                id, name, latitude, longitude, street_address, city, state, zip, country,
                hours, phone, cards_accepted, status, access, source, status_note, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        )?;
        let mut fuel_stmt = tx.prepare(
            "INSERT INTO station_fuels (station_id, fuel_code, metadata_json) VALUES (?1, ?2, ?3)",
        )?;

        for st in stations {
            st_stmt.execute(params![
                st.id,
                st.name,
                st.latitude,
                st.longitude,
                st.street_address,
                st.city,
                st.state,
                st.zip,
                st.country,
                st.hours,
                st.phone,
                st.cards_accepted,
                st.status.as_str(),
                st.access.as_str(),
                st.source.as_str(),
                st.status_note,
                st.updated_at,
            ])?;
            for offer in &st.fuels {
                let code = offer.fuel.code();
                let meta_json = serde_json::to_string(&offer.metadata)?;
                fuel_stmt.execute(params![st.id, code, meta_json])?;
                *counts.entry(code.to_owned()).or_insert(0) += 1;
            }
        }
    }
    tx.commit()?;
    Ok(counts)
}
