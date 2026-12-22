//! FuelMap build-time and CI station catalog ingestion CLI.

mod afdc;
mod osm;
mod pages;

use std::fs;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use fuelmap_core::{
    CatalogWriter, CommunityAddition, CommunityOverride, FuelType, StationCatalog,
    find_nearby_duplicates, merge_station_sources, validate_addition, validate_override,
};

use afdc::{AFDC_API_URL, SecretApiKey, fetch_afdc_liquid_stations};
use osm::{OVERPASS_URL, fetch_osm_e15_stations};
use pages::render_status_html;

#[derive(Debug, Parser)]
#[command(
    name = "fuelmap-ingest",
    about = "Build and validate FuelMap station snapshots"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Fetch NLR AFDC (+ optional OSM E15), merge community overlays, and write SQLite/zst/manifest.
    Ingest {
        /// Output directory for `stations.sqlite`, `stations.sqlite.zst`, `manifest.json`, and `index.html`.
        #[arg(long)]
        output_dir: PathBuf,
        /// Community overlay directory containing `additions/` and `overrides/`.
        #[arg(long, default_value = "data/community")]
        community_dir: PathBuf,
        /// Also query OpenStreetMap Overpass for standalone `fuel:e15=yes` stations.
        #[arg(long)]
        include_osm_e15: bool,
        /// Treat Overpass errors as warnings rather than failing the snapshot build.
        #[arg(long)]
        osm_best_effort: bool,
        /// Minimum expected E85 station count sanity check.
        #[arg(long, default_value_t = 1000)]
        min_e85: u64,
        /// Minimum expected Biodiesel (BD) station count sanity check.
        #[arg(long, default_value_t = 500)]
        min_bd: u64,
        /// Minimum expected Renewable Diesel (RD) station count sanity check.
        #[arg(long, default_value_t = 200)]
        min_rd: u64,
    },
    /// Validate community JSON additions/overrides and optionally check 150 m proximity duplicates.
    ValidateCommunity {
        /// Community overlay directory containing `additions/` and `overrides/`.
        #[arg(long, default_value = "data/community")]
        community_dir: PathBuf,
        /// Optional existing `stations.sqlite` snapshot for proximity duplicate detection.
        #[arg(long)]
        catalog: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    let result = match cli.command {
        Command::Ingest {
            output_dir,
            community_dir,
            include_osm_e15,
            osm_best_effort,
            min_e85,
            min_bd,
            min_rd,
        } => {
            run_ingest(
                &output_dir,
                &community_dir,
                include_osm_e15,
                osm_best_effort,
                (min_e85, min_bd, min_rd),
            )
            .await
        }
        Command::ValidateCommunity {
            community_dir,
            catalog,
        } => run_validate(&community_dir, catalog.as_deref()),
    };

    if let Err(err) = result {
        tracing::error!("{err}");
        std::process::exit(1);
    }
}

async fn run_ingest(
    output_dir: &Path,
    community_dir: &Path,
    include_osm_e15: bool,
    osm_best_effort: bool,
    thresholds: (u64, u64, u64),
) -> Result<(), String> {
    let raw_key = std::env::var("NREL_API_KEY")
        .map_err(|_| "NREL_API_KEY environment variable is required".to_owned())?;
    let api_key = SecretApiKey::new(raw_key)
        .ok_or_else(|| "NREL_API_KEY environment variable is empty".to_owned())?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|err| format!("failed to build HTTP client: {err}"))?;

    tracing::info!("Fetching liquid alternative fuel stations from NLR AFDC");
    let afdc = fetch_afdc_liquid_stations(&client, &api_key, AFDC_API_URL).await?;
    tracing::info!(count = afdc.len(), "Fetched AFDC base stations");

    let osm = if include_osm_e15 {
        match fetch_osm_e15_stations(&client, OVERPASS_URL).await {
            Ok(stations) => {
                tracing::info!(count = stations.len(), "Fetched OSM E15 stations");
                stations
            }
            Err(err) if osm_best_effort => {
                tracing::warn!(error = %err, "Skipping OSM E15 enrichment (best-effort)");
                Vec::new()
            }
            Err(err) => return Err(err),
        }
    } else {
        Vec::new()
    };

    let (additions, overrides) = load_community(community_dir)?;
    let report = merge_station_sources(afdc, osm, &additions, &overrides);
    tracing::info!(
        afdc = report.afdc_count,
        osm_added = report.osm_added,
        community_added = report.community_added,
        overrides_applied = report.overrides_applied,
        total = report.stations.len(),
        "Merged station sources"
    );
    if !report.orphan_overrides.is_empty() {
        tracing::warn!(?report.orphan_overrides, "Unmatched community overrides");
    }

    let (min_e85, min_bd, min_rd) = thresholds;
    check_threshold(&report.stations, FuelType::E85, min_e85)?;
    check_threshold(&report.stations, FuelType::Biodiesel, min_bd)?;
    check_threshold(&report.stations, FuelType::RenewableDiesel, min_rd)?;

    let manifest = CatalogWriter::write_bundle(output_dir, &report.stations, None)
        .map_err(|err| format!("failed to write snapshot bundle: {err}"))?;
    let html = render_status_html(&manifest);
    fs::write(output_dir.join("index.html"), html)
        .map_err(|err| format!("failed to write index.html: {err}"))?;

    tracing::info!(
        total = manifest.total_stations,
        bytes = manifest.byte_size,
        sha256 = %manifest.sha256,
        "Snapshot bundle published"
    );
    Ok(())
}

