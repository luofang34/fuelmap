//! NLR (formerly NREL) AFDC v1 API client and station normalizer.

use std::collections::BTreeMap;
use std::fmt;

use fuelmap_core::{
    AccessType, DataSource, EthanolBlend, FuelMetadata, FuelOffer, FuelType, Station, StationStatus,
};
use serde::Deserialize;
use zeroize::Zeroizing;

/// Default NLR AFDC alt-fuel-stations v1 JSON endpoint.
pub const AFDC_API_URL: &str = "https://developer.nlr.gov/api/alt-fuel-stations/v1.json";

/// Redacted wrapper holding `NREL_API_KEY` so secrets never leak via `Debug` or error logs.
#[derive(Clone)]
pub struct SecretApiKey(Zeroizing<String>);

impl SecretApiKey {
    /// Creates a new redacted API key wrapper, returning `None` if blank.
    #[must_use]
    pub fn new(raw: String) -> Option<Self> {
        let trimmed = raw.trim().to_owned();
        (!trimmed.is_empty()).then(|| Self(Zeroizing::new(trimmed)))
    }

    fn expose(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Debug for SecretApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretApiKey([REDACTED])")
    }
}

#[derive(Debug, Deserialize)]
struct AfdcResponse {
    #[serde(default)]
    total_results: usize,
    #[serde(default)]
    fuel_stations: Vec<AfdcStation>,
}

#[derive(Debug, Deserialize)]
struct AfdcStation {
    id: u64,
    #[serde(default)]
    station_name: String,
    latitude: Option<f64>,
    longitude: Option<f64>,
    street_address: Option<String>,
    city: Option<String>,
    state: Option<String>,
    zip: Option<String>,
    #[serde(default = "default_country")]
    country: String,
    access_days_time: Option<String>,
    station_phone: Option<String>,
    cards_accepted: Option<String>,
    fuel_type_code: Option<String>,
    status_code: Option<String>,
    access_code: Option<String>,
    #[serde(default)]
    e85_blender_pump: Option<bool>,
    #[serde(default)]
    e85_other_ethanol_blends: Option<Vec<String>>,
    bd_blends: Option<String>,
    rd_blends: Option<String>,
    updated_at: Option<String>,
}

fn default_country() -> String {
    "US".to_owned()
}

/// Fetches all public available/temporarily-unavailable liquid-fuel stations (`E85`, `BD`, `RD`)
/// from the NLR AFDC API using `X-Api-Key`.
///
/// # Errors
///
/// Returns an error string on network failure, non-2xx HTTP status, JSON decode failure, or
/// truncated response (`fuel_stations.len() < total_results`).
pub async fn fetch_afdc_liquid_stations(
    client: &reqwest::Client,
    api_key: &SecretApiKey,
    base_url: &str,
) -> Result<Vec<Station>, String> {
    let resp = client
        .get(base_url)
        .header("X-Api-Key", api_key.expose())
        .header("Accept", "application/json")
        .query(&[
            ("fuel_type", "E85,BD,RD"),
            ("access", "public"),
            ("status", "E,T"),
            ("limit", "all"),
        ])
        .send()
        .await
        .map_err(|err| format!("AFDC request failed: {}", err.without_url()))?;

    let status = resp.status();
    if !status.is_success() {
        return Err(format!("AFDC API returned HTTP {status}"));
    }

    let body = resp
        .bytes()
        .await
        .map_err(|err| format!("AFDC body read failed: {}", err.without_url()))?;
    parse_afdc_json(&body)
}

