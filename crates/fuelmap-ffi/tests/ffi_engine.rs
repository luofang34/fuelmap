//! Integration tests covering `FuelMapEngine` UniFFI surface end-to-end.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use fuelmap_core::{
    AccessType, CatalogWriter, DOC_FAVORITES, DataSource, EthanolBlend, FuelMetadata, FuelOffer,
    FuelType, GeoBounds, OfflinePackDescriptor, OfflinePackKind, Station, StationStatus,
    SyncPullWire, SyncPushWire, SyncServerOpWire, compute_sha256_hex,
};
use fuelmap_ffi::{
    FfiBasemapSource, FfiBlendInput, FfiCameraFollowMode, FfiCoord, FfiFuelType, FfiGeoBounds,
    FfiLocationFix, FfiMapProjection, FfiMapTheme, FfiNavApp, FfiNavTarget, FfiStationFilter,
    FfiTopoSource, FfiVehicleProfile, FuelMapEngine,
};

fn test_stations() -> Vec<Station> {
    vec![
        Station {
            id: "afdc:101".to_owned(),
            name: "Heartland E85".to_owned(),
            latitude: 41.5868,
            longitude: -93.6250,
            street_address: Some("100 Grand Ave".to_owned()),
            city: Some("Des Moines".to_owned()),
            state: Some("IA".to_owned()),
            zip: Some("50309".to_owned()),
            country: "US".to_owned(),
            hours: Some("24 hours daily".to_owned()),
            phone: None,
            cards_accepted: Some("V MC".to_owned()),
            fuels: vec![FuelOffer {
                fuel: FuelType::E85,
                metadata: FuelMetadata::Ethanol {
                    blender_pump: true,
                    other_blends: vec![EthanolBlend::E15, EthanolBlend::E40Plus],
                    tested_e_pct: Some(78),
                },
            }],
            status: StationStatus::Available,
            access: AccessType::Public,
            source: DataSource::Afdc,
            status_note: None,
            updated_at: Some("2026-12-20T06:00:00Z".to_owned()),
        },
        Station {
            id: "afdc:102".to_owned(),
            name: "Pacific RD".to_owned(),
            latitude: 37.7749,
            longitude: -122.4194,
            street_address: Some("200 Market St".to_owned()),
            city: Some("San Francisco".to_owned()),
            state: Some("CA".to_owned()),
            zip: Some("94105".to_owned()),
            country: "US".to_owned(),
            hours: None,
            phone: None,
            cards_accepted: None,
            fuels: vec![FuelOffer {
                fuel: FuelType::RenewableDiesel,
                metadata: FuelMetadata::RenewableDiesel {
                    blends: Some("R99".to_owned()),
                },
            }],
            status: StationStatus::Available,
            access: AccessType::Public,
            source: DataSource::Afdc,
            status_note: None,
            updated_at: Some("2026-12-20T06:00:00Z".to_owned()),
        },
    ]
}

