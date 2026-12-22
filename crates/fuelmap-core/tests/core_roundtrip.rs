//! Integration tests covering catalog round-trip, atomic sync, style builder, community merge,
//! and multi-device encrypted Loro CRDT convergence.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use fuelmap_core::{
    AccessType, BasemapSource, CatalogWriter, CommunityAddition, CommunityOverride, DOC_FAVORITES,
    DOC_NOTES, DataSource, E2eeKeyMaterial, EthanolBlend, FuelMetadata, FuelOffer, FuelType,
    GeoBounds, MapTheme, Station, StationCatalog, StationFilter, StationStatus, SyncPullWire,
    SyncServerOpWire, UserStore, atomic_install_compressed_snapshot, build_map_style_json,
    generate_fuel_pin_sprites, merge_station_sources, stations_to_geojson, validate_addition,
    validate_override,
};
use serde_json::Value;

fn sample_station(id: &str, lat: f64, lon: f64, fuel: FuelType, blender: bool) -> Station {
    let metadata = match fuel {
        FuelType::E85 => FuelMetadata::Ethanol {
            blender_pump: blender,
            other_blends: if blender {
                vec![EthanolBlend::E15, EthanolBlend::E40Plus]
            } else {
                vec![]
            },
            tested_e_pct: None,
        },
        _ => FuelMetadata::Generic,
    };
    Station {
        id: id.to_owned(),
        name: format!("Station {id}"),
        latitude: lat,
        longitude: lon,
        street_address: Some("100 Main St".to_owned()),
        city: Some("Des Moines".to_owned()),
        state: Some("IA".to_owned()),
        zip: Some("50309".to_owned()),
        country: "US".to_owned(),
        hours: Some("24 hours daily".to_owned()),
        phone: None,
        cards_accepted: Some("V MC".to_owned()),
        fuels: vec![FuelOffer { fuel, metadata }],
        status: StationStatus::Available,
        access: AccessType::Public,
        source: DataSource::Afdc,
        status_note: None,
        updated_at: Some("2026-12-20T06:00:00Z".to_owned()),
    }
}

#[test]
fn catalog_bundle_atomic_install_and_spatial_queries() {
    let dir = tempfile::tempdir().unwrap();
    let stations = vec![
        sample_station("afdc:1", 41.5868, -93.6250, FuelType::E85, true),
        sample_station("afdc:2", 41.6005, -93.6091, FuelType::Biodiesel, false),
        sample_station(
            "afdc:3",
            34.0522,
            -118.2437,
            FuelType::RenewableDiesel,
            false,
        ),
    ];
    let manifest =
        CatalogWriter::write_bundle(dir.path(), &stations, Some("2026-12-20T06:00:00Z")).unwrap();
    assert_eq!(manifest.total_stations, 3);
    assert_eq!(manifest.counts.get("E85"), Some(&1));

    let zst_bytes = std::fs::read(dir.path().join("stations.sqlite.zst")).unwrap();
    let target = dir.path().join("installed.sqlite");
    atomic_install_compressed_snapshot(&zst_bytes, &manifest, &target).unwrap();

    // Corrupt checksum must fail closed without destroying the installed DB.
    let mut bad_manifest = manifest.clone();
    bad_manifest.sha256 = "0".repeat(64);
    assert!(atomic_install_compressed_snapshot(&zst_bytes, &bad_manifest, &target).is_err());

    let catalog = StationCatalog::open_readonly(&target).unwrap();
    assert_eq!(catalog.len(), 3);
    let bounds = GeoBounds::new(41.0, -94.0, 42.0, -93.0).unwrap();
    let filter = StationFilter {
        fuel_types: vec![FuelType::E85],
        blender_pump_only: true,
        open_24h_only: true,
        ..StationFilter::default()
    };
    let hits = catalog.query_bbox(bounds, &filter, 10);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "afdc:1");

    let nearest = catalog.query_nearest(41.5868, -93.6250, 10.0, &StationFilter::default(), 5);
    assert_eq!(nearest.len(), 2);
    assert_eq!(nearest[0].0.id, "afdc:1");

    let geojson = stations_to_geojson(&hits);
    assert_eq!(geojson["features"].as_array().unwrap().len(), 1);
}