/// Parses and normalizes an AFDC v1 JSON response payload into deduplicated [`Station`] records.
///
/// # Errors
///
/// Returns an error if the JSON is malformed or fewer records were returned than `total_results`.
pub fn parse_afdc_json(bytes: &[u8]) -> Result<Vec<Station>, String> {
    let parsed: AfdcResponse =
        serde_json::from_slice(bytes).map_err(|err| format!("AFDC JSON parse failed: {err}"))?;
    if parsed.fuel_stations.len() < parsed.total_results {
        return Err(format!(
            "AFDC response truncated: received {} of {} total_results",
            parsed.fuel_stations.len(),
            parsed.total_results
        ));
    }

    let mut by_id: BTreeMap<String, Station> = BTreeMap::new();
    for raw in parsed.fuel_stations {
        let (Some(lat), Some(lon)) = (raw.latitude, raw.longitude) else {
            continue;
        };
        if !lat.is_finite() || !lon.is_finite() {
            continue;
        }
        let offers = build_fuel_offers(&raw);
        if offers.is_empty() {
            continue;
        }
        let id = format!("afdc:{}", raw.id);
        if let Some(existing) = by_id.get_mut(&id) {
            for offer in offers {
                if !existing.fuels.iter().any(|f| f.fuel == offer.fuel) {
                    existing.fuels.push(offer);
                }
            }
            continue;
        }
        let status = raw
            .status_code
            .as_deref()
            .and_then(StationStatus::from_code)
            .unwrap_or(StationStatus::Available);
        let access = raw
            .access_code
            .as_deref()
            .and_then(AccessType::from_code)
            .unwrap_or(AccessType::Public);
        by_id.insert(
            id.clone(),
            Station {
                id,
                name: raw.station_name,
                latitude: lat,
                longitude: lon,
                street_address: clean_opt(raw.street_address),
                city: clean_opt(raw.city),
                state: clean_opt(raw.state),
                zip: clean_opt(raw.zip),
                country: raw.country,
                hours: clean_opt(raw.access_days_time),
                phone: clean_opt(raw.station_phone),
                cards_accepted: clean_opt(raw.cards_accepted),
                fuels: offers,
                status,
                access,
                source: DataSource::Afdc,
                status_note: None,
                updated_at: clean_opt(raw.updated_at),
            },
        );
    }
    Ok(by_id.into_values().collect())
}

fn clean_opt(val: Option<String>) -> Option<String> {
    val.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn build_fuel_offers(raw: &AfdcStation) -> Vec<FuelOffer> {
    let mut offers = Vec::new();
    match raw.fuel_type_code.as_deref().map(str::trim) {
        Some("E85") => {
            let blender = raw.e85_blender_pump.unwrap_or(false);
            let other_blends: Vec<EthanolBlend> = raw
                .e85_other_ethanol_blends
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .filter_map(|tok| EthanolBlend::from_afdc(tok))
                .collect();
            let has_e15 = other_blends.contains(&EthanolBlend::E15);
            let has_e50 = blender || other_blends.contains(&EthanolBlend::E40Plus);
            offers.push(FuelOffer {
                fuel: FuelType::E85,
                metadata: FuelMetadata::Ethanol {
                    blender_pump: blender,
                    other_blends: other_blends.clone(),
                    tested_e_pct: None,
                },
            });
            if has_e15 {
                offers.push(FuelOffer {
                    fuel: FuelType::E15,
                    metadata: FuelMetadata::Generic,
                });
            }
            if has_e50 {
                offers.push(FuelOffer {
                    fuel: FuelType::E50,
                    metadata: FuelMetadata::Ethanol {
                        blender_pump: blender,
                        other_blends,
                        tested_e_pct: None,
                    },
                });
            }
        }
        Some("BD") => offers.push(FuelOffer {
            fuel: FuelType::Biodiesel,
            metadata: FuelMetadata::Biodiesel {
                blends: clean_opt(raw.bd_blends.clone()),
            },
        }),
        Some("RD") => offers.push(FuelOffer {
            fuel: FuelType::RenewableDiesel,
            metadata: FuelMetadata::RenewableDiesel {
                blends: clean_opt(raw.rd_blends.clone()),
            },
        }),
        _ => {}
    }
    offers
}
