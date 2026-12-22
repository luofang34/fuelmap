//! Community station additions, overrides, validation, proximity dedup, and deterministic merging.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{
    AccessType, DataSource, EthanolBlend, FuelMetadata, FuelOffer, FuelType, Station, StationStatus,
};

const EARTH_RADIUS_METERS: f64 = 6_371_008.8;

/// New station stored at `data/community/additions/<uuid>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommunityAddition {
    /// Stable UUID identifier.
    pub id: String,
    /// Station display name.
    pub name: String,
    /// WGS84 latitude in degrees.
    pub latitude: f64,
    /// WGS84 longitude in degrees.
    pub longitude: f64,
    /// Street address if provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street_address: Option<String>,
    /// City if provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    /// State or province code if provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Postal code if provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zip: Option<String>,
    /// ISO country code (`"US"` or `"CA"`).
    pub country: String,
    /// Fuel offers at this station.
    pub fuels: Vec<FuelOffer>,
    /// Operating hours text if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<String>,
    /// Public telephone number if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    /// Public vs. private access.
    #[serde(default = "default_public")]
    pub access: AccessType,
    /// Operational status.
    #[serde(default = "default_available")]
    pub status: StationStatus,
    /// Verification flag (`true` once maintainer-merged with evidence).
    #[serde(default)]
    pub verified: bool,
    /// Optional status/pump note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_note: Option<String>,
    /// Optional RFC 3339 date/time updated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

const fn default_public() -> AccessType {
    AccessType::Public
}

const fn default_available() -> StationStatus {
    StationStatus::Available
}

/// Overlay edit applied to an existing AFDC station (`data/community/overrides/<afdc_id>.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommunityOverride {
    /// Target canonical station ID (e.g., `"afdc:12345"`).
    pub target_id: String,
    /// Optional corrected station name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Optional corrected coordinate pair `(latitude, longitude)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    /// Optional corrected longitude.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    /// Additional fuels to add to the station if missing upstream.
    #[serde(default)]
    pub add_fuels: Vec<FuelOffer>,
    /// Optional blender pump override flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blender_pump: Option<bool>,
    /// Optional extra ethanol blends discovered on-site.
    #[serde(default)]
    pub add_ethanol_blends: Vec<EthanolBlend>,
    /// Optional tested ethanol percentage (0..=100).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tested_e_pct: Option<u8>,
    /// Optional operational status override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<StationStatus>,
    /// Optional operating hours correction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<String>,
    /// Optional status note displayed in the detail sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_note: Option<String>,
    /// Optional RFC 3339 date/time updated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

/// Nearby station flagged by duplicate proximity checks.
#[derive(Clone, Debug, PartialEq)]
pub struct DuplicateMatch {
    /// Existing station ID.
    pub station_id: String,
    /// Existing station name.
    pub name: String,
    /// Distance in meters.
    pub distance_meters: f64,
}

/// Summary statistics returned by [`merge_station_sources`].
#[derive(Clone, Debug, PartialEq)]
pub struct MergeReport {
    /// Final merged station list.
    pub stations: Vec<Station>,
    /// Count of AFDC base stations.
    pub afdc_count: usize,
    /// Count of newly added OSM stations (deduped against AFDC).
    pub osm_added: usize,
    /// Count of community additions merged.
    pub community_added: usize,
    /// Count of community overrides applied.
    pub overrides_applied: usize,
    /// Override IDs whose target station was not present in the base dataset.
    pub orphan_overrides: Vec<String>,
}

/// Great-circle distance in meters between two WGS84 coordinates.
#[must_use]
pub fn haversine_meters(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().asin();
    EARTH_RADIUS_METERS * c
}

fn valid_na_coords(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && (18.0..=72.0).contains(&lat)
        && (-172.0..=-50.0).contains(&lon)
}

/// Validates a [`CommunityAddition`] against schema and North America bounds rules.
#[must_use]
pub fn validate_addition(add: &CommunityAddition) -> Vec<String> {
    let mut errors = Vec::new();
    if add.id.trim().is_empty() {
        errors.push("id must not be empty".to_owned());
    }
    if add.name.trim().is_empty() {
        errors.push("name must not be empty".to_owned());
    }
    if !valid_na_coords(add.latitude, add.longitude) {
        errors.push(format!(
            "coordinates ({}, {}) outside US/Canada bounds",
            add.latitude, add.longitude
        ));
    }
    if !matches!(add.country.as_str(), "US" | "CA") {
        errors.push("country must be \"US\" or \"CA\"".to_owned());
    }
    if add.fuels.is_empty() {
        errors.push("at least one fuel offer is required".to_owned());
    }
    errors
}

/// Validates a [`CommunityOverride`] record.
#[must_use]
pub fn validate_override(ov: &CommunityOverride) -> Vec<String> {
    let mut errors = Vec::new();
    if !ov.target_id.starts_with("afdc:") && !ov.target_id.starts_with("osm:") {
        errors.push("target_id must start with \"afdc:\" or \"osm:\"".to_owned());
    }
    if let (Some(lat), Some(lon)) = (ov.latitude, ov.longitude)
        && !valid_na_coords(lat, lon)
    {
        errors.push("override coordinates outside US/Canada bounds".to_owned());
    }
    if ov.latitude.is_some() != ov.longitude.is_some() {
        errors.push("latitude and longitude must both be provided together".to_owned());
    }
    if let Some(pct) = ov.tested_e_pct
        && pct > 100
    {
        errors.push("tested_e_pct must be in 0..=100".to_owned());
    }
    errors
}

