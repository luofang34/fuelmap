//! UniFFI value records, enums, and error types exposed by `fuelmap-ffi`.

mod convert;
mod mobility;
mod ui_shared;

pub use mobility::*;
pub use ui_shared::*;

use std::collections::HashMap;

use thiserror::Error;

/// Error returned across the UniFFI `fuelmap-ffi` boundary.
#[derive(Debug, Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum FuelMapFfiError {
    /// Core domain, SQLite, snapshot, CRDT, or crypto failure.
    #[error("{message}")]
    Core {
        /// Human-readable error message.
        message: String,
    },
    /// Internal synchronization lock was poisoned.
    #[error("engine lock poisoned")]
    Lock,
}

/// Supported alternative fuel categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiFuelType {
    /// High-blend ethanol flex fuel (E51–E83).
    E85,
    /// Unleaded 88 / E15 blend.
    E15,
    /// Mid-level ethanol / blender pump stations (E20–E50+).
    E50,
    /// Biodiesel (B20+).
    Biodiesel,
    /// Renewable Diesel (R20+).
    RenewableDiesel,
    /// Compressed Natural Gas.
    Cng,
    /// Propane / LPG.
    Lpg,
    /// Liquefied Natural Gas.
    Lng,
    /// Hydrogen.
    Hydrogen,
    /// Electric charging.
    Electric,
}

/// Station operational status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiStationStatus {
    /// Open and dispensing fuel.
    Available,
    /// Temporarily closed or out of fuel.
    TemporarilyUnavailable,
    /// Announced or under construction.
    Planned,
    /// Permanently closed.
    Closed,
}

/// Public vs. private fleet access classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiAccessType {
    /// General public access.
    Public,
    /// Private fleet or cardholder access only.
    Private,
}

/// Provenance and verification tier for a station record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiDataSource {
    /// DOE / NLR AFDC base feed.
    Afdc,
    /// OpenStreetMap enrichment.
    Osm,
    /// Community submission reviewed via PR.
    CommunityVerified,
    /// Unreviewed community report.
    CommunityReported,
}

/// Visual theme for generated MapLibre styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiMapTheme {
    /// Bright daytime theme.
    Light,
    /// Low-glare nighttime theme.
    Dark,
}

/// Vector tile basemap source backing the style JSON.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiBasemapSource {
    /// Online OpenFreeMap tiles with HTTP cache.
    OpenFreeMap,
    /// Local or remote `pmtiles://` archive URI.
    PmTiles {
        /// Archive URI (`pmtiles://` prefix added if omitted).
        uri: String,
    },
    /// Omit vector basemap source (offline topo-only relief mode).
    None,
}

/// Single fuel offer available at a station.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FfiFuelOffer {
    /// Fuel type.
    pub fuel: FfiFuelType,
    /// Whether this offer includes a mid-level blender pump.
    pub blender_pump: bool,
    /// Extra blend summary (e.g., `"E15, E30-E35"`, `"B20"`, `"R99"`).
    pub blend_summary: Option<String>,
    /// Optional community-tested ethanol percentage.
    pub tested_e_pct: Option<u8>,
}

/// Normalized station record exposed to Swift and Kotlin.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FfiStation {
    /// Stable canonical identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Latitude in WGS84 degrees.
    pub latitude: f64,
    /// Longitude in WGS84 degrees.
    pub longitude: f64,
    /// Street address if available.
    pub street_address: Option<String>,
    /// City if available.
    pub city: Option<String>,
    /// State or province code if available.
    pub state: Option<String>,
    /// Postal code if available.
    pub zip: Option<String>,
    /// ISO country code (`"US"` or `"CA"`).
    pub country: String,
    /// Operating hours description.
    pub hours: Option<String>,
    /// Public telephone number.
    pub phone: Option<String>,
    /// Accepted payment cards string.
    pub cards_accepted: Option<String>,
    /// Available fuel offers.
    pub fuels: Vec<FfiFuelOffer>,
    /// Operational status.
    pub status: FfiStationStatus,
    /// Public/private access.
    pub access: FfiAccessType,
    /// Provenance tier.
    pub source: FfiDataSource,
    /// Optional status/community note.
    pub status_note: Option<String>,
    /// Last updated timestamp string.
    pub updated_at: Option<String>,
}

