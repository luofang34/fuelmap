//! Shared cross-platform UI metadata, station formatting, feature-tap parsing, and sync
//! catalog parsing so SwiftUI and Jetpack Compose remain thin presentation shells.

use serde_json::Value;

use crate::driving::CameraFollowMode;
use crate::error::FuelMapError;
use crate::model::{CatalogManifest, FuelType, GeoBounds, Station};
use crate::offline::{OfflinePackCatalog, OfflinePackDescriptor};

/// Default GitHub Pages base URL hosting `manifest.json` and `stations.sqlite.zst`.
pub const DEFAULT_SNAPSHOT_BASE_URL: &str = "https://luofang34.github.io/fuelmap/";

/// Default GitHub Pages base URL hosting `offline_packs.json` and PMTiles archives.
pub const DEFAULT_OFFLINE_PACKS_BASE_URL: &str = "https://luofang34.github.io/fuelmap/packs/";

/// Default maximum station features requested for the North America overview query.
pub const DEFAULT_STATION_QUERY_LIMIT: usize = 10_000;

/// Canonical North America bounding box used for initial station layer queries.
#[must_use]
pub const fn default_north_america_bounds() -> GeoBounds {
    GeoBounds {
        south: 18.0,
        west: -172.0,
        north: 72.0,
        east: -50.0,
    }
}

/// Canonical display label, color palette, and default filter state for one fuel chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuelDescriptor {
    /// Fuel category enum value.
    pub fuel: FuelType,
    /// Compact chip label (e.g., `"E85"`, `"E50+"`, `"BD"`).
    pub short_label: String,
    /// Descriptive label for accessibility and detail views.
    pub display_name: String,
    /// Hex color string (e.g., `"#f59e0b"`) shared by MapLibre style layers and native chips.
    pub color_hex: String,
    /// Red channel in `0..=255`.
    pub color_r: u8,
    /// Green channel in `0..=255`.
    pub color_g: u8,
    /// Blue channel in `0..=255`.
    pub color_b: u8,
    /// Whether this fuel chip starts enabled by default on first launch.
    pub default_enabled: bool,
}

/// Canonical hex color shared between MapLibre pin layers and Swift/Kotlin filter chips.
#[must_use]
pub const fn fuel_color_hex(fuel: FuelType) -> &'static str {
    match fuel {
        FuelType::E85 => "#f59e0b",
        FuelType::E15 => "#3b82f6",
        FuelType::E50 => "#ea580c",
        FuelType::Biodiesel => "#16a34a",
        FuelType::RenewableDiesel => "#0d9488",
        FuelType::Cng | FuelType::Lpg | FuelType::Lng | FuelType::Hydrogen | FuelType::Electric => {
            "#64748b"
        }
    }
}

/// Canonical ordered descriptors for the five MVP liquid alternative fuels.
#[must_use]
pub fn mvp_fuel_descriptors() -> Vec<FuelDescriptor> {
    vec![
        FuelDescriptor {
            fuel: FuelType::E85,
            short_label: "E85".to_owned(),
            display_name: "E85 Flex Fuel".to_owned(),
            color_hex: fuel_color_hex(FuelType::E85).to_owned(),
            color_r: 0xf5,
            color_g: 0x9e,
            color_b: 0x0b,
            default_enabled: true,
        },
        FuelDescriptor {
            fuel: FuelType::E15,
            short_label: "E15".to_owned(),
            display_name: "E15 (Unleaded 88)".to_owned(),
            color_hex: fuel_color_hex(FuelType::E15).to_owned(),
            color_r: 0x3b,
            color_g: 0x82,
            color_b: 0xf6,
            default_enabled: true,
        },
        FuelDescriptor {
            fuel: FuelType::E50,
            short_label: "E50+".to_owned(),
            display_name: "Mid-Level / Blender".to_owned(),
            color_hex: fuel_color_hex(FuelType::E50).to_owned(),
            color_r: 0xea,
            color_g: 0x58,
            color_b: 0x0c,
            default_enabled: true,
        },
        FuelDescriptor {
            fuel: FuelType::Biodiesel,
            short_label: "BD".to_owned(),
            display_name: "Biodiesel (B20+)".to_owned(),
            color_hex: fuel_color_hex(FuelType::Biodiesel).to_owned(),
            color_r: 0x16,
            color_g: 0xa3,
            color_b: 0x4a,
            default_enabled: true,
        },
        FuelDescriptor {
            fuel: FuelType::RenewableDiesel,
            short_label: "RD".to_owned(),
            display_name: "Renewable Diesel (R20+)".to_owned(),
            color_hex: fuel_color_hex(FuelType::RenewableDiesel).to_owned(),
            color_r: 0x0d,
            color_g: 0x94,
            color_b: 0x88,
            default_enabled: true,
        },
    ]
}