fn check_threshold(
    stations: &[fuelmap_core::Station],
    fuel: FuelType,
    min: u64,
) -> Result<(), String> {
    let actual = stations.iter().filter(|s| s.offers_fuel(fuel)).count() as u64;
    if actual < min {
        return Err(format!(
            "sanity check failed for {}: got {actual}, expected at least {min}",
            fuel.code()
        ));
    }
    Ok(())
}

fn run_validate(community_dir: &Path, catalog_path: Option<&Path>) -> Result<(), String> {
    let (additions, overrides) = load_community(community_dir)?;
    let mut errors = Vec::new();
    for add in &additions {
        for err in validate_addition(add) {
            errors.push(format!("addition {}: {err}", add.id));
        }
    }
    for ov in &overrides {
        for err in validate_override(ov) {
            errors.push(format!("override {}: {err}", ov.target_id));
        }
    }
    if let Some(path) = catalog_path {
        let catalog = StationCatalog::open_readonly(path)
            .map_err(|err| format!("failed to open catalog: {err}"))?;
        for add in &additions {
            let dupes =
                find_nearby_duplicates(add.latitude, add.longitude, catalog.all_stations(), 150.0);
            for d in dupes {
                tracing::warn!(
                    addition = %add.id,
                    existing = %d.station_id,
                    distance_m = d.distance_meters,
                    "Nearby existing station within 150m; consider using an override"
                );
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    tracing::info!(
        additions = additions.len(),
        overrides = overrides.len(),
        "Community overlays valid"
    );
    Ok(())
}

fn load_community(dir: &Path) -> Result<(Vec<CommunityAddition>, Vec<CommunityOverride>), String> {
    let additions = load_json_dir(&dir.join("additions"))?;
    let overrides = load_json_dir(&dir.join("overrides"))?;
    Ok((additions, overrides))
}

fn load_json_dir<T: for<'de> serde::Deserialize<'de>>(dir: &Path) -> Result<Vec<T>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(dir).map_err(|err| format!("read_dir {}: {err}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("dir entry error: {err}"))?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read(&path).map_err(|err| format!("read {}: {err}", path.display()))?;
        let parsed: T = serde_json::from_slice(&raw)
            .map_err(|err| format!("parse {}: {err}", path.display()))?;
        out.push(parsed);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fuelmap_core::EthanolBlend;

    #[test]
    fn parses_afdc_liquid_fuels_and_blender_metadata() {
        let fixture = serde_json::json!({
            "total_results": 3,
            "fuel_stations": [
                {
                    "id": 101,
                    "station_name": "Midwest Flex",
                    "latitude": 41.5,
                    "longitude": -93.6,
                    "city": "Des Moines",
                    "state": "IA",
                    "country": "US",
                    "fuel_type_code": "E85",
                    "status_code": "E",
                    "access_code": "public",
                    "e85_blender_pump": true,
                    "e85_other_ethanol_blends": ["E15", "E30-E35", "E40-Plus"]
                },
                {
                    "id": 102,
                    "station_name": "Green Fleet",
                    "latitude": 47.6,
                    "longitude": -122.3,
                    "country": "US",
                    "fuel_type_code": "BD",
                    "status_code": "E",
                    "access_code": "public",
                    "bd_blends": "B20"
                },
                {
                    "id": 103,
                    "station_name": "Sierra RD",
                    "latitude": 38.7,
                    "longitude": -120.8,
                    "country": "US",
                    "fuel_type_code": "RD",
                    "status_code": "E",
                    "access_code": "public",
                    "rd_blends": "R99"
                }
            ]
        });
        let raw = serde_json::to_vec(&fixture).unwrap_or_default();
        let stations = afdc::parse_afdc_json(&raw);
        assert!(stations.is_ok());
        if let Ok(list) = stations {
            assert_eq!(list.len(), 3);
            let e85 = list.iter().find(|s| s.id == "afdc:101");
            assert!(e85.is_some());
            if let Some(st) = e85 {
                assert!(st.offers_fuel(FuelType::E85));
                assert!(st.offers_fuel(FuelType::E15));
                assert!(st.offers_fuel(FuelType::E50));
                assert!(st.has_blender_pump());
                if let Some(offer) = st.fuels.iter().find(|f| f.fuel == FuelType::E85)
                    && let fuelmap_core::FuelMetadata::Ethanol { other_blends, .. } =
                        &offer.metadata
                {
                    assert!(other_blends.contains(&EthanolBlend::E30To35));
                }
            }
        }
    }

    #[test]
    fn secret_key_debug_is_redacted() {
        let key = SecretApiKey::new("super-secret-value-123".to_owned());
        assert!(key.is_some());
        if let Some(k) = key {
            assert_eq!(format!("{k:?}"), "SecretApiKey([REDACTED])");
        }
    }

    #[test]
    fn rejects_truncated_afdc_response() {
        let raw = br#"{"total_results": 10, "fuel_stations": []}"#;
        assert!(afdc::parse_afdc_json(raw).is_err());
    }

    #[test]
    fn parses_overpass_e85_e15_and_deduplicates_elements() {
        let fixture = serde_json::json!({
            "elements": [
                {
                    "type": "node",
                    "id": 1,
                    "lat": 38.427,
                    "lon": -78.875,
                    "tags": { "name": "Dual Fuel", "fuel:e85": "yes", "fuel:e15": "yes" }
                },
                {
                    "type": "node",
                    "id": 1,
                    "lat": 38.427,
                    "lon": -78.875,
                    "tags": { "name": "Dual Fuel", "fuel:e85": "yes", "fuel:e15": "yes" }
                },
                {
                    "type": "way",
                    "id": 2,
                    "center": { "lat": 39.0, "lon": -79.0 },
                    "tags": { "fuel:e85": "yes" }
                },
                {
                    "type": "node",
                    "id": 3,
                    "lat": 40.0,
                    "lon": -80.0,
                    "tags": { "fuel:e15": "yes" }
                },
                {
                    "type": "node",
                    "id": 4,
                    "lat": 41.0,
                    "lon": -81.0,
                    "tags": { "name": "Gas Only" }
                }
            ]
        });
        let raw = serde_json::to_vec(&fixture).unwrap_or_default();
        let parsed = osm::parse_overpass_json(&raw);
        assert!(parsed.is_ok());
        if let Ok(list) = parsed {
            assert_eq!(list.len(), 3);
            let dual = list.iter().find(|s| s.id == "osm:node:1");
            assert!(dual.is_some());
            if let Some(st) = dual {
                assert!(st.offers_fuel(FuelType::E85));
                assert!(st.offers_fuel(FuelType::E15));
            }
            let e85 = list.iter().find(|s| s.id == "osm:way:2");
            assert!(e85.is_some());
            if let Some(st) = e85 {
                assert_eq!(st.name, "E85 Station");
                assert!(st.offers_fuel(FuelType::E85));
                assert!(!st.offers_fuel(FuelType::E15));
            }
            let e15 = list.iter().find(|s| s.id == "osm:node:3");
            assert!(e15.is_some());
            if let Some(st) = e15 {
                assert_eq!(st.name, "E15 Station");
                assert!(st.offers_fuel(FuelType::E15));
                assert!(!st.offers_fuel(FuelType::E85));
            }
        }
    }
}