#[test]
fn ffi_engine_end_to_end_catalog_blend_style_and_sync() {
    let dir = tempfile::tempdir().unwrap();
    let bundle_dir = dir.path().join("bundle");
    let manifest = CatalogWriter::write_bundle(&bundle_dir, &test_stations(), None).unwrap();
    let zst_bytes = std::fs::read(bundle_dir.join("stations.sqlite.zst")).unwrap();
    let manifest_json = serde_json::to_string(&manifest).unwrap();

    let installed_path = dir.path().join("stations.sqlite");
    let user_a_path = dir.path().join("user_a.sqlite");
    let user_b_path = dir.path().join("user_b.sqlite");

    let engine_a = FuelMapEngine::new(None, user_a_path.to_string_lossy().into_owned()).unwrap();
    assert_eq!(engine_a.station_count().unwrap(), 0);

    let installed = engine_a
        .install_compressed_snapshot(
            zst_bytes,
            manifest_json,
            installed_path.to_string_lossy().into_owned(),
        )
        .unwrap();
    assert_eq!(installed.total_stations, 2);
    assert_eq!(engine_a.station_count().unwrap(), 2);

    let bounds = FfiGeoBounds {
        south: 41.0,
        west: -94.0,
        north: 42.0,
        east: -93.0,
    };
    let filter = FfiStationFilter {
        fuel_types: vec![FfiFuelType::E85],
        blender_pump_only: true,
        ..FfiStationFilter::default()
    };
    let bbox_hits = engine_a.query_bbox(bounds, filter.clone(), 10).unwrap();
    assert_eq!(bbox_hits.len(), 1);
    assert_eq!(bbox_hits[0].id, "afdc:101");

    let geojson_str = engine_a.query_bbox_geojson(bounds, filter, 10).unwrap();
    assert!(geojson_str.contains("Heartland E85"));

    let nearest = engine_a
        .query_nearest(41.5868, -93.6250, 20.0, FfiStationFilter::default(), 5)
        .unwrap();
    assert_eq!(nearest.len(), 1);
    assert!(nearest[0].distance_km < 0.1);

    let search_hits = engine_a
        .search_stations(
            FfiStationFilter {
                search_query: Some("San Francisco".to_owned()),
                ..FfiStationFilter::default()
            },
            10,
        )
        .unwrap();
    assert_eq!(search_hits.len(), 1);
    assert_eq!(search_hits[0].id, "afdc:102");

    let style = engine_a.build_style_json(FfiMapTheme::Dark, FfiBasemapSource::OpenFreeMap, None);
    assert!(style.contains("FuelMap Dark"));
    assert!(style.contains("road-shields"));
    assert_eq!(engine_a.pin_sprites().len(), 6);
    let shield = engine_a
        .render_road_shield("roadshield:US:I|95|".to_owned(), 2.0)
        .expect("Interstate 95 shield should render");
    assert!(shield.width > 8 && shield.height > 8);
    assert!(
        engine_a
            .render_road_shield("roadshield:UNKNOWN:FOO|1|".to_owned(), 2.0)
            .is_none()
    );

    let plan = engine_a
        .calculate_ethanol_blend(FfiBlendInput {
            tank_gallons: 16.0,
            current_gallons: 4.0,
            current_e_pct: 10.0,
            target_e_pct: 50.0,
            e85_pump_e_pct: 85.0,
            base_gas_e_pct: 10.0,
        })
        .unwrap();
    assert!((plan.achieved_e_pct - 50.0).abs() < 1e-6);

    assert!(engine_a.toggle_favorite("afdc:101".to_owned()).unwrap());
    engine_a
        .set_station_note("afdc:101".to_owned(), "Pump 3 blender".to_owned(), Some(78))
        .unwrap();
    engine_a
        .upsert_vehicle(FfiVehicleProfile {
            id: "v1".to_owned(),
            name: "GR86 E50".to_owned(),
            tank_gallons: 13.2,
            target_e_pct: 50.0,
            default_e85_pct: 80.0,
        })
        .unwrap();
    assert_eq!(engine_a.list_vehicles().unwrap().len(), 1);

    let smk = vec![42_u8; 32];
    let push_json = engine_a
        .build_encrypted_sync_push_json(
            "user-1".to_owned(),
            DOC_FAVORITES.to_owned(),
            smk.clone(),
            false,
        )
        .unwrap();
    let push: SyncPushWire = serde_json::from_str(&push_json).unwrap();
    let pull = SyncPullWire {
        doc_id: DOC_FAVORITES.to_owned(),
        server_seq: 1,
        snapshot_b64: None,
        ops: push
            .ops
            .into_iter()
            .enumerate()
            .map(|(i, op)| SyncServerOpWire {
                server_seq: i as u64 + 1,
                op_id: op.op_id,
                payload_b64: op.payload_b64,
            })
            .collect(),
        etag: Some("W/\"1\"".to_owned()),
    };

    let engine_b = FuelMapEngine::new(
        Some(installed_path.to_string_lossy().into_owned()),
        user_b_path.to_string_lossy().into_owned(),
    )
    .unwrap();
    engine_b
        .apply_encrypted_sync_pull_json(
            "user-1".to_owned(),
            serde_json::to_string(&pull).unwrap(),
            smk,
        )
        .unwrap();
    assert_eq!(engine_b.list_favorites().unwrap().len(), 1);
    assert_eq!(engine_b.list_favorites().unwrap()[0].station_id, "afdc:101");
}

