//! UniFFI value records and enums for shared UI metadata, tap resolution, and sync catalogs.

use fuelmap_core::{FuelDescriptor, MapTapTarget, OfflinePackDescriptor};

use super::{FfiFuelType, FfiGeoBounds, FfiOfflinePackKind};

/// Canonical fuel chip label, color palette, and default toggle state.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FfiFuelDescriptor {
    /// Fuel category.
    pub fuel: FfiFuelType,
    /// Compact chip label (e.g., `"E85"`, `"E50+"`).
    pub short_label: String,
    /// Descriptive display name for accessibility.
    pub display_name: String,
    /// Hex color string matching map pin styling.
    pub color_hex: String,
    /// Red channel (`0..=255`).
    pub color_r: u8,
    /// Green channel (`0..=255`).
    pub color_g: u8,
    /// Blue channel (`0..=255`).
    pub color_b: u8,
    /// Whether this chip starts enabled by default.
    pub default_enabled: bool,
}

impl From<FuelDescriptor> for FfiFuelDescriptor {
    fn from(d: FuelDescriptor) -> Self {
        Self {
            fuel: d.fuel.into(),
            short_label: d.short_label,
            display_name: d.display_name,
            color_hex: d.color_hex,
            color_r: d.color_r,
            color_g: d.color_g,
            color_b: d.color_b,
            default_enabled: d.default_enabled,
        }
    }
}

/// Semantic result of tapping rendered features on the map.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FfiMapTapTarget {
    /// Tapped a cluster bubble; animate camera to `(latitude, longitude, target_zoom)`.
    Cluster {
        /// Cluster latitude in degrees.
        latitude: f64,
        /// Cluster longitude in degrees.
        longitude: f64,
        /// Target zoomed-in level.
        target_zoom: f64,
    },
    /// Tapped an individual station pin.
    Station {
        /// Canonical station ID.
        station_id: String,
    },
    /// Tap did not hit any station or cluster.
    Empty,
}

impl From<MapTapTarget> for FfiMapTapTarget {
    fn from(target: MapTapTarget) -> Self {
        match target {
            MapTapTarget::Cluster {
                latitude,
                longitude,
                target_zoom,
            } => Self::Cluster {
                latitude,
                longitude,
                target_zoom,
            },
            MapTapTarget::Station { station_id } => Self::Station { station_id },
            MapTapTarget::Empty => Self::Empty,
        }
    }
}

/// Remote downloadable offline pack descriptor parsed by Rust.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FfiOfflinePackDescriptor {
    /// Stable filesystem-safe identifier.
    pub id: String,
    /// Human-readable pack name.
    pub name: String,
    /// Asset category.
    pub kind: FfiOfflinePackKind,
    /// Region code (e.g., `"us-west"`).
    pub region_code: String,
    /// Optional geographic bounding box.
    pub bounds: Option<FfiGeoBounds>,
    /// Minimum zoom level.
    pub min_zoom: u8,
    /// Maximum zoom level.
    pub max_zoom: u8,
    /// Expected SHA-256 hex digest.
    pub sha256: String,
    /// Expected byte length.
    pub byte_size: u64,
    /// Relative or absolute download URL.
    pub download_url: String,
    /// Required attribution text.
    pub attribution: String,
}

impl From<OfflinePackDescriptor> for FfiOfflinePackDescriptor {
    fn from(d: OfflinePackDescriptor) -> Self {
        Self {
            id: d.id,
            name: d.name,
            kind: d.kind.into(),
            region_code: d.region_code,
            bounds: d.bounds.map(|b| FfiGeoBounds {
                south: b.south,
                west: b.west,
                north: b.north,
                east: b.east,
            }),
            min_zoom: d.min_zoom,
            max_zoom: d.max_zoom,
            sha256: d.sha256,
            byte_size: d.byte_size,
            download_url: d.download_url,
            attribution: d.attribution,
        }
    }
}

impl From<FfiOfflinePackDescriptor> for OfflinePackDescriptor {
    fn from(d: FfiOfflinePackDescriptor) -> Self {
        Self {
            id: d.id,
            name: d.name,
            kind: d.kind.into(),
            region_code: d.region_code,
            bounds: d.bounds.map(|b| fuelmap_core::GeoBounds {
                south: b.south,
                west: b.west,
                north: b.north,
                east: b.east,
            }),
            min_zoom: d.min_zoom,
            max_zoom: d.max_zoom,
            sha256: d.sha256,
            byte_size: d.byte_size,
            download_url: d.download_url,
            attribution: d.attribution,
        }
    }
}
