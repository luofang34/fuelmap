//! UniFFI types and conversions for Globe projection, offline topo packs, navigation handoff,
//! driving Course-Up camera tracking, and corridor search.

use fuelmap_core::{
    CameraFollowMode, DemEncoding, DrivingCameraTarget, GeoBounds, InstalledOfflinePack,
    LocationFix, MapProjection, NavApp, NavLaunchUrls, NavTarget, OfflinePackKind, StyleConfig,
    TopoSource,
};

use super::{FfiBasemapSource, FfiGeoBounds, FfiMapTheme, FfiStation};

/// Root map projection mode emitted into MapLibre Style JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiMapProjection {
    /// 3D globe at low zoom blending smoothly to Mercator at high zoom.
    Globe,
    /// Flat Web Mercator at every zoom level.
    Mercator,
    /// Pure vertical-perspective globe at every zoom level.
    VerticalPerspective,
}

impl From<FfiMapProjection> for MapProjection {
    fn from(value: FfiMapProjection) -> Self {
        match value {
            FfiMapProjection::Globe => Self::Globe,
            FfiMapProjection::Mercator => Self::Mercator,
            FfiMapProjection::VerticalPerspective => Self::VerticalPerspective,
        }
    }
}

impl From<MapProjection> for FfiMapProjection {
    fn from(value: MapProjection) -> Self {
        match value {
            MapProjection::Globe => Self::Globe,
            MapProjection::Mercator => Self::Mercator,
            MapProjection::VerticalPerspective => Self::VerticalPerspective,
        }
    }
}

/// Elevation encoding used by raster DEM tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiDemEncoding {
    /// Terrarium RGB encoding.
    Terrarium,
    /// Mapbox Terrain-RGB encoding.
    Mapbox,
}

impl From<FfiDemEncoding> for DemEncoding {
    fn from(value: FfiDemEncoding) -> Self {
        match value {
            FfiDemEncoding::Terrarium => Self::Terrarium,
            FfiDemEncoding::Mapbox => Self::Mapbox,
        }
    }
}

impl From<DemEncoding> for FfiDemEncoding {
    fn from(value: DemEncoding) -> Self {
        match value {
            DemEncoding::Terrarium => Self::Terrarium,
            DemEncoding::Mapbox => Self::Mapbox,
        }
    }
}

/// Topographic DEM source driving shaded relief, hillshade, and optional 3D terrain.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiTopoSource {
    /// No topographic layers.
    None,
    /// Online Mapterhorn DEM TileJSON.
    OnlineMapterhorn {
        /// Enable 3D terrain extrusion in addition to relief and hillshade.
        enable_3d_terrain: bool,
    },
    /// Local or remote `pmtiles://` raster DEM archive.
    OfflinePmTiles {
        /// Local path or URI (normalized to `pmtiles://...`).
        uri: String,
        /// Elevation encoding.
        encoding: FfiDemEncoding,
        /// Enable 3D terrain extrusion in addition to relief and hillshade.
        enable_3d_terrain: bool,
    },
}

impl From<FfiTopoSource> for TopoSource {
    fn from(value: FfiTopoSource) -> Self {
        match value {
            FfiTopoSource::None => Self::None,
            FfiTopoSource::OnlineMapterhorn { enable_3d_terrain } => {
                Self::OnlineMapterhorn { enable_3d_terrain }
            }
            FfiTopoSource::OfflinePmTiles {
                uri,
                encoding,
                enable_3d_terrain,
            } => Self::OfflinePmTiles {
                uri,
                encoding: encoding.into(),
                enable_3d_terrain,
            },
        }
    }
}

impl From<TopoSource> for FfiTopoSource {
    fn from(value: TopoSource) -> Self {
        match value {
            TopoSource::None => Self::None,
            TopoSource::OnlineMapterhorn { enable_3d_terrain } => {
                Self::OnlineMapterhorn { enable_3d_terrain }
            }
            TopoSource::OfflinePmTiles {
                uri,
                encoding,
                enable_3d_terrain,
            } => Self::OfflinePmTiles {
                uri,
                encoding: encoding.into(),
                enable_3d_terrain,
            },
        }
    }
}

/// Full MapLibre Style v8 configuration supporting Globe, topo DEM, and offline packs.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FfiStyleConfig {
    /// Visual theme.
    pub theme: FfiMapTheme,
    /// Root map projection.
    pub projection: FfiMapProjection,
    /// Vector basemap source (or `None` for topo-only offline rendering).
    pub basemap: FfiBasemapSource,
    /// Topographic DEM source.
    pub topo: FfiTopoSource,
    /// Optional glyph URL template or local directory path.
    pub glyphs_url: Option<String>,
    /// Whether to emit globe sky styling.
    pub show_sky: bool,
    /// 3D terrain vertical exaggeration factor.
    pub terrain_exaggeration: f64,
}

