//! Device-local `offline_packs` and `local_preferences` tables inside `user.sqlite`.

use std::fs;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use super::UserStore;
use crate::error::FuelMapError;
use crate::model::GeoBounds;
use crate::nav::NavApp;
use crate::offline::{InstalledOfflinePack, OfflinePackKind};

const PREF_PREFERRED_NAV_APP: &str = "preferred_nav_app";

const LOCAL_TABLES_SQL: &str = "
    CREATE TABLE IF NOT EXISTS offline_packs (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        kind TEXT NOT NULL,
        region_code TEXT NOT NULL,
        bounds_json TEXT,
        min_zoom INTEGER NOT NULL,
        max_zoom INTEGER NOT NULL,
        local_path TEXT NOT NULL,
        sha256 TEXT NOT NULL,
        byte_size INTEGER NOT NULL,
        installed_at TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS local_preferences (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
";

pub(super) fn init_local_tables(conn: &Connection) -> Result<(), FuelMapError> {
    conn.execute_batch(LOCAL_TABLES_SQL)?;
    Ok(())
}

fn row_to_pack(row: &rusqlite::Row<'_>) -> Result<InstalledOfflinePack, rusqlite::Error> {
    let kind_raw: String = row.get(2)?;
    let bounds_raw: Option<String> = row.get(4)?;
    let bounds = bounds_raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<GeoBounds>(s).ok());
    let byte_size_i64: i64 = row.get(9)?;
    Ok(InstalledOfflinePack {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: OfflinePackKind::from_code(&kind_raw).unwrap_or(OfflinePackKind::RegionalTopoDem),
        region_code: row.get(3)?,
        bounds,
        min_zoom: row.get::<_, u8>(5)?,
        max_zoom: row.get::<_, u8>(6)?,
        local_path: row.get(7)?,
        sha256: row.get(8)?,
        byte_size: byte_size_i64.max(0) as u64,
        installed_at: row.get(10)?,
    })
}

impl UserStore {
    /// Persists metadata for an installed offline pack inside device-local `user.sqlite`.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] on JSON encoding or SQLite write failure.
    pub fn record_offline_pack(&self, pack: &InstalledOfflinePack) -> Result<(), FuelMapError> {
        let bounds_json = match pack.bounds {
            Some(b) => Some(serde_json::to_string(&b)?),
            None => None,
        };
        let byte_size_i64 = i64::try_from(pack.byte_size)
            .map_err(|_| FuelMapError::InvalidInput("byte_size exceeds i64::MAX".to_owned()))?;
        self.conn.execute(
            "INSERT INTO offline_packs (
                id, name, kind, region_code, bounds_json, min_zoom, max_zoom,
                local_path, sha256, byte_size, installed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                kind = excluded.kind,
                region_code = excluded.region_code,
                bounds_json = excluded.bounds_json,
                min_zoom = excluded.min_zoom,
                max_zoom = excluded.max_zoom,
                local_path = excluded.local_path,
                sha256 = excluded.sha256,
                byte_size = excluded.byte_size,
                installed_at = excluded.installed_at",
            params![
                pack.id,
                pack.name,
                pack.kind.code(),
                pack.region_code,
                bounds_json,
                pack.min_zoom,
                pack.max_zoom,
                pack.local_path,
                pack.sha256,
                byte_size_i64,
                pack.installed_at,
            ],
        )?;
        Ok(())
    }

    /// Lists all device-local installed offline packs ordered by installation ID.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Sqlite`] on query failure.
    pub fn list_offline_packs(&self) -> Result<Vec<InstalledOfflinePack>, FuelMapError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, kind, region_code, bounds_json, min_zoom, max_zoom,
                    local_path, sha256, byte_size, installed_at
             FROM offline_packs ORDER BY id",
        )?;
        let rows = stmt.query_map([], row_to_pack)?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    /// Removes the `offline_packs` DB row and deletes its local file if present.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Sqlite`] on DB query or delete failure.
    pub fn remove_offline_pack(
        &self,
        pack_id: &str,
    ) -> Result<Option<InstalledOfflinePack>, FuelMapError> {
        let existing: Option<InstalledOfflinePack> = self
            .conn
            .query_row(
                "SELECT id, name, kind, region_code, bounds_json, min_zoom, max_zoom,
                        local_path, sha256, byte_size, installed_at
                 FROM offline_packs WHERE id = ?1",
                params![pack_id],
                row_to_pack,
            )
            .optional()?;
        if let Some(ref pack) = existing {
            self.conn
                .execute("DELETE FROM offline_packs WHERE id = ?1", params![pack_id])?;
            let path = Path::new(&pack.local_path);
            if path.exists() {
                drop(fs::remove_file(path));
            }
        }
        Ok(existing)
    }

    /// Stores or clears the user's preferred external turn-by-turn navigation app.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Sqlite`] on write failure.
    pub fn set_preferred_nav_app(&self, app: Option<NavApp>) -> Result<(), FuelMapError> {
        match app {
            Some(choice) => {
                self.conn.execute(
                    "INSERT INTO local_preferences (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![PREF_PREFERRED_NAV_APP, choice.code()],
                )?;
            }
            None => {
                self.conn.execute(
                    "DELETE FROM local_preferences WHERE key = ?1",
                    params![PREF_PREFERRED_NAV_APP],
                )?;
            }
        }
        Ok(())
    }

    /// Reads the user's preferred external turn-by-turn navigation app, if configured.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Sqlite`] on read failure.
    pub fn preferred_nav_app(&self) -> Result<Option<NavApp>, FuelMapError> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM local_preferences WHERE key = ?1",
                params![PREF_PREFERRED_NAV_APP],
                |r| r.get(0),
            )
            .optional()?;
        Ok(raw.as_deref().and_then(NavApp::from_code))
    }
}
