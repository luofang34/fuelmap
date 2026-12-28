//! Integration tests for Globe projection, offline topo packs, navigation links,
//! driving Course-Up camera tracking, and route corridor station search.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use fuelmap_core::{
    AccessType, BasemapSource, CameraFollowMode, DataSource, DemEncoding, DrivingRoute,
    FuelMetadata, FuelOffer, FuelType, GeoBounds, LocationFix, ManeuverKind, MapProjection,
    MapTheme, NavApp, NavTarget, OfflinePackDescriptor, OfflinePackKind, RouteStep, Station,
    StationCatalog, StationFilter, StationStatus, StyleConfig, TopoSource, UserStore,
    atomic_install_offline_pack, build_style_json, compute_driving_camera, compute_sha256_hex,
    normalize_glyphs_url, normalize_pmtiles_uri, resolve_style_config_for_packs, route_to_geojson,
    user_location_to_geojson,
};
use serde_json::Value;

fn synthetic_pmtiles_v3() -> Vec<u8> {
    let mut bytes = vec![0_u8; 160];
    bytes[0..7].copy_from_slice(b"PMTiles");
    bytes[7] = 3;
    bytes
}

fn make_station(id: &str, lat: f64, lon: f64, fuel: FuelType) -> Station {
    Station {
        id: id.to_owned(),
        name: format!("Station {id}"),
        latitude: lat,
        longitude: lon,
        street_address: None,
        city: Some("Test City".to_owned()),
        state: Some("CO".to_owned()),
        zip: None,
        country: "US".to_owned(),
        hours: Some("24 hours daily".to_owned()),
        phone: None,
        cards_accepted: None,
        fuels: vec![FuelOffer {
            fuel,
            metadata: FuelMetadata::Generic,
        }],
        status: StationStatus::Available,
        access: AccessType::Public,
        source: DataSource::Afdc,
        status_note: None,
        updated_at: None,
    }
}