impl From<FfiStyleConfig> for StyleConfig {
    fn from(v: FfiStyleConfig) -> Self {
        Self {
            theme: v.theme.into(),
            projection: v.projection.into(),
            basemap: v.basemap.into(),
            topo: v.topo.into(),
            glyphs_url: v.glyphs_url,
            show_sky: v.show_sky,
            terrain_exaggeration: v.terrain_exaggeration,
        }
    }
}

impl From<StyleConfig> for FfiStyleConfig {
    fn from(v: StyleConfig) -> Self {
        Self {
            theme: match v.theme {
                fuelmap_core::MapTheme::Light => FfiMapTheme::Light,
                fuelmap_core::MapTheme::Dark => FfiMapTheme::Dark,
            },
            projection: v.projection.into(),
            basemap: v.basemap.into(),
            topo: v.topo.into(),
            glyphs_url: v.glyphs_url,
            show_sky: v.show_sky,
            terrain_exaggeration: v.terrain_exaggeration,
        }
    }
}

/// Category of downloadable offline pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiOfflinePackKind {
    /// Low-zoom global OpenMapTiles basemap.
    WorldBasemap,
    /// Regional Terrarium/Mapbox DEM topo pack.
    RegionalTopoDem,
    /// Regional OpenMapTiles vector basemap pack.
    RegionalVector,
    /// Bundled Noto Sans glyph range pack.
    Glyphs,
    /// Future offline routing graph pack.
    RoutingGraph,
}

impl From<OfflinePackKind> for FfiOfflinePackKind {
    fn from(value: OfflinePackKind) -> Self {
        match value {
            OfflinePackKind::WorldBasemap => Self::WorldBasemap,
            OfflinePackKind::RegionalTopoDem => Self::RegionalTopoDem,
            OfflinePackKind::RegionalVector => Self::RegionalVector,
            OfflinePackKind::Glyphs => Self::Glyphs,
            OfflinePackKind::RoutingGraph => Self::RoutingGraph,
        }
    }
}

impl From<FfiOfflinePackKind> for OfflinePackKind {
    fn from(value: FfiOfflinePackKind) -> Self {
        match value {
            FfiOfflinePackKind::WorldBasemap => Self::WorldBasemap,
            FfiOfflinePackKind::RegionalTopoDem => Self::RegionalTopoDem,
            FfiOfflinePackKind::RegionalVector => Self::RegionalVector,
            FfiOfflinePackKind::Glyphs => Self::Glyphs,
            FfiOfflinePackKind::RoutingGraph => Self::RoutingGraph,
        }
    }
}

/// Installed offline pack metadata persisted in device-local `user.sqlite`.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FfiInstalledOfflinePack {
    /// Stable pack ID.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Pack category.
    pub kind: FfiOfflinePackKind,
    /// Region code.
    pub region_code: String,
    /// Optional geographic coverage bounds.
    pub bounds: Option<FfiGeoBounds>,
    /// Minimum zoom included.
    pub min_zoom: u8,
    /// Maximum zoom included.
    pub max_zoom: u8,
    /// Absolute local filesystem path.
    pub local_path: String,
    /// Verified lowercase SHA-256 hex digest.
    pub sha256: String,
    /// Byte length on disk.
    pub byte_size: u64,
    /// RFC 3339 installation timestamp.
    pub installed_at: String,
}

impl From<InstalledOfflinePack> for FfiInstalledOfflinePack {
    fn from(p: InstalledOfflinePack) -> Self {
        let bounds = p.bounds.map(|b: GeoBounds| FfiGeoBounds {
            south: b.south,
            west: b.west,
            north: b.north,
            east: b.east,
        });
        Self {
            id: p.id,
            name: p.name,
            kind: p.kind.into(),
            region_code: p.region_code,
            bounds,
            min_zoom: p.min_zoom,
            max_zoom: p.max_zoom,
            local_path: p.local_path,
            sha256: p.sha256,
            byte_size: p.byte_size,
            installed_at: p.installed_at,
        }
    }
}

/// External turn-by-turn navigation application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiNavApp {
    /// Apple Maps.
    AppleMaps,
    /// Google Maps.
    GoogleMaps,
    /// Waze.
    Waze,
}

impl From<FfiNavApp> for NavApp {
    fn from(value: FfiNavApp) -> Self {
        match value {
            FfiNavApp::AppleMaps => Self::AppleMaps,
            FfiNavApp::GoogleMaps => Self::GoogleMaps,
            FfiNavApp::Waze => Self::Waze,
        }
    }
}

