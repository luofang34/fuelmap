//! Split `user.sqlite` store backed by Loro CRDT docs and compatible with `sokoly-cloud/doc-sync`.

mod e2ee;
#[cfg(feature = "native")]
mod local_state;
mod sync_wire;

#[cfg(feature = "native")]
use std::path::Path;

#[cfg(feature = "native")]
use base64::Engine as _;
#[cfg(feature = "native")]
use base64::engine::general_purpose::STANDARD;
#[cfg(feature = "native")]
use chrono::Utc;
#[cfg(feature = "native")]
use loro::{ExportMode, LoroDoc, LoroValue};
#[cfg(feature = "native")]
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[cfg(feature = "native")]
use crate::error::FuelMapError;

pub use e2ee::{E2eeKeyMaterial, EnvelopeKind};
pub use sync_wire::{SyncOpWire, SyncPullWire, SyncPushWire, SyncServerOpWire};

/// Namespaced Loro document for favorite stations.
pub const DOC_FAVORITES: &str = "fuelmap:favorites";
/// Namespaced Loro document for personal per-station notes and tested E%.
pub const DOC_NOTES: &str = "fuelmap:notes";
/// Namespaced Loro document for saved vehicle blend presets.
pub const DOC_VEHICLES: &str = "fuelmap:vehicles";

#[cfg(feature = "native")]
const USER_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS loro_snapshots (
        doc_id TEXT PRIMARY KEY,
        snapshot BLOB NOT NULL,
        updated_utc TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS loro_pending_ops (
        doc_id TEXT NOT NULL,
        op_id TEXT NOT NULL,
        payload BLOB NOT NULL,
        created_utc TEXT NOT NULL,
        PRIMARY KEY (doc_id, op_id)
    );
    CREATE TABLE IF NOT EXISTS loro_sync_cursor (
        doc_id TEXT PRIMARY KEY,
        server_seq INTEGER NOT NULL,
        etag TEXT
    );
";

/// Favorite station entry synced across devices via Loro CRDT.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteEntry {
    /// Canonical station ID (`"afdc:12345"`, `"community:<uuid>"`, etc.).
    pub station_id: String,
    /// RFC 3339 timestamp when added.
    pub added_at: String,
}

/// Personal per-station note synced across devices via Loro CRDT.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationNote {
    /// Canonical station ID.
    pub station_id: String,
    /// Free-form personal note (e.g., pump number, access tips).
    pub note: String,
    /// Optional user-tested ethanol percentage (`0..=100`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tested_e_pct: Option<u8>,
    /// RFC 3339 timestamp when updated.
    pub updated_at: String,
}

/// Saved vehicle blend preset synced across devices via Loro CRDT.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VehicleProfile {
    /// Stable profile identifier.
    pub id: String,
    /// Display name (e.g., `"GR86 E50"`).
    pub name: String,
    /// Tank capacity in U.S. gallons.
    pub tank_gallons: f64,
    /// Desired target ethanol blend percentage.
    pub target_e_pct: f64,
    /// Assumed pump E85 percentage.
    pub default_e85_pct: f64,
}

/// Local offline-first user database storing Loro CRDT snapshots, pending ops, and sync cursors.
///
/// Kept strictly separate from the replaceable read-only `stations.sqlite` catalog.
#[cfg(feature = "native")]
pub struct UserStore {
    conn: Connection,
}