/// Station paired with great-circle distance in kilometers.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FfiStationDistance {
    /// Station record.
    pub station: FfiStation,
    /// Distance from query coordinate in kilometers.
    pub distance_km: f64,
}

/// Axis-aligned WGS84 bounding box.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct FfiGeoBounds {
    /// Southern latitude.
    pub south: f64,
    /// Western longitude.
    pub west: f64,
    /// Northern latitude.
    pub north: f64,
    /// Eastern longitude.
    pub east: f64,
}

/// Multi-fuel and attribute filter criteria.
#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct FfiStationFilter {
    /// Fuel types to include (empty matches all).
    pub fuel_types: Vec<FfiFuelType>,
    /// Require public access.
    pub public_only: bool,
    /// Require available status.
    pub available_only: bool,
    /// Require 24-hour operation heuristic.
    pub open_24h_only: bool,
    /// Require mid-level ethanol blender pump.
    pub blender_pump_only: bool,
    /// Optional case-insensitive text search query.
    pub search_query: Option<String>,
}

/// Inputs for ethanol blend calculation.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct FfiBlendInput {
    /// Total tank capacity in gallons.
    pub tank_gallons: f64,
    /// Current fuel volume in gallons.
    pub current_gallons: f64,
    /// Current tank ethanol percentage (`0..=100`).
    pub current_e_pct: f64,
    /// Target ethanol percentage (`0..=100`).
    pub target_e_pct: f64,
    /// Pump E85 ethanol percentage (`0..=100`).
    pub e85_pump_e_pct: f64,
    /// Base gasoline ethanol percentage (`0..=100`).
    pub base_gas_e_pct: f64,
}

/// Result of ethanol blend calculation.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct FfiBlendPlan {
    /// Gallons of E85 to add.
    pub add_e85_gallons: f64,
    /// Gallons of base pump gas to add.
    pub add_base_gas_gallons: f64,
    /// Total resulting fuel volume in tank.
    pub final_gallons: f64,
    /// Resulting ethanol percentage achieved.
    pub achieved_e_pct: f64,
    /// `true` if target could not be hit exactly without draining fuel first.
    pub clamped: bool,
}

/// Procedural straight-alpha RGBA8 sprite ready for `MapController.addImageRgba8`.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FfiPinSprite {
    /// Image identifier.
    pub id: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Scale factor.
    pub pixel_ratio: f32,
    /// Packed RGBA8 pixels.
    pub rgba: Vec<u8>,
}

/// Synced favorite station record.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FfiFavorite {
    /// Canonical station ID.
    pub station_id: String,
    /// RFC 3339 timestamp added.
    pub added_at: String,
}

/// Synced per-station personal note.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FfiStationNote {
    /// Canonical station ID.
    pub station_id: String,
    /// User note text.
    pub note: String,
    /// Optional tested ethanol percentage (`0..=100`).
    pub tested_e_pct: Option<u8>,
    /// RFC 3339 update timestamp.
    pub updated_at: String,
}

/// Synced vehicle blend preset.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FfiVehicleProfile {
    /// Stable profile identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Tank capacity in gallons.
    pub tank_gallons: f64,
    /// Target ethanol blend percentage.
    pub target_e_pct: f64,
    /// Default E85 pump percentage assumption.
    pub default_e85_pct: f64,
}

/// Snapshot manifest metadata returned after verifying and installing a snapshot.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FfiManifest {
    /// Schema version.
    pub schema_version: u32,
    /// RFC 3339 generation timestamp.
    pub generated_at: String,
    /// Expected SHA-256 hex digest.
    pub sha256: String,
    /// Compressed byte size.
    pub byte_size: u64,
    /// Total station count.
    pub total_stations: u64,
    /// Per-fuel counts keyed by fuel code.
    pub counts: HashMap<String, u64>,
    /// Relative or full archive URL.
    pub data_url: String,
}