impl From<NavApp> for FfiNavApp {
    fn from(value: NavApp) -> Self {
        match value {
            NavApp::AppleMaps => Self::AppleMaps,
            NavApp::GoogleMaps => Self::GoogleMaps,
            NavApp::Waze => Self::Waze,
        }
    }
}

/// Destination metadata for navigation deeplink builders.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FfiNavTarget {
    /// Latitude in WGS84 degrees.
    pub latitude: f64,
    /// Longitude in WGS84 degrees.
    pub longitude: f64,
    /// Display name.
    pub label: String,
    /// Optional street address.
    pub address: Option<String>,
}

impl From<FfiNavTarget> for NavTarget {
    fn from(t: FfiNavTarget) -> Self {
        Self {
            latitude: t.latitude,
            longitude: t.longitude,
            label: t.label,
            address: t.address,
        }
    }
}

/// Native app scheme URL paired with universal HTTPS fallback URL.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FfiNavLaunchUrls {
    /// Target navigation application.
    pub app: FfiNavApp,
    /// App-specific URI scheme URL.
    pub native_url: String,
    /// Universal HTTPS fallback URL.
    pub fallback_url: String,
}

impl From<NavLaunchUrls> for FfiNavLaunchUrls {
    fn from(u: NavLaunchUrls) -> Self {
        Self {
            app: u.app.into(),
            native_url: u.native_url,
            fallback_url: u.fallback_url,
        }
    }
}

/// Device GPS/GNSS fix passed into driving camera and location GeoJSON helpers.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct FfiLocationFix {
    /// Latitude in WGS84 degrees.
    pub latitude: f64,
    /// Longitude in WGS84 degrees.
    pub longitude: f64,
    /// Course over ground clockwise from north in degrees.
    pub course_deg: Option<f64>,
    /// Ground speed in m/s.
    pub speed_mps: Option<f64>,
    /// Horizontal accuracy radius in meters.
    pub horizontal_accuracy_m: Option<f64>,
}

impl From<FfiLocationFix> for LocationFix {
    fn from(f: FfiLocationFix) -> Self {
        Self {
            latitude: f.latitude,
            longitude: f.longitude,
            course_deg: f.course_deg,
            speed_mps: f.speed_mps,
            horizontal_accuracy_m: f.horizontal_accuracy_m,
        }
    }
}

/// Camera follow mode for free browsing, north-up tracking, and Course-Up driving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiCameraFollowMode {
    /// Free user control.
    Free,
    /// Center on GPS with north locked up.
    FollowNorthUp,
    /// Course-Up driving view placing vehicle in lower third.
    DrivingCourseUp,
}

impl From<FfiCameraFollowMode> for CameraFollowMode {
    fn from(m: FfiCameraFollowMode) -> Self {
        match m {
            FfiCameraFollowMode::Free => Self::Free,
            FfiCameraFollowMode::FollowNorthUp => Self::FollowNorthUp,
            FfiCameraFollowMode::DrivingCourseUp => Self::DrivingCourseUp,
        }
    }
}

impl From<CameraFollowMode> for FfiCameraFollowMode {
    fn from(m: CameraFollowMode) -> Self {
        match m {
            CameraFollowMode::Free => Self::Free,
            CameraFollowMode::FollowNorthUp => Self::FollowNorthUp,
            CameraFollowMode::DrivingCourseUp => Self::DrivingCourseUp,
        }
    }
}

/// Computed camera pose and bottom padding returned by `compute_driving_camera`.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct FfiDrivingCameraTarget {
    /// Center latitude.
    pub latitude: f64,
    /// Center longitude.
    pub longitude: f64,
    /// Continuous zoom level.
    pub zoom: f64,
    /// Bearing clockwise from north in degrees.
    pub bearing_deg: f64,
    /// Pitch away from nadir in degrees.
    pub pitch_deg: f64,
    /// Bottom logical-pixel viewport padding.
    pub padding_bottom: f64,
}

impl From<DrivingCameraTarget> for FfiDrivingCameraTarget {
    fn from(t: DrivingCameraTarget) -> Self {
        Self {
            latitude: t.latitude,
            longitude: t.longitude,
            zoom: t.zoom,
            bearing_deg: t.bearing_deg,
            pitch_deg: t.pitch_deg,
            padding_bottom: t.padding_bottom,
        }
    }
}

/// Geographic coordinate pair used by route corridor queries.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct FfiCoord {
    /// Latitude in WGS84 degrees.
    pub latitude: f64,
    /// Longitude in WGS84 degrees.
    pub longitude: f64,
}

/// Station matched along a driving route corridor with detour and progress distances.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FfiCorridorStation {
    /// Station record.
    pub station: FfiStation,
    /// Perpendicular distance off the route polyline in kilometers.
    pub detour_km: f64,
    /// Cumulative progress along the route polyline in kilometers.
    pub along_route_km: f64,
}