#[test]
fn style_builder_openfreemap_pmtiles_and_sprites() {
    let light_json = build_map_style_json(MapTheme::Light, &BasemapSource::OpenFreeMap, None);
    let light: Value = serde_json::from_str(&light_json).unwrap();
    assert_eq!(light["version"], 8);
    assert!(
        light["sources"]["openmaptiles"]["url"]
            .as_str()
            .unwrap()
            .contains("openfreemap.org")
    );

    let dark_json = build_map_style_json(
        MapTheme::Dark,
        &BasemapSource::PmTiles {
            uri: "file:///maps/world.pmtiles".to_owned(),
        },
        None,
    );
    let dark: Value = serde_json::from_str(&dark_json).unwrap();
    assert_eq!(
        dark["sources"]["openmaptiles"]["url"],
        "pmtiles://file:///maps/world.pmtiles"
    );

    let sprites = generate_fuel_pin_sprites();
    assert_eq!(sprites.len(), 6);
    assert!(
        sprites
            .iter()
            .all(|s| s.rgba.len() == (s.width * s.height * 4) as usize)
    );
}

#[test]
fn community_validation_and_merge_overrides() {
    let afdc = vec![sample_station("afdc:10", 40.0, -90.0, FuelType::E85, false)];
    let add = CommunityAddition {
        id: "uuid-1".to_owned(),
        name: "Retail E15".to_owned(),
        latitude: 41.0,
        longitude: -91.0,
        street_address: None,
        city: Some("Cedar Rapids".to_owned()),
        state: Some("IA".to_owned()),
        zip: None,
        country: "US".to_owned(),
        fuels: vec![FuelOffer {
            fuel: FuelType::E15,
            metadata: FuelMetadata::Generic,
        }],
        hours: Some("24 hours daily".to_owned()),
        phone: Some("540-555-0100".to_owned()),
        access: AccessType::Public,
        status: StationStatus::Available,
        verified: true,
        status_note: None,
        updated_at: None,
    };
    assert!(validate_addition(&add).is_empty());

    let near_afdc_add = CommunityAddition {
        id: "uuid-near".to_owned(),
        name: "Nearby Duplicate".to_owned(),
        latitude: 40.0005,
        longitude: -90.0005,
        street_address: None,
        city: Some("Test".to_owned()),
        state: Some("IL".to_owned()),
        zip: None,
        country: "US".to_owned(),
        fuels: vec![FuelOffer {
            fuel: FuelType::E15,
            metadata: FuelMetadata::Generic,
        }],
        hours: Some("24 hours daily".to_owned()),
        phone: Some("555-0199".to_owned()),
        access: AccessType::Public,
        status: StationStatus::Available,
        verified: true,
        status_note: Some("Community E15 confirmation".to_owned()),
        updated_at: None,
    };

    let ov = CommunityOverride {
        target_id: "afdc:10".to_owned(),
        name: None,
        latitude: None,
        longitude: None,
        add_fuels: vec![FuelOffer {
            fuel: FuelType::E50,
            metadata: FuelMetadata::Generic,
        }],
        blender_pump: Some(true),
        add_ethanol_blends: vec![EthanolBlend::E40Plus],
        tested_e_pct: Some(78),
        status: None,
        hours: None,
        status_note: Some("Tested E78".to_owned()),
        updated_at: None,
    };
    assert!(validate_override(&ov).is_empty());

    let report = merge_station_sources(afdc, vec![], &[add, near_afdc_add], &[ov]);
    assert_eq!(report.stations.len(), 2);
    assert_eq!(report.community_added, 1);
    assert_eq!(report.overrides_applied, 1);
    let comm = report
        .stations
        .iter()
        .find(|s| s.id == "community:uuid-1")
        .unwrap();
    assert_eq!(comm.phone.as_deref(), Some("540-555-0100"));
    let updated = report.stations.iter().find(|s| s.id == "afdc:10").unwrap();
    assert!(updated.has_blender_pump());
    assert!(updated.offers_fuel(FuelType::E50));
    assert!(updated.offers_fuel(FuelType::E15));
    assert_eq!(updated.phone.as_deref(), Some("555-0199"));
}

