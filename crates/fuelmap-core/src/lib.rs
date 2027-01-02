//! Core offline-first alternative fuel map domain logic, catalog indexing, blend math,
//! Loro E2EE user sync, offline topo packs, navigation handoff, driving primitives, and
//! MapLibre style generation.

#![deny(missing_docs)]

pub mod blend;
pub mod catalog;
pub mod community;
pub mod driving;
pub mod error;
pub mod geojson;
pub mod model;
pub mod nav;
pub mod offline;
pub mod shields;
pub mod style;
pub mod ui_shared;
pub mod user_store;

pub use blend::{BlendInput, BlendPlan, calculate_blend};
pub use catalog::StationCatalog;
#[cfg(feature = "native")]
pub use catalog::{
    CatalogWriter, atomic_install_compressed_snapshot, compute_sha256_hex, decompress_zstd,
};
pub use community::{
    CommunityAddition, CommunityOverride, DuplicateMatch, MergeReport, find_nearby_duplicates,
    haversine_meters, merge_station_sources, validate_addition, validate_override,
};
pub use driving::{
    CameraFollowMode, DrivingCameraTarget, DrivingRoute, LocationFix, ManeuverKind, RouteProvider,
    RouteRequest, RouteStep, compute_driving_camera, route_to_geojson, user_location_to_geojson,
};
pub use error::FuelMapError;
pub use geojson::stations_to_geojson;
pub use model::{
    AccessType, CatalogManifest, DataSource, EthanolBlend, FuelMetadata, FuelOffer, FuelType,
    GeoBounds, Station, StationFilter, StationStatus,
};
pub use nav::{
    NavApp, NavLaunchUrls, NavTarget, build_navigation_link, build_navigation_links,
    percent_encode_component,
};
#[cfg(feature = "native")]
pub use offline::atomic_install_offline_pack;
pub use offline::{
    InstalledOfflinePack, OfflinePackCatalog, OfflinePackDescriptor, OfflinePackKind,
    resolve_style_config_for_packs,
};
pub use shields::{
    ROADSHIELD_PREFIX, RoadShieldRenderer, ShieldSprite, normalize_network_code,
    parse_shield_image_id,
};
pub use style::{
    BasemapSource, DEFAULT_GLYPHS_URL, DEFAULT_MAPTERHORN_URL, DEFAULT_OPENFREEMAP_URL,
    DemEncoding, MapProjection, MapTheme, PinSprite, StyleConfig, TopoSource, build_map_style_json,
    build_style_json, generate_fuel_pin_sprites, normalize_glyphs_url, normalize_pmtiles_uri,
};
pub use ui_shared::{
    DEFAULT_OFFLINE_PACKS_BASE_URL, DEFAULT_SNAPSHOT_BASE_URL, DEFAULT_STATION_QUERY_LIMIT,
    FuelDescriptor, MapTapTarget, default_north_america_bounds, format_station_address,
    format_station_fuels_badge, format_station_subtitle, fuel_color_hex, mvp_fuel_descriptors,
    next_follow_mode, parse_feature_tap_json, parse_manifest_data_url, parse_offline_pack_catalog,
};
#[cfg(feature = "native")]
pub use user_store::UserStore;
pub use user_store::{
    DOC_FAVORITES, DOC_NOTES, DOC_VEHICLES, E2eeKeyMaterial, EnvelopeKind, FavoriteEntry,
    StationNote, SyncOpWire, SyncPullWire, SyncPushWire, SyncServerOpWire, VehicleProfile,
};