#[cfg(feature = "native")]
impl UserStore {
    /// Opens (or initializes) `user.sqlite` at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Sqlite`] if the file cannot be opened or initialized.
    pub fn open(path: &Path) -> Result<Self, FuelMapError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        conn.execute_batch(USER_SCHEMA)?;
        local_state::init_local_tables(&conn)?;
        Ok(Self { conn })
    }

    /// Creates an in-memory `UserStore` for unit testing.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Sqlite`] on schema initialization failure.
    pub fn open_in_memory() -> Result<Self, FuelMapError> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(USER_SCHEMA)?;
        local_state::init_local_tables(&conn)?;
        Ok(Self { conn })
    }

    /// Toggles a station favorite and returns its new favorited state (`true` if now saved).
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on Loro or SQLite failure.
    pub fn toggle_favorite(&self, station_id: &str) -> Result<bool, FuelMapError> {
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let doc = self.load_doc(DOC_FAVORITES)?;
        let before = doc.oplog_vv();
        let map = doc.get_map("entries");
        let is_now_fav = match map.get(station_id) {
            Some(existing) if existing.get_deep_value() != LoroValue::Null => {
                map.delete(station_id)
                    .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
                false
            }
            _ => {
                let entry = FavoriteEntry {
                    station_id: station_id.to_owned(),
                    added_at: now.clone(),
                };
                let json = serde_json::to_string(&entry)?;
                map.insert(station_id, json)
                    .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
                true
            }
        };
        self.commit_doc(DOC_FAVORITES, &doc, &before, &now)?;
        Ok(is_now_fav)
    }

    /// Lists all favorited stations stored in the local Loro CRDT doc.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on read or decode failure.
    pub fn list_favorites(&self) -> Result<Vec<FavoriteEntry>, FuelMapError> {
        self.list_json_entries(DOC_FAVORITES)
    }

    /// Saves or updates a personal note for `station_id`.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on Loro or SQLite failure.
    pub fn set_station_note(
        &self,
        station_id: &str,
        note: &str,
        tested_e_pct: Option<u8>,
    ) -> Result<StationNote, FuelMapError> {
        if let Some(pct) = tested_e_pct
            && pct > 100
        {
            return Err(FuelMapError::InvalidInput(
                "tested_e_pct must be within 0..=100".to_owned(),
            ));
        }
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let record = StationNote {
            station_id: station_id.to_owned(),
            note: note.to_owned(),
            tested_e_pct,
            updated_at: now.clone(),
        };
        self.put_json_entry(DOC_NOTES, station_id, &record, &now)?;
        Ok(record)
    }

    /// Reads the personal note for `station_id`, if any.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on read or decode failure.
    pub fn get_station_note(&self, station_id: &str) -> Result<Option<StationNote>, FuelMapError> {
        let doc = self.load_doc(DOC_NOTES)?;
        let map = doc.get_map("entries");
        let Some(val) = map.get(station_id) else {
            return Ok(None);
        };
        let deep = val.get_deep_value();
        let LoroValue::String(raw) = deep else {
            return Ok(None);
        };
        let parsed: StationNote = serde_json::from_str(raw.as_str())?;
        Ok(Some(parsed))
    }

    /// Inserts or updates a saved vehicle blend preset.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on Loro or SQLite failure.
    pub fn upsert_vehicle(&self, profile: &VehicleProfile) -> Result<(), FuelMapError> {
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        self.put_json_entry(DOC_VEHICLES, &profile.id, profile, &now)
    }

    /// Lists all saved vehicle blend presets.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on read or decode failure.
    pub fn list_vehicles(&self) -> Result<Vec<VehicleProfile>, FuelMapError> {
        self.list_json_entries(DOC_VEHICLES)
    }

    /// Builds an encrypted [`SyncPushWire`] payload ready for `POST /v1/sync/docs/{doc_id}`.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on Loro, SQLite, or encryption failure.
    pub fn build_encrypted_push(
        &self,
        user_id: &str,
        doc_id: &str,
        keys: &E2eeKeyMaterial,
        include_snapshot: bool,
    ) -> Result<SyncPushWire, FuelMapError> {
        let since_seq: u64 = self
            .conn
            .query_row(
                "SELECT server_seq FROM loro_sync_cursor WHERE doc_id = ?1",
                params![doc_id],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .map_or(0, |seq| seq.max(0) as u64);
        let mut stmt = self.conn.prepare(
            "SELECT op_id, payload FROM loro_pending_ops WHERE doc_id = ?1 ORDER BY rowid",
        )?;
        let rows = stmt.query_map(params![doc_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
        })?;
        let mut ops = Vec::new();
        for item in rows {
            let (op_id, plain_delta) = item?;
            let env = keys.encrypt(user_id, doc_id, EnvelopeKind::Op, &plain_delta)?;
            ops.push(SyncOpWire {
                op_id,
                payload_b64: STANDARD.encode(env),
            });
        }
        let compact_snapshot_b64 = if include_snapshot {
            let doc = self.load_doc(doc_id)?;
            let snap = doc
                .export(ExportMode::Snapshot)
                .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
            let env = keys.encrypt(user_id, doc_id, EnvelopeKind::Snapshot, &snap)?;
            Some(STANDARD.encode(env))
        } else {
            None
        };
        Ok(SyncPushWire {
            doc_id: doc_id.to_owned(),
            since_seq,
            ops,
            compact_snapshot_b64,
        })
    }

    /// Decrypts and merges a [`SyncPullWire`] response into local Loro state and clears acked ops.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on base64, decryption, Loro import, or SQLite failure.
    pub fn apply_encrypted_pull(
        &self,
        user_id: &str,
        pull: &SyncPullWire,
        keys: &E2eeKeyMaterial,
    ) -> Result<(), FuelMapError> {
        let doc = self.load_doc(&pull.doc_id)?;
        if let Some(snap_b64) = &pull.snapshot_b64 {
            let env = STANDARD
                .decode(snap_b64)
                .map_err(|e| FuelMapError::Crypto(format!("base64 snapshot: {e}")))?;
            let plain = keys.decrypt(user_id, &pull.doc_id, EnvelopeKind::Snapshot, &env)?;
            doc.import(&plain)
                .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
        }
        for op in &pull.ops {
            let env = STANDARD
                .decode(&op.payload_b64)
                .map_err(|e| FuelMapError::Crypto(format!("base64 op: {e}")))?;
            let plain = keys.decrypt(user_id, &pull.doc_id, EnvelopeKind::Op, &env)?;
            doc.import(&plain)
                .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
            self.conn.execute(
                "DELETE FROM loro_pending_ops WHERE doc_id = ?1 AND op_id = ?2",
                params![pull.doc_id, op.op_id],
            )?;
        }
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let snap = doc
            .export(ExportMode::Snapshot)
            .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
        self.conn.execute(
            "INSERT INTO loro_snapshots (doc_id, snapshot, updated_utc) VALUES (?1, ?2, ?3)
             ON CONFLICT(doc_id) DO UPDATE SET snapshot = excluded.snapshot, updated_utc = excluded.updated_utc",
            params![pull.doc_id, snap, now],
        )?;
        let seq_i64 = i64::try_from(pull.server_seq)
            .map_err(|_| FuelMapError::InvalidInput("server_seq exceeds i64::MAX".to_owned()))?;
        self.conn.execute(
            "INSERT INTO loro_sync_cursor (doc_id, server_seq, etag) VALUES (?1, ?2, ?3)
             ON CONFLICT(doc_id) DO UPDATE SET server_seq = excluded.server_seq, etag = excluded.etag",
            params![pull.doc_id, seq_i64, pull.etag],
        )?;
        Ok(())
    }

    fn load_doc(&self, doc_id: &str) -> Result<LoroDoc, FuelMapError> {
        let doc = LoroDoc::new();
        let snap: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT snapshot FROM loro_snapshots WHERE doc_id = ?1",
                params![doc_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(bytes) = snap
            && !bytes.is_empty()
        {
            doc.import(&bytes)
                .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
        }
        Ok(doc)
    }

    fn put_json_entry<T: Serialize>(
        &self,
        doc_id: &str,
        key: &str,
        value: &T,
        now: &str,
    ) -> Result<(), FuelMapError> {
        let doc = self.load_doc(doc_id)?;
        let before = doc.oplog_vv();
        let map = doc.get_map("entries");
        let encoded = serde_json::to_string(value)?;
        map.insert(key, encoded)
            .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
        self.commit_doc(doc_id, &doc, &before, now)
    }

    fn list_json_entries<T: for<'de> Deserialize<'de>>(
        &self,
        doc_id: &str,
    ) -> Result<Vec<T>, FuelMapError> {
        let doc = self.load_doc(doc_id)?;
        let map = doc.get_map("entries");
        let mut out = Vec::new();
        map.for_each(|_k, val| {
            if let LoroValue::String(raw) = val.get_deep_value()
                && let Ok(parsed) = serde_json::from_str::<T>(raw.as_str())
            {
                out.push(parsed);
            }
        });
        Ok(out)
    }

    fn commit_doc(
        &self,
        doc_id: &str,
        doc: &LoroDoc,
        before_vv: &loro::VersionVector,
        now: &str,
    ) -> Result<(), FuelMapError> {
        doc.commit();
        let delta = doc
            .export(ExportMode::updates(before_vv))
            .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
        let snapshot = doc
            .export(ExportMode::Snapshot)
            .map_err(|e| FuelMapError::Crdt(e.to_string()))?;
        let op_id = uuid::Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO loro_snapshots (doc_id, snapshot, updated_utc) VALUES (?1, ?2, ?3)
             ON CONFLICT(doc_id) DO UPDATE SET snapshot = excluded.snapshot, updated_utc = excluded.updated_utc",
            params![doc_id, snapshot, now],
        )?;
        self.conn.execute(
            "INSERT INTO loro_pending_ops (doc_id, op_id, payload, created_utc) VALUES (?1, ?2, ?3, ?4)",
            params![doc_id, op_id, delta, now],
        )?;
        Ok(())
    }
}