#[test]
fn loro_user_store_converges_over_encrypted_doc_sync() {
    let keys = E2eeKeyMaterial::from_smk([7_u8; 32]);
    let user_id = "sub-test-user";
    let device_a = UserStore::open_in_memory().unwrap();
    let device_b = UserStore::open_in_memory().unwrap();

    assert!(device_a.toggle_favorite("afdc:1").unwrap());
    assert!(device_b.toggle_favorite("afdc:2").unwrap());
    device_a
        .set_station_note("afdc:1", "Pump 4 blender", Some(76))
        .unwrap();

    let push_a_fav = device_a
        .build_encrypted_push(user_id, DOC_FAVORITES, &keys, false)
        .unwrap();
    let push_b_fav = device_b
        .build_encrypted_push(user_id, DOC_FAVORITES, &keys, false)
        .unwrap();

    let mut ops_for_b = Vec::new();
    for (idx, op) in push_a_fav.ops.into_iter().enumerate() {
        ops_for_b.push(SyncServerOpWire {
            server_seq: idx as u64 + 1,
            op_id: op.op_id,
            payload_b64: op.payload_b64,
        });
    }
    let mut ops_for_a = Vec::new();
    for (idx, op) in push_b_fav.ops.into_iter().enumerate() {
        ops_for_a.push(SyncServerOpWire {
            server_seq: idx as u64 + 1,
            op_id: op.op_id,
            payload_b64: op.payload_b64,
        });
    }

    device_b
        .apply_encrypted_pull(
            user_id,
            &SyncPullWire {
                doc_id: DOC_FAVORITES.to_owned(),
                server_seq: 1,
                snapshot_b64: None,
                ops: ops_for_b,
                etag: Some("W/\"1\"".to_owned()),
            },
            &keys,
        )
        .unwrap();
    device_a
        .apply_encrypted_pull(
            user_id,
            &SyncPullWire {
                doc_id: DOC_FAVORITES.to_owned(),
                server_seq: 1,
                snapshot_b64: None,
                ops: ops_for_a,
                etag: Some("W/\"1\"".to_owned()),
            },
            &keys,
        )
        .unwrap();

    assert_eq!(device_a.list_favorites().unwrap().len(), 2);
    assert_eq!(device_b.list_favorites().unwrap().len(), 2);

    // Verify per-doc key isolation: decrypting a favorites op under notes doc must fail.
    let push_a_note = device_a
        .build_encrypted_push(user_id, DOC_NOTES, &keys, true)
        .unwrap();
    assert!(push_a_note.compact_snapshot_b64.is_some());
    let wrong_doc_pull = SyncPullWire {
        doc_id: DOC_FAVORITES.to_owned(),
        server_seq: 2,
        snapshot_b64: push_a_note.compact_snapshot_b64.clone(),
        ops: vec![],
        etag: None,
    };
    assert!(
        device_b
            .apply_encrypted_pull(user_id, &wrong_doc_pull, &keys)
            .is_err()
    );

    let right_note_pull = SyncPullWire {
        doc_id: DOC_NOTES.to_owned(),
        server_seq: 1,
        snapshot_b64: push_a_note.compact_snapshot_b64,
        ops: vec![],
        etag: None,
    };
    device_b
        .apply_encrypted_pull(user_id, &right_note_pull, &keys)
        .unwrap();
    let note = device_b.get_station_note("afdc:1").unwrap().unwrap();
    assert_eq!(note.note, "Pump 4 blender");
    assert_eq!(note.tested_e_pct, Some(76));
}
