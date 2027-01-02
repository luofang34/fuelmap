//! Thread-safe UniFFI [`FuelMapEngine`] coordinating read-only `stations.sqlite` and `user.sqlite`.

mod mobility;
mod ui_shared;

use std::path::Path;
use std::sync::{Mutex, OnceLock, RwLock};

use fuelmap_core::{
    CatalogManifest, DEFAULT_OFFLINE_PACKS_BASE_URL, DEFAULT_SNAPSHOT_BASE_URL, E2eeKeyMaterial,
    FuelMapError, GeoBounds, RoadShieldRenderer, StationCatalog, SyncPullWire, UserStore,
    atomic_install_compressed_snapshot, build_map_style_json, build_style_json, calculate_blend,
    compute_driving_camera, generate_fuel_pin_sprites, mvp_fuel_descriptors, next_follow_mode,
    parse_feature_tap_json, stations_to_geojson,
};

use crate::types::{
    FfiBasemapSource, FfiBlendInput, FfiBlendPlan, FfiCameraFollowMode, FfiCoord,
    FfiCorridorStation, FfiDrivingCameraTarget, FfiFavorite, FfiFuelDescriptor, FfiGeoBounds,
    FfiInstalledOfflinePack, FfiLocationFix, FfiManifest, FfiMapProjection, FfiMapTapTarget,
    FfiMapTheme, FfiNavApp, FfiNavLaunchUrls, FfiNavTarget, FfiOfflinePackDescriptor, FfiPinSprite,
    FfiStation, FfiStationDistance, FfiStationFilter, FfiStationNote, FfiStyleConfig,
    FfiVehicleProfile, FuelMapFfiError,
};

/// Thread-safe facade exposed to Swift 6 and Kotlin over FuelMap's split SQLite stores.
#[derive(uniffi::Object)]
pub struct FuelMapEngine {
    catalog: RwLock<Option<StationCatalog>>,
    user_store: Mutex<UserStore>,
    road_shields: OnceLock<Option<RoadShieldRenderer>>,
}

fn parse_smk(smk_bytes: &[u8]) -> Result<E2eeKeyMaterial, FuelMapFfiError> {
    let smk: [u8; 32] = smk_bytes.try_into().map_err(|_| FuelMapFfiError::Core {
        message: "SMK must be exactly 32 bytes".to_owned(),
    })?;
    Ok(E2eeKeyMaterial::from_smk(smk))
}

#[uniffi::export]
impl FuelMapEngine {
    /// Opens `user_db_path` (creating if needed) and optionally loads `catalog_path`.
    #[uniffi::constructor]
    pub fn new(
        catalog_path: Option<String>,
        user_db_path: String,
    ) -> Result<Self, FuelMapFfiError> {
        let user_store = UserStore::open(Path::new(&user_db_path))?;
        let catalog = match catalog_path.filter(|p| !p.trim().is_empty()) {
            Some(path) if Path::new(&path).exists() => {
                Some(StationCatalog::open_readonly(Path::new(&path))?)
            }
            _ => None,
        };
        Ok(Self {
            catalog: RwLock::new(catalog),
            user_store: Mutex::new(user_store),
            road_shields: OnceLock::new(),
        })
    }

    /// Reloads the active read-only `stations.sqlite` snapshot and returns its station count.
    pub fn reload_catalog(&self, catalog_path: String) -> Result<u64, FuelMapFfiError> {
        let next = StationCatalog::open_readonly(Path::new(&catalog_path))?;
        let count = next.len() as u64;
        let mut guard = self.catalog.write().map_err(|_| FuelMapFfiError::Lock)?;
        *guard = Some(next);
        Ok(count)
    }