#[test]
fn globe_and_offline_topo_styles_normalize_uris_and_stay_offline() {
    assert_eq!(
        normalize_pmtiles_uri("/data/colorado-topo.pmtiles"),
        "pmtiles://file:///data/colorado-topo.pmtiles"
    );
    assert_eq!(
        normalize_pmtiles_uri("file:///data/world.pmtiles"),
        "pmtiles://file:///data/world.pmtiles"
    );
    assert_eq!(
        normalize_pmtiles_uri("pmtiles://https://cdn.example/a.pmtiles"),
        "pmtiles://https://cdn.example/a.pmtiles"
    );
    assert_eq!(
        normalize_glyphs_url("/data/glyphs"),
        "file:///data/glyphs/{fontstack}/{range}.pbf"
    );

    let cfg = StyleConfig {
        theme: MapTheme::Dark,
        projection: MapProjection::Globe,
        basemap: BasemapSource::None,
        topo: TopoSource::OfflinePmTiles {
            uri: "/maps/co-dem.pmtiles".to_owned(),
            encoding: DemEncoding::Terrarium,
            enable_3d_terrain: true,
        },
        glyphs_url: None,
        show_sky: true,
        terrain_exaggeration: 1.5,
    };
    let raw = build_style_json(&cfg);
    let style: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(style["projection"]["type"], "globe");
    assert!(style.get("sky").is_some());
    assert!(style.get("glyphs").is_none());
    assert!(style["sources"].get("openmaptiles").is_none());
    assert_eq!(
        style["sources"]["topo_dem"]["url"],
        "pmtiles://file:///maps/co-dem.pmtiles"
    );
    assert_eq!(style["sources"]["topo_dem"]["encoding"], "terrarium");
    assert_eq!(style["terrain"]["source"], "topo_dem");
    assert!(style["sources"].get("driving_route").is_some());
    assert!(style["sources"].get("user_location").is_some());
    assert!(!raw.contains("https://"));

    let layer_ids: Vec<&str> = style["layers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|l| l["id"].as_str())
        .collect();
    assert!(layer_ids.contains(&"topo-color-relief"));
    assert!(layer_ids.contains(&"topo-hillshade"));
    assert!(layer_ids.contains(&"fuel-stations-pin"));
    assert!(!layer_ids.contains(&"fuel-cluster-count"));
    assert!(!layer_ids.contains(&"place-city"));
}

#[test]
fn offline_pack_install_persistence_and_resolution() {
    let dir = tempfile::tempdir().unwrap();
    let store = UserStore::open_in_memory().unwrap();
    let data = synthetic_pmtiles_v3();
    let sha = compute_sha256_hex(&data);
    let desc = OfflinePackDescriptor {
        id: "co-topo-z0-z9".to_owned(),
        name: "Colorado Topo DEM".to_owned(),
        kind: OfflinePackKind::RegionalTopoDem,
        region_code: "us-co".to_owned(),
        bounds: GeoBounds::new(37.0, -109.05, 41.0, -102.04),
        min_zoom: 0,
        max_zoom: 9,
        sha256: sha.clone(),
        byte_size: data.len() as u64,
        download_url: "packs/co-topo-z0-z9.pmtiles".to_owned(),
        attribution: "© Mapterhorn".to_owned(),
    };

    // Corrupt payload rejected.
    let mut bad_bytes = data.clone();
    bad_bytes[10] ^= 0xff;
    assert!(atomic_install_offline_pack(&bad_bytes, &desc, dir.path()).is_err());

    // Valid pack fails if PMTiles magic header is wrong even with matching SHA.
    let non_pmtiles = vec![1_u8; 160];
    let bad_magic_desc = OfflinePackDescriptor {
        id: "bad-magic".to_owned(),
        sha256: compute_sha256_hex(&non_pmtiles),
        byte_size: non_pmtiles.len() as u64,
        ..desc.clone()
    };
    assert!(atomic_install_offline_pack(&non_pmtiles, &bad_magic_desc, dir.path()).is_err());

    // Unsafe pack ID rejected.
    let bad_id_desc = OfflinePackDescriptor {
        id: "../escape".to_owned(),
        ..desc.clone()
    };
    assert!(atomic_install_offline_pack(&data, &bad_id_desc, dir.path()).is_err());

    let installed = atomic_install_offline_pack(&data, &desc, dir.path()).unwrap();
    store.record_offline_pack(&installed).unwrap();
    let list = store.list_offline_packs().unwrap();
    assert_eq!(list.len(), 1);

    let offline_cfg =
        resolve_style_config_for_packs(MapTheme::Light, MapProjection::Globe, false, true, &list);
    assert_eq!(offline_cfg.basemap, BasemapSource::None);
    assert!(offline_cfg.glyphs_url.is_none());
    assert!(matches!(
        offline_cfg.topo,
        TopoSource::OfflinePmTiles { .. }
    ));

    let online_cfg =
        resolve_style_config_for_packs(MapTheme::Light, MapProjection::Globe, true, true, &list);
    assert_eq!(online_cfg.basemap, BasemapSource::OpenFreeMap);
    assert!(matches!(online_cfg.topo, TopoSource::OfflinePmTiles { .. }));

    let path = std::path::PathBuf::from(&installed.local_path);
    assert!(path.exists());
    assert!(store.remove_offline_pack(&installed.id).unwrap().is_some());
    assert!(!path.exists());
    assert!(store.list_offline_packs().unwrap().is_empty());
}

#[test]
fn navigation_links_encode_labels_and_persist_preference() {
    let target = NavTarget {
        latitude: 39.7392,
        longitude: -104.9903,
        label: "Kum & Go E85 #42".to_owned(),
        address: Some("100 Main St, Denver".to_owned()),
    };
    let links = fuelmap_core::build_navigation_links(&target).unwrap();
    assert_eq!(links.len(), 3);
    assert!(
        links[0]
            .native_url
            .starts_with("maps://?daddr=39.739200,-104.990300")
    );
    assert!(links[0].native_url.contains("Kum%20%26%20Go%20E85%20%2342"));
    assert!(links[0].fallback_url.starts_with("https://maps.apple.com/"));
    assert!(links[1].native_url.starts_with("comgooglemaps://?"));
    assert!(
        links[1]
            .fallback_url
            .starts_with("https://www.google.com/maps/dir/")
    );
    assert!(
        links[2]
            .native_url
            .starts_with("waze://?ll=39.739200,-104.990300")
    );
    assert!(links[2].fallback_url.starts_with("https://waze.com/ul?"));

    let bad = NavTarget {
        latitude: 95.0,
        longitude: -104.0,
        label: "Invalid".to_owned(),
        address: None,
    };
    assert!(fuelmap_core::build_navigation_links(&bad).is_err());

    let store = UserStore::open_in_memory().unwrap();
    assert_eq!(store.preferred_nav_app().unwrap(), None);
    store.set_preferred_nav_app(Some(NavApp::Waze)).unwrap();
    assert_eq!(store.preferred_nav_app().unwrap(), Some(NavApp::Waze));
    store.set_preferred_nav_app(None).unwrap();
    assert_eq!(store.preferred_nav_app().unwrap(), None);
}

#[test]
fn driving_camera_geojson_and_corridor_search() {
    let city_fix = LocationFix {
        latitude: 39.7392,
        longitude: -104.9903,
        course_deg: Some(90.0),
        speed_mps: Some(8.0),
        horizontal_accuracy_m: Some(5.0),
    };
    let hwy_fix = LocationFix {
        speed_mps: Some(30.0),
        ..city_fix
    };
    assert!(compute_driving_camera(&city_fix, CameraFollowMode::Free, 800.0, 12.0, 0.0).is_none());

    let city_cam = compute_driving_camera(
        &city_fix,
        CameraFollowMode::DrivingCourseUp,
        800.0,
        12.0,
        0.0,
    )
    .unwrap();
    let hwy_cam = compute_driving_camera(
        &hwy_fix,
        CameraFollowMode::DrivingCourseUp,
        800.0,
        12.0,
        0.0,
    )
    .unwrap();
    assert!(city_cam.zoom > hwy_cam.zoom);
    assert!((city_cam.bearing_deg - 90.0).abs() < 1e-6);
    assert!((city_cam.pitch_deg - 52.0).abs() < 1e-6);
    assert!((city_cam.padding_bottom - 280.0).abs() < 1e-6);

    let loc_json = user_location_to_geojson(&city_fix);
    assert_eq!(loc_json["features"].as_array().unwrap().len(), 1);

    let route = DrivingRoute {
        provider: "stub".to_owned(),
        geometry: vec![[39.7392, -104.9903], [39.7392, -104.5]],
        total_distance_m: 42_000.0,
        total_duration_s: 1_800.0,
        steps: vec![RouteStep {
            instruction: "Head east".to_owned(),
            maneuver: ManeuverKind::Depart,
            distance_m: 42_000.0,
            duration_s: 1_800.0,
            location: [39.7392, -104.9903],
        }],
    };
    let route_json = route_to_geojson(&route);
    assert_eq!(route_json["features"][0]["geometry"]["type"], "LineString");

    let catalog = StationCatalog::from_stations(
        vec![
            make_station("far-east", 39.7400, -104.6000, FuelType::E85),
            make_station("near-start", 39.7410, -104.9500, FuelType::E85),
            make_station("off-route", 40.3000, -104.7500, FuelType::E85),
        ],
        1,
        None,
    );
    let hits = catalog.query_corridor(&route.geometry, 5.0, &StationFilter::default(), 10);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].0.id, "near-start");
    assert_eq!(hits[1].0.id, "far-east");
    assert!(hits[0].2 < hits[1].2);
}