/// Formats a station's street address, city, state, and postal code cleanly.
#[must_use]
pub fn format_station_address(station: &Station) -> String {
    let mut parts = Vec::with_capacity(4);
    if let Some(street) = station.street_address.as_deref().filter(|s| !s.is_empty()) {
        parts.push(street);
    }
    if let Some(city) = station.city.as_deref().filter(|s| !s.is_empty()) {
        parts.push(city);
    }
    if let Some(state) = station.state.as_deref().filter(|s| !s.is_empty()) {
        parts.push(state);
    }
    if let Some(zip) = station.zip.as_deref().filter(|s| !s.is_empty()) {
        parts.push(zip);
    }
    parts.join(", ")
}

/// Formats a compact search-row subtitle (`"City, ST"` or fallback street address).
#[must_use]
pub fn format_station_subtitle(station: &Station) -> String {
    let mut parts = Vec::with_capacity(2);
    if let Some(city) = station.city.as_deref().filter(|s| !s.is_empty()) {
        parts.push(city);
    }
    if let Some(state) = station.state.as_deref().filter(|s| !s.is_empty()) {
        parts.push(state);
    }
    if parts.is_empty() {
        return station.street_address.clone().unwrap_or_default();
    }
    parts.join(", ")
}

/// Formats a compact dot-separated fuel badge string (e.g., `"E85 · E15"`).
#[must_use]
pub fn format_station_fuels_badge(station: &Station) -> String {
    let mut seen = Vec::with_capacity(station.fuels.len());
    for offer in &station.fuels {
        let code = offer.fuel.code();
        if !seen.contains(&code) {
            seen.push(code);
        }
    }
    seen.join(" · ")
}

/// Semantic result of tapping rendered features on the map.
#[derive(Clone, Debug, PartialEq)]
pub enum MapTapTarget {
    /// User tapped a cluster bubble; fly camera to `(latitude, longitude, target_zoom)`.
    Cluster {
        /// Cluster center latitude in degrees.
        latitude: f64,
        /// Cluster center longitude in degrees.
        longitude: f64,
        /// Suggested zoomed-in camera level.
        target_zoom: f64,
    },
    /// User tapped an individual station pin.
    Station {
        /// Canonical station identifier.
        station_id: String,
    },
    /// Tap did not match any station or cluster feature.
    Empty,
}

/// Parses `MapController::query_rendered_features_json` output into a typed [`MapTapTarget`].
#[must_use]
pub fn parse_feature_tap_json(hit_json: &str, current_zoom: f64) -> MapTapTarget {
    let Ok(Value::Array(features)) = serde_json::from_str::<Value>(hit_json) else {
        return MapTapTarget::Empty;
    };
    let Some(first) = features.first() else {
        return MapTapTarget::Empty;
    };
    let Some(props) = first.get("properties").and_then(Value::as_object) else {
        return MapTapTarget::Empty;
    };
    if props.contains_key("point_count")
        && let Some(coords) = first
            .get("geometry")
            .and_then(|g| g.get("coordinates"))
            .and_then(Value::as_array)
        && let (Some(lon), Some(lat)) = (
            coords.first().and_then(Value::as_f64),
            coords.get(1).and_then(Value::as_f64),
        )
        && lon.is_finite()
        && lat.is_finite()
    {
        let base_zoom = if current_zoom.is_finite() {
            current_zoom
        } else {
            4.0
        };
        return MapTapTarget::Cluster {
            latitude: lat,
            longitude: lon,
            target_zoom: (base_zoom + 2.0).min(14.0),
        };
    }
    if let Some(id) = props.get("id").and_then(Value::as_str)
        && !id.is_empty()
    {
        return MapTapTarget::Station {
            station_id: id.to_owned(),
        };
    }
    MapTapTarget::Empty
}

/// Advances the shared camera follow cycle: `Free -> FollowNorthUp -> DrivingCourseUp -> Free`.
#[must_use]
pub const fn next_follow_mode(current: CameraFollowMode) -> CameraFollowMode {
    match current {
        CameraFollowMode::Free => CameraFollowMode::FollowNorthUp,
        CameraFollowMode::FollowNorthUp => CameraFollowMode::DrivingCourseUp,
        CameraFollowMode::DrivingCourseUp => CameraFollowMode::Free,
    }
}

/// Extracts `data_url` from a verified `manifest.json` payload.
///
/// # Errors
///
/// Returns [`FuelMapError::Json`] if `manifest_json` is malformed or missing required fields.
pub fn parse_manifest_data_url(manifest_json: &str) -> Result<String, FuelMapError> {
    let manifest: CatalogManifest = serde_json::from_str(manifest_json)?;
    Ok(manifest.data_url)
}