#[test]
fn ffi_globe_offline_packs_navigation_and_driving() {
    let dir = tempfile::tempdir().unwrap();
    let bundle_dir = dir.path().join("bundle");
    let manifest = CatalogWriter::write_bundle(&bundle_dir, &test_stations(), None).unwrap();
    let zst_bytes = std::fs::read(bundle_dir.join("stations.sqlite.zst")).unwrap();
    let installed_catalog = dir.path().join("stations.sqlite");
    let user_db = dir.path().join("user.sqlite");
    let packs_dir = dir.path().join("packs");

    let engine = FuelMapEngine::new(None, user_db.to_string_lossy().into_owned()).unwrap();
    let _ = engine
        .install_compressed_snapshot(
            zst_bytes,
            serde_json::to_string(&manifest).unwrap(),
            installed_catalog.to_string_lossy().into_owned(),
        )
        .unwrap();

    // Install synthetic PMTiles v3 topo DEM pack and resolve offline style.
    let mut pmtiles = vec![0_u8; 160];
    pmtiles[0..7].copy_from_slice(b"PMTiles");
    pmtiles[7] = 3;
    let desc = OfflinePackDescriptor {
        id: "midwest-topo".to_owned(),
        name: "Midwest Topo".to_owned(),
        kind: OfflinePackKind::RegionalTopoDem,
        region_code: "us-mw".to_owned(),
        bounds: GeoBounds::new(40.0, -96.0, 44.0, -90.0),
        min_zoom: 0,
        max_zoom: 8,
        sha256: compute_sha256_hex(&pmtiles),
        byte_size: pmtiles.len() as u64,
        download_url: "packs/midwest-topo.pmtiles".to_owned(),
        attribution: "© Mapterhorn".to_owned(),
    };
    let installed_pack = engine
        .install_offline_pack(
            pmtiles,
            serde_json::to_string(&desc).unwrap(),
            packs_dir.to_string_lossy().into_owned(),
        )
        .unwrap();
    assert_eq!(installed_pack.id, "midwest-topo");
    assert_eq!(engine.list_offline_packs().unwrap().len(), 1);

    let cfg = engine
        .resolve_style_config(FfiMapTheme::Dark, FfiMapProjection::Globe, false, true)
        .unwrap();
    assert_eq!(cfg.basemap, FfiBasemapSource::None);
    assert!(matches!(cfg.topo, FfiTopoSource::OfflinePmTiles { .. }));
    let style_json = engine.build_style_json_v2(cfg);
    assert!(style_json.contains("\"globe\""));
    assert!(style_json.contains("pmtiles://file://"));
    assert!(!style_json.contains("https://"));

    assert!(
        engine
            .remove_offline_pack("midwest-topo".to_owned())
            .unwrap()
    );
    assert!(engine.list_offline_packs().unwrap().is_empty());

    // Navigation links & preference persistence.
    let links = engine
        .build_navigation_links(FfiNavTarget {
            latitude: 41.5868,
            longitude: -93.6250,
            label: "Heartland E85".to_owned(),
            address: Some("100 Grand Ave".to_owned()),
        })
        .unwrap();
    assert_eq!(links.len(), 3);
    engine
        .set_preferred_nav_app(Some(FfiNavApp::GoogleMaps))
        .unwrap();
    assert_eq!(
        engine.preferred_nav_app().unwrap(),
        Some(FfiNavApp::GoogleMaps)
    );

    // Driving Course-Up camera, location GeoJSON, and corridor search.
    let fix = FfiLocationFix {
        latitude: 41.5868,
        longitude: -93.6250,
        course_deg: Some(180.0),
        speed_mps: Some(28.0),
        horizontal_accuracy_m: Some(6.0),
    };
    let cam = engine
        .compute_driving_camera(fix, FfiCameraFollowMode::DrivingCourseUp, 900.0, 14.0, 0.0)
        .unwrap();
    assert!((cam.bearing_deg - 180.0).abs() < 1e-6);
    assert!(cam.padding_bottom > 250.0);
    let loc_geo = engine.user_location_geojson(fix).unwrap();
    assert!(loc_geo.contains("Point"));

    let corridor = engine
        .query_corridor(
            vec![
                FfiCoord {
                    latitude: 41.5,
                    longitude: -93.625,
                },
                FfiCoord {
                    latitude: 41.7,
                    longitude: -93.625,
                },
            ],
            5.0,
            FfiStationFilter::default(),
            10,
        )
        .unwrap();
    assert_eq!(corridor.len(), 1);
    assert_eq!(corridor[0].station.id, "afdc:101");
}
