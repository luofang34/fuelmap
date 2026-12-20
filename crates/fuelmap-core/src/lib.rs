//! Core offline-first alternative fuel map domain logic, catalog indexing, blend math,
//! Loro E2EE user sync, community overlay merging, and MapLibre style generation.

#![deny(missing_docs)]

pub mod blend;
pub mod catalog;
pub mod community;
pub mod error;
pub mod geojson;
pub mod model;
pub mod style;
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
pub use error::FuelMapError;
pub use geojson::stations_to_geojson;
pub use model::{
    AccessType, CatalogManifest, DataSource, EthanolBlend, FuelMetadata, FuelOffer, FuelType,
    GeoBounds, Station, StationFilter, StationStatus,
};
pub use style::{
    BasemapSource, MapTheme, PinSprite, build_map_style_json, generate_fuel_pin_sprites,
};
#[cfg(feature = "native")]
pub use user_store::UserStore;
pub use user_store::{
    DOC_FAVORITES, DOC_NOTES, DOC_VEHICLES, E2eeKeyMaterial, EnvelopeKind, FavoriteEntry,
    StationNote, SyncOpWire, SyncPullWire, SyncPushWire, SyncServerOpWire, VehicleProfile,
};