/// Parses `offline_packs.json` into typed [`OfflinePackDescriptor`] entries.
///
/// # Errors
///
/// Returns [`FuelMapError::Json`] if `catalog_json` is malformed.
pub fn parse_offline_pack_catalog(
    catalog_json: &str,
) -> Result<Vec<OfflinePackDescriptor>, FuelMapError> {
    let catalog: OfflinePackCatalog = serde_json::from_str(catalog_json)?;
    Ok(catalog.packs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccessType, DataSource, FuelMetadata, FuelOffer, StationStatus};

    fn sample_station() -> Station {
        Station {
            id: "afdc:42".to_owned(),
            name: "Midwest Flex".to_owned(),
            latitude: 41.5,
            longitude: -93.6,
            street_address: Some("100 Main St".to_owned()),
            city: Some("Des Moines".to_owned()),
            state: Some("IA".to_owned()),
            zip: Some("50309".to_owned()),
            country: "US".to_owned(),
            phone: None,
            hours: None,
            access: AccessType::Public,
            status: StationStatus::Available,
            source: DataSource::Afdc,
            updated_at: None,
            status_note: None,
            cards_accepted: None,
            fuels: vec![
                FuelOffer {
                    fuel: FuelType::E85,
                    metadata: FuelMetadata::Ethanol {
                        blender_pump: true,
                        other_blends: Vec::new(),
                        tested_e_pct: None,
                    },
                },
                FuelOffer {
                    fuel: FuelType::E15,
                    metadata: FuelMetadata::Ethanol {
                        blender_pump: false,
                        other_blends: Vec::new(),
                        tested_e_pct: None,
                    },
                },
            ],
        }
    }

    #[test]
    fn formats_station_strings_and_fuel_descriptors() {
        let fuels = mvp_fuel_descriptors();
        assert_eq!(fuels.len(), 5);
        assert_eq!(fuels.first().map(|f| f.color_hex.as_str()), Some("#f59e0b"));
        let st = sample_station();
        assert_eq!(
            format_station_address(&st),
            "100 Main St, Des Moines, IA, 50309"
        );
        assert_eq!(format_station_subtitle(&st), "Des Moines, IA");
        assert_eq!(format_station_fuels_badge(&st), "E85 · E15");
    }

    #[test]
    fn parses_feature_taps_and_cycles_follow_mode() {
        let cluster = parse_feature_tap_json(
            r#"[{"properties":{"point_count":12},"geometry":{"coordinates":[-93.6,41.5]}}]"#,
            5.0,
        );
        assert_eq!(
            cluster,
            MapTapTarget::Cluster {
                latitude: 41.5,
                longitude: -93.6,
                target_zoom: 7.0,
            }
        );
        let station = parse_feature_tap_json(r#"[{"properties":{"id":"afdc:42"}}]"#, 12.0);
        assert_eq!(
            station,
            MapTapTarget::Station {
                station_id: "afdc:42".to_owned(),
            }
        );
        assert_eq!(parse_feature_tap_json("[]", 12.0), MapTapTarget::Empty);
        assert_eq!(
            next_follow_mode(CameraFollowMode::Free),
            CameraFollowMode::FollowNorthUp
        );
        assert_eq!(
            next_follow_mode(CameraFollowMode::FollowNorthUp),
            CameraFollowMode::DrivingCourseUp
        );
        assert_eq!(
            next_follow_mode(CameraFollowMode::DrivingCourseUp),
            CameraFollowMode::Free
        );
    }

    #[test]
    fn parses_manifest_and_offline_catalog_json() -> Result<(), FuelMapError> {
        let manifest = r#"{
            "schema_version": 1,
            "generated_at": "2027-01-01T00:00:00Z",
            "sha256": "abc",
            "byte_size": 123,
            "total_stations": 0,
            "counts": {},
            "data_url": "stations.sqlite.zst"
        }"#;
        assert_eq!(parse_manifest_data_url(manifest)?, "stations.sqlite.zst");

        let catalog = r#"{
            "schema_version": 1,
            "generated_at": "2027-01-01T00:00:00Z",
            "packs": [{
                "id": "us-west-topo",
                "name": "US West Topo",
                "kind": "regional_topo_dem",
                "region_code": "us-west",
                "min_zoom": 0,
                "max_zoom": 9,
                "sha256": "deadbeef",
                "byte_size": 4096,
                "download_url": "us-west-topo.pmtiles",
                "attribution": "NOAA"
            }]
        }"#;
        let packs = parse_offline_pack_catalog(catalog)?;
        assert_eq!(packs.len(), 1);
        assert_eq!(packs.first().map(|p| p.id.as_str()), Some("us-west-topo"));
        Ok(())
    }
}
