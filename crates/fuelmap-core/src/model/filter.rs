//! Geographic bounding boxes and multi-attribute station filtering predicates.

use serde::{Deserialize, Serialize};

use super::{AccessType, FuelType, Station, StationStatus};

/// Axis-aligned WGS84 geographic bounding box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoBounds {
    /// Southern latitude in degrees.
    pub south: f64,
    /// Western longitude in degrees.
    pub west: f64,
    /// Northern latitude in degrees.
    pub north: f64,
    /// Eastern longitude in degrees.
    pub east: f64,
}

impl GeoBounds {
    /// Creates a new bounding box validating that values are finite and ordered.
    #[must_use]
    pub fn new(south: f64, west: f64, north: f64, east: f64) -> Option<Self> {
        if !south.is_finite() || !west.is_finite() || !north.is_finite() || !east.is_finite() {
            return None;
        }
        if south > north || west > east {
            return None;
        }
        Some(Self {
            south,
            west,
            north,
            east,
        })
    }
}

/// Filter criteria evaluated over offline station records.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationFilter {
    /// Match stations offering at least one of these fuels (empty matches all fuels).
    #[serde(default)]
    pub fuel_types: Vec<FuelType>,
    /// Require [`AccessType::Public`].
    #[serde(default)]
    pub public_only: bool,
    /// Require [`StationStatus::Available`].
    #[serde(default)]
    pub available_only: bool,
    /// Require 24-hour operation heuristic match.
    #[serde(default)]
    pub open_24h_only: bool,
    /// Require a mid-level ethanol blender pump (`E50` or `blender_pump = true`).
    #[serde(default)]
    pub blender_pump_only: bool,
    /// Optional case-insensitive text query matching name, street, city, state, or ZIP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_query: Option<String>,
}

impl StationFilter {
    /// Evaluates whether `station` satisfies every active constraint in this filter.
    #[must_use]
    pub fn matches(&self, station: &Station) -> bool {
        if self.public_only && station.access != AccessType::Public {
            return false;
        }
        if self.available_only && station.status != StationStatus::Available {
            return false;
        }
        if self.open_24h_only && !station.is_open_24h() {
            return false;
        }
        if self.blender_pump_only && !station.has_blender_pump() {
            return false;
        }
        if !self.fuel_types.is_empty()
            && !self
                .fuel_types
                .iter()
                .any(|fuel| station.offers_fuel(*fuel))
        {
            return false;
        }
        if let Some(query) = self.search_query.as_deref() {
            let needle = query.trim().to_ascii_lowercase();
            if !needle.is_empty() && !matches_text(station, &needle) {
                return false;
            }
        }
        true
    }
}

fn matches_text(station: &Station, needle: &str) -> bool {
    let fields = [
        Some(station.name.as_str()),
        station.street_address.as_deref(),
        station.city.as_deref(),
        station.state.as_deref(),
        station.zip.as_deref(),
    ];
    fields
        .into_iter()
        .flatten()
        .any(|field| field.to_ascii_lowercase().contains(needle))
}
