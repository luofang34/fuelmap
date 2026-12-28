//! SQLite + `rstar` station catalog reader, writer, compression, and atomic sync installation.

mod corridor;
#[cfg(feature = "native")]
mod sync;
#[cfg(feature = "native")]
mod writer;

use rstar::{AABB, RTree, RTreeObject};
#[cfg(feature = "native")]
use rusqlite::{Connection, OpenFlags};

#[cfg(feature = "native")]
use crate::error::FuelMapError;
#[cfg(feature = "native")]
use crate::model::{AccessType, DataSource, FuelMetadata, FuelOffer, FuelType, StationStatus};
use crate::model::{GeoBounds, Station, StationFilter};

#[cfg(feature = "native")]
pub use sync::{atomic_install_compressed_snapshot, compute_sha256_hex, decompress_zstd};
#[cfg(feature = "native")]
pub use writer::CatalogWriter;

/// Spatial entry stored inside the in-memory `rstar` R-tree.
#[derive(Clone, Debug)]
struct StationEntry {
    index: usize,
    lon: f64,
    lat: f64,
}

impl RTreeObject for StationEntry {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        AABB::from_point([self.lon, self.lat])
    }
}

/// Read-only offline station catalog backed by SQLite and an in-memory `rstar` R-tree.
pub struct StationCatalog {
    stations: Vec<Station>,
    tree: RTree<StationEntry>,
    schema_version: u32,
    generated_at: Option<String>,
}

impl StationCatalog {
    /// Builds an in-memory spatially indexed catalog directly from normalized station records.
    ///
    /// Works identically on native and `wasm32-unknown-unknown` targets.
    #[must_use]
    pub fn from_stations(
        stations: Vec<Station>,
        schema_version: u32,
        generated_at: Option<String>,
    ) -> Self {
        let entries: Vec<StationEntry> = stations
            .iter()
            .enumerate()
            .map(|(index, st)| StationEntry {
                index,
                lon: st.longitude,
                lat: st.latitude,
            })
            .collect();
        let tree = RTree::bulk_load(entries);
        Self {
            stations,
            tree,
            schema_version,
            generated_at,
        }
    }

    /// Opens a read-only `stations.sqlite` snapshot and indexes all stations in memory.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Sqlite`] or [`FuelMapError::InvalidCatalog`] on schema mismatch
    /// or corrupt station data.
    #[cfg(feature = "native")]
    pub fn open_readonly(path: &std::path::Path) -> Result<Self, FuelMapError> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        Self::from_connection(&conn)
    }

    /// Loads and indexes stations from an existing SQLite connection (used by tests & verification).
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] if tables are missing or rows are malformed.
    #[cfg(feature = "native")]
    pub fn from_connection(conn: &Connection) -> Result<Self, FuelMapError> {
        let schema_version: u32 = conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'schema_version'",
                [],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(1);
        let generated_at: Option<String> = conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'generated_at'",
                [],
                |row| row.get(0),
            )
            .ok();

        let fuels_map = load_fuels(conn)?;
        let stations = load_stations(conn, fuels_map)?;
        Ok(Self::from_stations(stations, schema_version, generated_at))
    }

    /// Schema version stored in the snapshot metadata table.
    #[must_use]
    pub const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// UTC timestamp string when this catalog snapshot was generated, if present.
    #[must_use]
    pub fn generated_at(&self) -> Option<&str> {
        self.generated_at.as_deref()
    }

    /// Total number of indexed stations.
    #[must_use]
    pub fn len(&self) -> usize {
        self.stations.len()
    }

    /// Returns `true` if the catalog contains no stations.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stations.is_empty()
    }

    /// Borrows all loaded stations.
    #[must_use]
    pub fn all_stations(&self) -> &[Station] {
        &self.stations
    }

    /// Looks up a single station by canonical ID.
    #[must_use]
    pub fn get_station(&self, id: &str) -> Option<&Station> {
        self.stations.iter().find(|st| st.id == id)
    }

    /// Queries stations within `bounds` matching `filter`, up to `limit` results.
    #[must_use]
    pub fn query_bbox(
        &self,
        bounds: GeoBounds,
        filter: &StationFilter,
        limit: usize,
    ) -> Vec<&Station> {
        let env = AABB::from_corners([bounds.west, bounds.south], [bounds.east, bounds.north]);
        self.tree
            .locate_in_envelope_intersecting(&env)
            .filter_map(|entry| self.stations.get(entry.index))
            .filter(|st| filter.matches(st))
            .take(limit)
            .collect()
    }

    /// Queries stations within `radius_km` of `(lat, lon)` matching `filter`, sorted nearest first.
    #[must_use]
    pub fn query_nearest(
        &self,
        lat: f64,
        lon: f64,
        radius_km: f64,
        filter: &StationFilter,
        limit: usize,
    ) -> Vec<(&Station, f64)> {
        let lat_delta = (radius_km / 110.574).max(0.01);
        let cos_lat = lat.to_radians().cos().abs().max(0.1);
        let lon_delta = (radius_km / (111.320 * cos_lat)).max(0.01);
        let env = AABB::from_corners(
            [lon - lon_delta, lat - lat_delta],
            [lon + lon_delta, lat + lat_delta],
        );
        let radius_m = radius_km * 1000.0;
        let mut matches: Vec<(&Station, f64)> = self
            .tree
            .locate_in_envelope_intersecting(&env)
            .filter_map(|entry| self.stations.get(entry.index))
            .filter(|st| filter.matches(st))
            .filter_map(|st| {
                let dist_m =
                    crate::community::haversine_meters(lat, lon, st.latitude, st.longitude);
                (dist_m <= radius_m).then_some((st, dist_m / 1000.0))
            })
            .collect();
        matches.sort_by(|a, b| a.1.total_cmp(&b.1));
        matches.truncate(limit);
        matches
    }

    /// Searches all stations matching `filter` (including `filter.search_query`), up to `limit`.
    #[must_use]
    pub fn search(&self, filter: &StationFilter, limit: usize) -> Vec<&Station> {
        self.stations
            .iter()
            .filter(|st| filter.matches(st))
            .take(limit)
            .collect()
    }
}