    /// Verifies `compressed_zst` against `manifest_json`, validates SQLite integrity, atomically
    /// replaces `target_sqlite_path`, and reloads the in-memory spatial index.
    pub fn install_compressed_snapshot(
        &self,
        compressed_zst: Vec<u8>,
        manifest_json: String,
        target_sqlite_path: String,
    ) -> Result<FfiManifest, FuelMapFfiError> {
        let manifest: CatalogManifest =
            serde_json::from_str(&manifest_json).map_err(FuelMapError::Json)?;
        let target = Path::new(&target_sqlite_path);
        atomic_install_compressed_snapshot(&compressed_zst, &manifest, target)?;
        let _ = self.reload_catalog(target_sqlite_path)?;
        Ok(manifest.into())
    }

    /// Returns total stations loaded in the active catalog (`0` when no snapshot is loaded).
    pub fn station_count(&self) -> Result<u64, FuelMapFfiError> {
        let guard = self.catalog.read().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(guard.as_ref().map_or(0, |cat| cat.len() as u64))
    }

    /// Looks up a single station by canonical ID.
    pub fn get_station(&self, id: String) -> Result<Option<FfiStation>, FuelMapFfiError> {
        let guard = self.catalog.read().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(guard
            .as_ref()
            .and_then(|cat| cat.get_station(&id))
            .map(FfiStation::from))
    }

    /// Queries stations intersecting `bounds` matching `filter`.
    pub fn query_bbox(
        &self,
        bounds: FfiGeoBounds,
        filter: FfiStationFilter,
        limit: u32,
    ) -> Result<Vec<FfiStation>, FuelMapFfiError> {
        let geo_bounds = GeoBounds::try_from(bounds)?;
        let core_filter = filter.into();
        let guard = self.catalog.read().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(guard.as_ref().map_or_else(Vec::new, |cat| {
            cat.query_bbox(geo_bounds, &core_filter, limit as usize)
                .into_iter()
                .map(FfiStation::from)
                .collect()
        }))
    }

    /// Queries stations intersecting `bounds` and serializes a MapLibre GeoJSON FeatureCollection.
    pub fn query_bbox_geojson(
        &self,
        bounds: FfiGeoBounds,
        filter: FfiStationFilter,
        limit: u32,
    ) -> Result<String, FuelMapFfiError> {
        let geo_bounds = GeoBounds::try_from(bounds)?;
        let core_filter = filter.into();
        let guard = self.catalog.read().map_err(|_| FuelMapFfiError::Lock)?;
        let value = match guard.as_ref() {
            Some(cat) => {
                let hits = cat.query_bbox(geo_bounds, &core_filter, limit as usize);
                stations_to_geojson(&hits)
            }
            None => stations_to_geojson(&[]),
        };
        serde_json::to_string(&value).map_err(|e| FuelMapFfiError::from(FuelMapError::Json(e)))
    }

    /// Queries nearest stations within `radius_km`, sorted ascending by distance.
    pub fn query_nearest(
        &self,
        lat: f64,
        lon: f64,
        radius_km: f64,
        filter: FfiStationFilter,
        limit: u32,
    ) -> Result<Vec<FfiStationDistance>, FuelMapFfiError> {
        let core_filter = filter.into();
        let guard = self.catalog.read().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(guard.as_ref().map_or_else(Vec::new, |cat| {
            cat.query_nearest(lat, lon, radius_km, &core_filter, limit as usize)
                .into_iter()
                .map(|(st, distance_km)| FfiStationDistance {
                    station: FfiStation::from(st),
                    distance_km,
                })
                .collect()
        }))
    }

    /// Searches all stations using `filter` (including optional text query).
    pub fn search_stations(
        &self,
        filter: FfiStationFilter,
        limit: u32,
    ) -> Result<Vec<FfiStation>, FuelMapFfiError> {
        let core_filter = filter.into();
        let guard = self.catalog.read().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(guard.as_ref().map_or_else(Vec::new, |cat| {
            cat.search(&core_filter, limit as usize)
                .into_iter()
                .map(FfiStation::from)
                .collect()
        }))
    }

