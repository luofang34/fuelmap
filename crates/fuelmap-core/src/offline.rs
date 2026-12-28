//! Pre-downloadable offline map pack catalog types and automatic style resolution.

#[cfg(feature = "native")]
mod install;

use serde::{Deserialize, Serialize};

use crate::model::GeoBounds;
use crate::style::{
    BasemapSource, DEFAULT_GLYPHS_URL, DemEncoding, MapProjection, MapTheme, StyleConfig,
    TopoSource,
};

#[cfg(feature = "native")]
pub use install::atomic_install_offline_pack;

/// Category of downloadable offline map or routing asset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfflinePackKind {
    /// Low-zoom global OpenMapTiles vector basemap (`world_basemap.pmtiles`).
    WorldBasemap,
    /// Regional Terrarium or Mapbox DEM topographic elevation archive (`.pmtiles`).
    RegionalTopoDem,
    /// Regional higher-zoom OpenMapTiles vector basemap archive (`.pmtiles`).
    RegionalVector,
    /// Bundled Noto Sans glyph PBF directory/archive.
    Glyphs,
    /// Reserved future offline routing graph pack (e.g., Valhalla tiles).
    RoutingGraph,
}

impl OfflinePackKind {
    /// Canonical lowercase storage code persisted in `user.sqlite`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::WorldBasemap => "world_basemap",
            Self::RegionalTopoDem => "regional_topo_dem",
            Self::RegionalVector => "regional_vector",
            Self::Glyphs => "glyphs",
            Self::RoutingGraph => "routing_graph",
        }
    }

    /// Parses a persisted storage code back into [`OfflinePackKind`].
    #[must_use]
    pub fn from_code(raw: &str) -> Option<Self> {
        match raw {
            "world_basemap" => Some(Self::WorldBasemap),
            "regional_topo_dem" => Some(Self::RegionalTopoDem),
            "regional_vector" => Some(Self::RegionalVector),
            "glyphs" => Some(Self::Glyphs),
            "routing_graph" => Some(Self::RoutingGraph),
            _ => None,
        }
    }
}

/// Static catalog entry describing a prebuilt offline pack hosted on GitHub Pages or CDN.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfflinePackDescriptor {
    /// Stable filesystem-safe identifier (`[A-Za-z0-9_-]{1,64}`).
    pub id: String,
    /// Human-readable pack display name.
    pub name: String,
    /// Asset category.
    pub kind: OfflinePackKind,
    /// Region code (e.g., `"global"`, `"us-west"`, `"us-midwest"`).
    pub region_code: String,
    /// Optional geographic bounds covered by this pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<GeoBounds>,
    /// Minimum zoom level included.
    pub min_zoom: u8,
    /// Maximum zoom level included.
    pub max_zoom: u8,
    /// Expected SHA-256 hex digest.
    pub sha256: String,
    /// Exact archive byte length.
    pub byte_size: u64,
    /// Relative or absolute download URL.
    pub download_url: String,
    /// Required attribution notice for this pack's data source.
    #[serde(default)]
    pub attribution: String,
}

/// Manifest JSON listing available offline packs (`offline_packs.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfflinePackCatalog {
    /// Manifest schema version.
    pub schema_version: u32,
    /// RFC 3339 generation timestamp.
    pub generated_at: String,
    /// Available downloadable packs.
    pub packs: Vec<OfflinePackDescriptor>,
}

/// Installed offline pack persisted in device-local `user.sqlite`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InstalledOfflinePack {
    /// Stable identifier matching [`OfflinePackDescriptor::id`].
    pub id: String,
    /// Display name.
    pub name: String,
    /// Asset category.
    pub kind: OfflinePackKind,
    /// Region code.
    pub region_code: String,
    /// Optional geographic bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<GeoBounds>,
    /// Minimum zoom level included.
    pub min_zoom: u8,
    /// Maximum zoom level included.
    pub max_zoom: u8,
    /// Absolute local filesystem path to the installed file or glyph directory.
    pub local_path: String,
    /// Verified lowercase SHA-256 hex digest.
    pub sha256: String,
    /// Installed byte size.
    pub byte_size: u64,
    /// RFC 3339 installation timestamp.
    pub installed_at: String,
}

/// Resolves the best [`StyleConfig`] for current connectivity and locally installed packs.
///
/// Offline mode strictly avoids remote basemap/glyph URLs so maps render cleanly with local
/// topo relief alone, local vector tiles, or both.
#[must_use]
pub fn resolve_style_config_for_packs(
    theme: MapTheme,
    projection: MapProjection,
    online_available: bool,
    enable_3d_terrain: bool,
    installed_packs: &[InstalledOfflinePack],
) -> StyleConfig {
    let regional_vector = installed_packs
        .iter()
        .find(|p| p.kind == OfflinePackKind::RegionalVector);
    let world_basemap = installed_packs
        .iter()
        .find(|p| p.kind == OfflinePackKind::WorldBasemap);
    let topo_dem = installed_packs
        .iter()
        .find(|p| p.kind == OfflinePackKind::RegionalTopoDem);
    let local_glyphs = installed_packs
        .iter()
        .find(|p| p.kind == OfflinePackKind::Glyphs);

    let basemap = if online_available {
        BasemapSource::OpenFreeMap
    } else if let Some(pack) = regional_vector.or(world_basemap) {
        BasemapSource::PmTiles {
            uri: pack.local_path.clone(),
        }
    } else {
        BasemapSource::None
    };

    let topo = if let Some(dem) = topo_dem {
        TopoSource::OfflinePmTiles {
            uri: dem.local_path.clone(),
            encoding: DemEncoding::Terrarium,
            enable_3d_terrain,
        }
    } else if online_available && enable_3d_terrain {
        TopoSource::OnlineMapterhorn {
            enable_3d_terrain: true,
        }
    } else {
        TopoSource::None
    };

    let glyphs_url = if let Some(g) = local_glyphs {
        Some(g.local_path.clone())
    } else if online_available {
        Some(DEFAULT_GLYPHS_URL.to_owned())
    } else {
        None
    };

    StyleConfig {
        theme,
        projection,
        basemap,
        topo,
        glyphs_url,
        show_sky: true,
        terrain_exaggeration: 1.0,
    }
}
