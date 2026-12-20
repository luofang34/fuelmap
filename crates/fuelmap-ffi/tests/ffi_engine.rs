//! Integration tests covering `FuelMapEngine` UniFFI surface end-to-end.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use fuelmap_core::{
    AccessType, CatalogWriter, DOC_FAVORITES, DataSource, EthanolBlend, FuelMetadata, FuelOffer,
    FuelType, Station, StationStatus, SyncPullWire, SyncPushWire, SyncServerOpWire,
};
use fuelmap_ffi::{
    FfiBasemapSource, FfiBlendInput, FfiFuelType, FfiGeoBounds, FfiMapTheme, FfiStationFilter,
    FfiVehicleProfile, FuelMapEngine,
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
    assert_eq!(engine_a.pin_sprites().len(), 6);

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