    /// Builds a MapLibre Style v8 JSON document for the chosen theme and basemap source.
    pub fn build_style_json(
        &self,
        theme: FfiMapTheme,
        basemap: FfiBasemapSource,
        glyphs_url: Option<String>,
    ) -> String {
        build_map_style_json(theme.into(), &basemap.into(), glyphs_url.as_deref())
    }

    /// Returns procedural RGBA8 pin sprites for uploading via `MapController.addImageRgba8`.
    pub fn pin_sprites(&self) -> Vec<FfiPinSprite> {
        generate_fuel_pin_sprites()
            .into_iter()
            .map(FfiPinSprite::from)
            .collect()
    }

    /// Renders an OSM Americana highway shield sprite for a `"roadshield:<net>|<ref>|<name>"` ID.
    /// Returns `None` cleanly for unknown networks, empty refs, or declined shields.
    pub fn render_road_shield(&self, image_id: String, pixel_ratio: f32) -> Option<FfiPinSprite> {
        let renderer = self
            .road_shields
            .get_or_init(|| RoadShieldRenderer::bundled().ok())
            .as_ref()?;
        renderer
            .render_rgba8(&image_id, pixel_ratio)
            .ok()
            .flatten()
            .map(|s| FfiPinSprite {
                id: s.id,
                width: s.width,
                height: s.height,
                rgba: s.rgba,
                pixel_ratio: s.pixel_ratio,
            })
    }

    /// Calculates exact E85 and pump-gas fill volumes for a target ethanol percentage.
    pub fn calculate_ethanol_blend(
        &self,
        input: FfiBlendInput,
    ) -> Result<FfiBlendPlan, FuelMapFfiError> {
        Ok(calculate_blend(input.into())?.into())
    }