#[cfg(feature = "native")]
fn load_fuels(
    conn: &Connection,
) -> Result<std::collections::HashMap<String, Vec<FuelOffer>>, FuelMapError> {
    let mut stmt = conn.prepare(
        "SELECT station_id, fuel_code, metadata_json FROM station_fuels ORDER BY station_id, rowid",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut map: std::collections::HashMap<String, Vec<FuelOffer>> =
        std::collections::HashMap::new();
    for item in rows {
        let (station_id, code, meta_raw) = item?;
        let Some(fuel) = FuelType::from_code(&code) else {
            continue;
        };
        let metadata: FuelMetadata = serde_json::from_str(&meta_raw).unwrap_or_default();
        map.entry(station_id)
            .or_default()
            .push(FuelOffer { fuel, metadata });
    }
    Ok(map)
}

#[cfg(feature = "native")]
fn load_stations(
    conn: &Connection,
    mut fuels_map: std::collections::HashMap<String, Vec<FuelOffer>>,
) -> Result<Vec<Station>, FuelMapError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, latitude, longitude, street_address, city, state, zip, country,
                hours, phone, cards_accepted, status, access, source, status_note, updated_at
         FROM stations ORDER BY id",
    )?;
    let rows = stmt.query_map([], |row| {
        let id: String = row.get(0)?;
        let status_raw: String = row.get(12)?;
        let access_raw: String = row.get(13)?;
        let source_raw: String = row.get(14)?;
        Ok(Station {
            name: row.get(1)?,
            latitude: row.get(2)?,
            longitude: row.get(3)?,
            street_address: row.get(4)?,
            city: row.get(5)?,
            state: row.get(6)?,
            zip: row.get(7)?,
            country: row.get(8)?,
            hours: row.get(9)?,
            phone: row.get(10)?,
            cards_accepted: row.get(11)?,
            fuels: Vec::new(),
            status: StationStatus::from_code(&status_raw).unwrap_or(StationStatus::Available),
            access: AccessType::from_code(&access_raw).unwrap_or(AccessType::Public),
            source: DataSource::from_code(&source_raw).unwrap_or(DataSource::Afdc),
            status_note: row.get(15)?,
            updated_at: row.get(16)?,
            id,
        })
    })?;
    let mut stations = Vec::new();
    for item in rows {
        let mut st = item?;
        if let Some(fuels) = fuels_map.remove(&st.id) {
            st.fuels = fuels;
        }
        stations.push(st);
    }
    Ok(stations)
}
