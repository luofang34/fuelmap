//! Internal helper functions keeping `FuelMapEngine`'s UniFFI export module concise.

use std::path::Path;
use std::sync::{Mutex, RwLock};

use fuelmap_core::{
    FuelMapError, OfflinePackDescriptor, StationCatalog, UserStore, atomic_install_offline_pack,
    build_navigation_links, resolve_style_config_for_packs, user_location_to_geojson,
};

use crate::types::{
    FfiCoord, FfiCorridorStation, FfiInstalledOfflinePack, FfiLocationFix, FfiMapProjection,
    FfiMapTheme, FfiNavLaunchUrls, FfiNavTarget, FfiStation, FfiStationFilter, FfiStyleConfig,
    FuelMapFfiError,
};

pub(super) fn resolve_style_config_helper(
    user_store: &Mutex<UserStore>,
    theme: FfiMapTheme,
    projection: FfiMapProjection,
    online_available: bool,
    enable_3d_terrain: bool,
) -> Result<FfiStyleConfig, FuelMapFfiError> {
    let store = user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
    let packs = store.list_offline_packs()?;
    let cfg = resolve_style_config_for_packs(
        theme.into(),
        projection.into(),
        online_available,
        enable_3d_terrain,
        &packs,
    );
    Ok(cfg.into())
}

pub(super) fn install_offline_pack_helper(
    user_store: &Mutex<UserStore>,
    bytes: &[u8],
    descriptor_json: &str,
    packs_dir: &str,
) -> Result<FfiInstalledOfflinePack, FuelMapFfiError> {
    let descriptor: OfflinePackDescriptor =
        serde_json::from_str(descriptor_json).map_err(FuelMapError::Json)?;
    let installed = atomic_install_offline_pack(bytes, &descriptor, Path::new(packs_dir))?;
    let store = user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
    store.record_offline_pack(&installed)?;
    Ok(installed.into())
}

pub(super) fn build_nav_links_helper(
    target: FfiNavTarget,
) -> Result<Vec<FfiNavLaunchUrls>, FuelMapFfiError> {
    Ok(build_navigation_links(&target.into())?
        .into_iter()
        .map(FfiNavLaunchUrls::from)
        .collect())
}

pub(super) fn query_corridor_helper(
    catalog: &RwLock<Option<StationCatalog>>,
    polyline: Vec<FfiCoord>,
    corridor_km: f64,
    filter: FfiStationFilter,
    limit: u32,
) -> Result<Vec<FfiCorridorStation>, FuelMapFfiError> {
    let pts: Vec<[f64; 2]> = polyline
        .into_iter()
        .map(|c| [c.latitude, c.longitude])
        .collect();
    let core_filter = filter.into();
    let guard = catalog.read().map_err(|_| FuelMapFfiError::Lock)?;
    Ok(guard.as_ref().map_or_else(Vec::new, |cat| {
        cat.query_corridor(&pts, corridor_km, &core_filter, limit as usize)
            .into_iter()
            .map(|(st, detour_km, along_route_km)| FfiCorridorStation {
                station: FfiStation::from(st),
                detour_km,
                along_route_km,
            })
            .collect()
    }))
}

pub(super) fn location_geojson_helper(fix: FfiLocationFix) -> Result<String, FuelMapFfiError> {
    let doc = user_location_to_geojson(&fix.into());
    serde_json::to_string(&doc).map_err(|e| FuelMapFfiError::from(FuelMapError::Json(e)))
}