    /// Toggles a station favorite in `user.sqlite` and returns the new favorited state.
    pub fn toggle_favorite(&self, station_id: String) -> Result<bool, FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store.toggle_favorite(&station_id)?)
    }

    /// Lists all favorited stations from `user.sqlite`.
    pub fn list_favorites(&self) -> Result<Vec<FfiFavorite>, FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store
            .list_favorites()?
            .into_iter()
            .map(FfiFavorite::from)
            .collect())
    }

    /// Saves a personal station note and optional tested ethanol percentage in `user.sqlite`.
    pub fn set_station_note(
        &self,
        station_id: String,
        note: String,
        tested_e_pct: Option<u8>,
    ) -> Result<FfiStationNote, FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store
            .set_station_note(&station_id, &note, tested_e_pct)?
            .into())
    }

    /// Reads the saved personal note for `station_id`, if present.
    pub fn get_station_note(
        &self,
        station_id: String,
    ) -> Result<Option<FfiStationNote>, FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store
            .get_station_note(&station_id)?
            .map(FfiStationNote::from))
    }

    /// Inserts or updates a saved vehicle blend preset in `user.sqlite`.
    pub fn upsert_vehicle(&self, profile: FfiVehicleProfile) -> Result<(), FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store.upsert_vehicle(&profile.into())?)
    }

    /// Lists all saved vehicle blend presets from `user.sqlite`.
    pub fn list_vehicles(&self) -> Result<Vec<FfiVehicleProfile>, FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store
            .list_vehicles()?
            .into_iter()
            .map(FfiVehicleProfile::from)
            .collect())
    }

    /// Encrypts pending Loro ops for `doc_id` into a `doc-sync` push JSON body.
    pub fn build_encrypted_sync_push_json(
        &self,
        user_id: String,
        doc_id: String,
        smk_bytes: Vec<u8>,
        include_snapshot: bool,
    ) -> Result<String, FuelMapFfiError> {
        let keys = parse_smk(&smk_bytes)?;
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        let push = store.build_encrypted_push(&user_id, &doc_id, &keys, include_snapshot)?;
        serde_json::to_string(&push).map_err(|e| FuelMapFfiError::from(FuelMapError::Json(e)))
    }

    /// Builds a MapLibre Style v8 JSON document from a full [`FfiStyleConfig`] (Globe, topo DEM,
    /// offline PMTiles, Light/Dark, and driving overlays).
    pub fn build_style_json_v2(&self, config: FfiStyleConfig) -> String {
        build_style_json(&config.into())
    }

    /// Resolves the best [`FfiStyleConfig`] for connectivity and locally installed offline packs.
    pub fn resolve_style_config(
        &self,
        theme: FfiMapTheme,
        projection: FfiMapProjection,
        online_available: bool,
        enable_3d_terrain: bool,
    ) -> Result<FfiStyleConfig, FuelMapFfiError> {
        mobility::resolve_style_config_helper(
            &self.user_store,
            theme,
            projection,
            online_available,
            enable_3d_terrain,
        )
    }

    /// Validates, atomically installs, and persists an offline pack in `user.sqlite`.
    pub fn install_offline_pack(
        &self,
        bytes: Vec<u8>,
        descriptor_json: String,
        packs_dir: String,
    ) -> Result<FfiInstalledOfflinePack, FuelMapFfiError> {
        mobility::install_offline_pack_helper(
            &self.user_store,
            &bytes,
            &descriptor_json,
            &packs_dir,
        )
    }

    /// Lists all locally installed offline packs from `user.sqlite`.
    pub fn list_offline_packs(&self) -> Result<Vec<FfiInstalledOfflinePack>, FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store
            .list_offline_packs()?
            .into_iter()
            .map(FfiInstalledOfflinePack::from)
            .collect())
    }

    /// Removes an installed offline pack row and deletes its local file if present.
    pub fn remove_offline_pack(&self, pack_id: String) -> Result<bool, FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store.remove_offline_pack(&pack_id)?.is_some())
    }

    /// Builds native and HTTPS fallback deeplinks for Apple Maps, Google Maps, and Waze.
    pub fn build_navigation_links(
        &self,
        target: FfiNavTarget,
    ) -> Result<Vec<FfiNavLaunchUrls>, FuelMapFfiError> {
        mobility::build_nav_links_helper(target)
    }

    /// Stores or clears the user's preferred external turn-by-turn navigation app.
    pub fn set_preferred_nav_app(&self, app: Option<FfiNavApp>) -> Result<(), FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store.set_preferred_nav_app(app.map(Into::into))?)
    }

    /// Reads the user's preferred external turn-by-turn navigation app, if set.
    pub fn preferred_nav_app(&self) -> Result<Option<FfiNavApp>, FuelMapFfiError> {
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store.preferred_nav_app()?.map(Into::into))
    }

    /// Queries stations within `corridor_km` of a route polyline, sorted along the route.
    pub fn query_corridor(
        &self,
        polyline: Vec<FfiCoord>,
        corridor_km: f64,
        filter: FfiStationFilter,
        limit: u32,
    ) -> Result<Vec<FfiCorridorStation>, FuelMapFfiError> {
        mobility::query_corridor_helper(&self.catalog, polyline, corridor_km, filter, limit)
    }

    /// Computes target camera pose and bottom padding for follow / Course-Up driving modes.
    pub fn compute_driving_camera(
        &self,
        fix: FfiLocationFix,
        mode: FfiCameraFollowMode,
        viewport_height_px: f64,
        fallback_zoom: f64,
        fallback_bearing_deg: f64,
    ) -> Option<FfiDrivingCameraTarget> {
        compute_driving_camera(
            &fix.into(),
            mode.into(),
            viewport_height_px,
            fallback_zoom,
            fallback_bearing_deg,
        )
        .map(Into::into)
    }

    /// Serializes a GPS location fix into a MapLibre GeoJSON `FeatureCollection`.
    pub fn user_location_geojson(&self, fix: FfiLocationFix) -> Result<String, FuelMapFfiError> {
        mobility::location_geojson_helper(fix)
    }

    /// Decrypts and merges a `doc-sync` pull JSON response into local Loro state.
    pub fn apply_encrypted_sync_pull_json(
        &self,
        user_id: String,
        pull_json: String,
        smk_bytes: Vec<u8>,
    ) -> Result<(), FuelMapFfiError> {
        let keys = parse_smk(&smk_bytes)?;
        let pull: SyncPullWire = serde_json::from_str(&pull_json).map_err(FuelMapError::Json)?;
        let store = self.user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
        Ok(store.apply_encrypted_pull(&user_id, &pull, &keys)?)
    }

    /// Canonical MVP fuel filter descriptors (labels, RGB/hex colors, default state).
    pub fn fuel_descriptors(&self) -> Vec<FfiFuelDescriptor> {
        mvp_fuel_descriptors().into_iter().map(Into::into).collect()
    }

    /// Default GitHub Pages base URL hosting `manifest.json` and `stations.sqlite.zst`.
    pub fn default_snapshot_base_url(&self) -> String {
        DEFAULT_SNAPSHOT_BASE_URL.to_owned()
    }

    /// Default GitHub Pages base URL hosting `offline_packs.json` and PMTiles archives.
    pub fn default_offline_packs_base_url(&self) -> String {
        DEFAULT_OFFLINE_PACKS_BASE_URL.to_owned()
    }

    /// Queries stations across default North America bounds for map display.
    pub fn query_default_stations_geojson(
        &self,
        filter: FfiStationFilter,
    ) -> Result<String, FuelMapFfiError> {
        ui_shared::query_default_stations_geojson_helper(&self.catalog, filter)
    }

    /// Resolves `query_rendered_features_json` output into a cluster, station, or empty tap.
    pub fn resolve_feature_tap(&self, hit_json: String, current_zoom: f64) -> FfiMapTapTarget {
        parse_feature_tap_json(&hit_json, current_zoom).into()
    }

    /// Advances the follow mode cycle (`Free -> FollowNorthUp -> DrivingCourseUp -> Free`).
    pub fn next_follow_mode(&self, current: FfiCameraFollowMode) -> FfiCameraFollowMode {
        next_follow_mode(current.into()).into()
    }

    /// Formats a station's full street address by canonical ID.
    pub fn format_station_address(&self, station_id: String) -> String {
        ui_shared::format_address_helper(&self.catalog, &station_id)
    }

    /// Formats a station's compact `"City, ST"` subtitle by canonical ID.
    pub fn format_station_subtitle(&self, station_id: String) -> String {
        ui_shared::format_subtitle_helper(&self.catalog, &station_id)
    }

    /// Formats a station's compact dot-separated fuel codes by canonical ID.
    pub fn format_station_fuels_badge(&self, station_id: String) -> String {
        ui_shared::format_fuels_badge_helper(&self.catalog, &station_id)
    }

    /// Extracts `data_url` from a `manifest.json` payload.
    pub fn parse_manifest_data_url(&self, manifest_json: String) -> Result<String, FuelMapFfiError> {
        ui_shared::parse_manifest_url_helper(&manifest_json)
    }

    /// Parses `offline_packs.json` into typed descriptors.
    pub fn parse_offline_pack_catalog(
        &self,
        catalog_json: String,
    ) -> Result<Vec<FfiOfflinePackDescriptor>, FuelMapFfiError> {
        ui_shared::parse_pack_catalog_helper(&catalog_json)
    }

    /// Verifies and installs a downloaded offline pack from a typed descriptor.
    pub fn install_offline_pack_descriptor(
        &self,
        bytes: Vec<u8>,
        descriptor: FfiOfflinePackDescriptor,
        packs_dir: String,
    ) -> Result<FfiInstalledOfflinePack, FuelMapFfiError> {
        ui_shared::install_pack_descriptor_helper(&self.user_store, &bytes, descriptor, &packs_dir)
    }
}
