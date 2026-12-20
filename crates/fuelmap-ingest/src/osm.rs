//! Optional OpenStreetMap Overpass fetcher for standalone retail E15 (`fuel:e15=yes`) pumps.

use std::collections::BTreeMap;

use fuelmap_core::{
    AccessType, DataSource, FuelMetadata, FuelOffer, FuelType, Station, StationStatus,
};
use serde::Deserialize;

/// Default public Overpass API interpreter endpoint.
pub const OVERPASS_URL: &str = "https://overpass-api.de/api/interpreter";

const E15_QUERY: &str = r#"[out:json][timeout:60];
(
  node["amenity"="fuel"]["fuel:e15"="yes"](24.0,-125.0,50.0,-66.0);
  way["amenity"="fuel"]["fuel:e15"="yes"](24.0,-125.0,50.0,-66.0);
);
out center tags;"#;

#[derive(Debug, Deserialize)]
struct OverpassResponse {
    #[serde(default)]
    elements: Vec<OverpassElement>,
}

#[derive(Debug, Deserialize)]
struct OverpassElement {
    #[serde(rename = "type")]
    kind: String,
    id: u64,
    lat: Option<f64>,
    lon: Option<f64>,
    center: Option<OverpassCenter>,
    #[serde(default)]
    tags: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct OverpassCenter {
    lat: f64,
    lon: f64,
}

/// Fetches standalone OSM `fuel:e15=yes` nodes/ways across the contiguous United States.
///
/// # Errors
///
/// Returns an error description if Overpass fails or returns invalid JSON.
pub async fn fetch_osm_e15_stations(
    client: &reqwest::Client,
    overpass_url: &str,
) -> Result<Vec<Station>, String> {
    let resp = client
        .post(overpass_url)
        .header(
            "User-Agent",
            "FuelMapIngest/0.1 (+https://github.com/luofang34/fuelmap)",
        )
        .form(&[("data", E15_QUERY)])
        .send()
        .await
        .map_err(|err| format!("Overpass request failed: {}", err.without_url()))?;
    if !resp.status().is_success() {
        return Err(format!("Overpass returned HTTP {}", resp.status()));
    }
    let body = resp
        .bytes()
        .await
        .map_err(|err| format!("Overpass body read failed: {}", err.without_url()))?;
    parse_overpass_json(&body)
}

/// Parses an Overpass JSON response into normalized [`Station`] records offering [`FuelType::E15`].
///
/// # Errors
///
/// Returns an error if the JSON payload cannot be decoded.
pub fn parse_overpass_json(bytes: &[u8]) -> Result<Vec<Station>, String> {
    let parsed: OverpassResponse = serde_json::from_slice(bytes)
        .map_err(|err| format!("Overpass JSON parse failed: {err}"))?;
    let mut stations = Vec::new();
    for el in parsed.elements {
        let (lat, lon) = match (el.lat, el.lon, el.center) {
            (Some(lat), Some(lon), _) => (lat, lon),
            (_, _, Some(c)) => (c.lat, c.lon),
            _ => continue,
        };
        if !lat.is_finite() || !lon.is_finite() {
            continue;
        }
        let name = el
            .tags
            .get("name")
            .or_else(|| el.tags.get("brand"))
            .cloned()
            .unwrap_or_else(|| "E15 Station".to_owned());
        let street = match (el.tags.get("addr:housenumber"), el.tags.get("addr:street")) {
            (Some(num), Some(st)) => Some(format!("{num} {st}")),
            (None, Some(st)) => Some(st.clone()),
            _ => None,
        };
        stations.push(Station {
            id: format!("osm:{}:{}", el.kind, el.id),
            name,
            latitude: lat,
            longitude: lon,
            street_address: street,
            city: el.tags.get("addr:city").cloned(),
            state: el.tags.get("addr:state").cloned(),
            zip: el.tags.get("addr:postcode").cloned(),
            country: "US".to_owned(),
            hours: el.tags.get("opening_hours").cloned(),
            phone: el.tags.get("phone").cloned(),
            cards_accepted: None,
            fuels: vec![FuelOffer {
                fuel: FuelType::E15,
                metadata: FuelMetadata::Generic,
            }],
            status: StationStatus::Available,
            access: AccessType::Public,
            source: DataSource::Osm,
            status_note: None,
            updated_at: None,
        });
    }
    Ok(stations)
}