/// Finds all stations within `threshold_meters` of `(lat, lon)`, sorted nearest first.
#[must_use]
pub fn find_nearby_duplicates(
    lat: f64,
    lon: f64,
    existing: &[Station],
    threshold_meters: f64,
) -> Vec<DuplicateMatch> {
    let mut hits: Vec<DuplicateMatch> = existing
        .iter()
        .filter_map(|st| {
            let distance_meters = haversine_meters(lat, lon, st.latitude, st.longitude);
            (distance_meters <= threshold_meters).then(|| DuplicateMatch {
                station_id: st.id.clone(),
                name: st.name.clone(),
                distance_meters,
            })
        })
        .collect();
    hits.sort_by(|a, b| a.distance_meters.total_cmp(&b.distance_meters));
    hits
}

/// Deterministically merges AFDC base stations, optional OSM stations, community additions, and
/// community overrides using a 150 m duplicate threshold.
#[must_use]
pub fn merge_station_sources(
    afdc: Vec<Station>,
    osm: Vec<Station>,
    additions: &[CommunityAddition],
    overrides: &[CommunityOverride],
) -> MergeReport {
    let afdc_count = afdc.len();
    let mut by_id: BTreeMap<String, Station> =
        afdc.into_iter().map(|st| (st.id.clone(), st)).collect();

    let mut osm_added = 0_usize;
    for candidate in osm {
        let nearby = by_id.values().any(|ex| {
            haversine_meters(
                ex.latitude,
                ex.longitude,
                candidate.latitude,
                candidate.longitude,
            ) <= 150.0
        });
        if nearby {
            if let Some(existing) = by_id.values_mut().find(|ex| {
                haversine_meters(
                    ex.latitude,
                    ex.longitude,
                    candidate.latitude,
                    candidate.longitude,
                ) <= 150.0
            }) {
                merge_missing_fuels(&mut existing.fuels, &candidate.fuels);
            }
        } else {
            by_id.insert(candidate.id.clone(), candidate);
            osm_added = osm_added.saturating_add(1);
        }
    }

    let mut community_added = 0_usize;
    for add in additions {
        if let Some(existing) = by_id.values_mut().find(|ex| {
            haversine_meters(ex.latitude, ex.longitude, add.latitude, add.longitude) <= 150.0
        }) {
            merge_missing_fuels(&mut existing.fuels, &add.fuels);
            if existing.hours.is_none() {
                existing.hours.clone_from(&add.hours);
            }
            if existing.phone.is_none() {
                existing.phone.clone_from(&add.phone);
            }
            if existing.status_note.is_none() {
                existing.status_note.clone_from(&add.status_note);
            }
            continue;
        }
        let station = Station {
            id: format!("community:{}", add.id),
            name: add.name.clone(),
            latitude: add.latitude,
            longitude: add.longitude,
            street_address: add.street_address.clone(),
            city: add.city.clone(),
            state: add.state.clone(),
            zip: add.zip.clone(),
            country: add.country.clone(),
            hours: add.hours.clone(),
            phone: add.phone.clone(),
            cards_accepted: None,
            fuels: add.fuels.clone(),
            status: add.status,
            access: add.access,
            source: if add.verified {
                DataSource::CommunityVerified
            } else {
                DataSource::CommunityReported
            },
            status_note: add.status_note.clone(),
            updated_at: add.updated_at.clone(),
        };
        by_id.insert(station.id.clone(), station);
        community_added = community_added.saturating_add(1);
    }

    let mut overrides_applied = 0_usize;
    let mut orphan_overrides = Vec::new();
    for ov in overrides {
        if let Some(st) = by_id.get_mut(&ov.target_id) {
            apply_override(st, ov);
            overrides_applied = overrides_applied.saturating_add(1);
        } else {
            orphan_overrides.push(ov.target_id.clone());
        }
    }

    MergeReport {
        stations: by_id.into_values().collect(),
        afdc_count,
        osm_added,
        community_added,
        overrides_applied,
        orphan_overrides,
    }
}

fn merge_missing_fuels(target: &mut Vec<FuelOffer>, incoming: &[FuelOffer]) {
    for offer in incoming {
        if !target.iter().any(|ex| ex.fuel == offer.fuel) {
            target.push(offer.clone());
        }
    }
}

fn apply_override(station: &mut Station, ov: &CommunityOverride) {
    if let Some(name) = &ov.name {
        station.name = name.clone();
    }
    if let (Some(lat), Some(lon)) = (ov.latitude, ov.longitude) {
        station.latitude = lat;
        station.longitude = lon;
    }
    if let Some(status) = ov.status {
        station.status = status;
    }
    if let Some(hours) = &ov.hours {
        station.hours = Some(hours.clone());
    }
    if let Some(note) = &ov.status_note {
        station.status_note = Some(note.clone());
    }
    if let Some(updated) = &ov.updated_at {
        station.updated_at = Some(updated.clone());
    }
    merge_missing_fuels(&mut station.fuels, &ov.add_fuels);
    for offer in &mut station.fuels {
        if offer.fuel == FuelType::E85
            && let FuelMetadata::Ethanol {
                blender_pump,
                other_blends,
                tested_e_pct,
            } = &mut offer.metadata
        {
            if let Some(flag) = ov.blender_pump {
                *blender_pump = flag;
            }
            for blend in &ov.add_ethanol_blends {
                if !other_blends.contains(blend) {
                    other_blends.push(*blend);
                }
            }
            if let Some(pct) = ov.tested_e_pct {
                *tested_e_pct = Some(pct);
            }
        }
    }
}
