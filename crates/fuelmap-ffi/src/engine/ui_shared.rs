//! Helper functions keeping `FuelMapEngine`'s UniFFI facade concise.

use std::path::Path;
use std::sync::{Mutex, RwLock};

use fuelmap_core::{
    DEFAULT_STATION_QUERY_LIMIT, FuelMapError, OfflinePackDescriptor, StationCatalog, UserStore,
    atomic_install_offline_pack, default_north_america_bounds, format_station_address,
    format_station_fuels_badge, format_station_subtitle, parse_manifest_data_url,
    parse_offline_pack_catalog, stations_to_geojson,
};

use crate::types::{
    FfiInstalledOfflinePack, FfiOfflinePackDescriptor, FfiStationFilter, FuelMapFfiError,
};

pub(super) fn query_default_stations_geojson_helper(
    catalog: &RwLock<Option<StationCatalog>>,
    filter: FfiStationFilter,
) -> Result<String, FuelMapFfiError> {
    let bounds = default_north_america_bounds();
    let core_filter = filter.into();
    let guard = catalog.read().map_err(|_| FuelMapFfiError::Lock)?;
    let value = match guard.as_ref() {
        Some(cat) => {
            let hits = cat.query_bbox(bounds, &core_filter, DEFAULT_STATION_QUERY_LIMIT);
            stations_to_geojson(&hits)
        }
        None => stations_to_geojson(&[]),
    };
    serde_json::to_string(&value).map_err(|e| FuelMapFfiError::from(FuelMapError::Json(e)))
}

pub(super) fn format_address_helper(
    catalog: &RwLock<Option<StationCatalog>>,
    station_id: &str,
) -> String {
    let Ok(guard) = catalog.read() else {
        return String::new();
    };
    guard
        .as_ref()
        .and_then(|cat| cat.get_station(station_id))
        .map(format_station_address)
        .unwrap_or_default()
}

pub(super) fn format_subtitle_helper(
    catalog: &RwLock<Option<StationCatalog>>,
    station_id: &str,
) -> String {
    let Ok(guard) = catalog.read() else {
        return String::new();
    };
    guard
        .as_ref()
        .and_then(|cat| cat.get_station(station_id))
        .map(format_station_subtitle)
        .unwrap_or_default()
}

pub(super) fn format_fuels_badge_helper(
    catalog: &RwLock<Option<StationCatalog>>,
    station_id: &str,
) -> String {
    let Ok(guard) = catalog.read() else {
        return String::new();
    };
    guard
        .as_ref()
        .and_then(|cat| cat.get_station(station_id))
        .map(format_station_fuels_badge)
        .unwrap_or_default()
}

pub(super) fn parse_manifest_url_helper(manifest_json: &str) -> Result<String, FuelMapFfiError> {
    Ok(parse_manifest_data_url(manifest_json)?)
}

pub(super) fn parse_pack_catalog_helper(
    catalog_json: &str,
) -> Result<Vec<FfiOfflinePackDescriptor>, FuelMapFfiError> {
    Ok(parse_offline_pack_catalog(catalog_json)?
        .into_iter()
        .map(Into::into)
        .collect())
}

pub(super) fn install_pack_descriptor_helper(
    user_store: &Mutex<UserStore>,
    bytes: &[u8],
    descriptor: FfiOfflinePackDescriptor,
    packs_dir: &str,
) -> Result<FfiInstalledOfflinePack, FuelMapFfiError> {
    let core_desc: OfflinePackDescriptor = descriptor.into();
    let installed = atomic_install_offline_pack(bytes, &core_desc, Path::new(packs_dir))?;
    let store = user_store.lock().map_err(|_| FuelMapFfiError::Lock)?;
    store.record_offline_pack(&installed)?;
    Ok(installed.into())
}
