//! Normalized station, fuel-offer, and catalog manifest types.

mod filter;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use filter::{GeoBounds, StationFilter};

/// Supported alternative fuel types (MVP liquid fuels + extensible post-MVP gaseous/EV).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FuelType {
    /// High-blend ethanol flex fuel (E51–E83).
    E85,
    /// Unleaded 88 / 15% ethanol blend.
    E15,
    /// Mid-level ethanol / blender pump stations (e.g., E20–E50).
    E50,
    /// Biodiesel (B20 and above).
    #[serde(rename = "BD")]
    Biodiesel,
    /// Renewable Diesel (R20 and above).
    #[serde(rename = "RD")]
    RenewableDiesel,
    /// Compressed Natural Gas (post-MVP).
    #[serde(rename = "CNG")]
    Cng,
    /// Liquefied Petroleum Gas / Propane (post-MVP).
    #[serde(rename = "LPG")]
    Lpg,
    /// Liquefied Natural Gas (post-MVP).
    #[serde(rename = "LNG")]
    Lng,
    /// Hydrogen (post-MVP).
    #[serde(rename = "HY")]
    Hydrogen,
    /// Electric vehicle charging (post-MVP optional).
    #[serde(rename = "ELEC")]
    Electric,
}

impl FuelType {
    /// Canonical short code stored in SQLite, manifests, and map feature properties.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::E85 => "E85",
            Self::E15 => "E15",
            Self::E50 => "E50",
            Self::Biodiesel => "BD",
            Self::RenewableDiesel => "RD",
            Self::Cng => "CNG",
            Self::Lpg => "LPG",
            Self::Lng => "LNG",
            Self::Hydrogen => "HY",
            Self::Electric => "ELEC",
        }
    }

    /// Parses a canonical fuel code string (case-insensitive).
    #[must_use]
    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "E85" => Some(Self::E85),
            "E15" => Some(Self::E15),
            "E50" => Some(Self::E50),
            "BD" => Some(Self::Biodiesel),
            "RD" => Some(Self::RenewableDiesel),
            "CNG" => Some(Self::Cng),
            "LPG" => Some(Self::Lpg),
            "LNG" => Some(Self::Lng),
            "HY" => Some(Self::Hydrogen),
            "ELEC" => Some(Self::Electric),
            _ => None,
        }
    }
}

/// Additional ethanol blends reported by AFDC `e85_other_ethanol_blends`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EthanolBlend {
    /// E15 (Unleaded 88).
    #[serde(rename = "E15")]
    E15,
    /// E20–E25 mid-level blend.
    #[serde(rename = "E20-E25")]
    E20To25,
    /// E30–E35 mid-level blend.
    #[serde(rename = "E30-E35")]
    E30To35,
    /// E40+ (including E50 blender pumps).
    #[serde(rename = "E40-Plus")]
    E40Plus,
}

impl EthanolBlend {
    /// Parses an AFDC `e85_other_ethanol_blends` token.
    #[must_use]
    pub fn from_afdc(raw: &str) -> Option<Self> {
        match raw.trim() {
            "E15" => Some(Self::E15),
            "E20-E25" => Some(Self::E20To25),
            "E30-E35" => Some(Self::E30To35),
            "E40-Plus" => Some(Self::E40Plus),
            _ => None,
        }
    }
}

/// Operational status of a station or fuel pump.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StationStatus {
    /// Open and dispensing fuel.
    Available,
    /// Temporarily closed or out of fuel.
    TemporarilyUnavailable,
    /// Announced or under construction.
    Planned,
    /// Permanently closed.
    Closed,
}

impl StationStatus {
    /// Canonical lowercase status string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
            Self::Planned => "planned",
            Self::Closed => "closed",
        }
    }

    /// Parses a status code from SQLite or JSON.
    #[must_use]
    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim() {
            "available" | "E" => Some(Self::Available),
            "temporarily_unavailable" | "T" => Some(Self::TemporarilyUnavailable),
            "planned" | "P" => Some(Self::Planned),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// Station public vs. private fleet access classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessType {
    /// Accessible to the general public.
    Public,
    /// Restricted to private fleets or cardholders.
    Private,
}

impl AccessType {
    /// Canonical lowercase access string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Private => "private",
        }
    }

    /// Parses an access string from SQLite or AFDC.
    #[must_use]
    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "public" => Some(Self::Public),
            "private" => Some(Self::Private),
            _ => None,
        }
    }
}

/// Provenance and verification tier for a station record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataSource {
    /// U.S. DOE / NLR Alternative Fuels Data Center.
    Afdc,
    /// OpenStreetMap (`amenity=fuel` + `fuel:*=yes`).
    Osm,
    /// Community submission reviewed and merged via PR.
    CommunityVerified,
    /// Unreviewed community report.
    CommunityReported,
}

impl DataSource {
    /// Canonical lowercase provenance string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Afdc => "afdc",
            Self::Osm => "osm",
            Self::CommunityVerified => "community_verified",
            Self::CommunityReported => "community_reported",
        }
    }

    /// Parses a provenance code from SQLite or JSON.
    #[must_use]
    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim() {
            "afdc" => Some(Self::Afdc),
            "osm" => Some(Self::Osm),
            "community_verified" => Some(Self::CommunityVerified),
            "community_reported" => Some(Self::CommunityReported),
            _ => None,
        }
    }
}

/// Extensible per-fuel technical metadata stored as JSON in `station_fuels.metadata_json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FuelMetadata {
    /// Ethanol / flex-fuel blender metadata.
    Ethanol {
        /// Whether the station operates a mid-level blender pump.
        blender_pump: bool,
        /// Additional blend ranges beyond E85.
        #[serde(default)]
        other_blends: Vec<EthanolBlend>,
        /// Optional community-tested ethanol percentage (0..=100).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tested_e_pct: Option<u8>,
    },
    /// Biodiesel blend metadata.
    Biodiesel {
        /// AFDC `bd_blends` string (e.g., `"B20"`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blends: Option<String>,
    },
    /// Renewable diesel blend metadata.
    RenewableDiesel {
        /// AFDC `rd_blends` string (e.g., `"R99"`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blends: Option<String>,
    },
    /// CNG station technical metadata (post-MVP).
    Cng {
        /// Fill type (`Q` = quick, `T` = time, `B` = both).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill_type: Option<String>,
        /// Available dispense pressures in PSI (e.g. `[3000, 3600]`).
        #[serde(default)]
        psi: Vec<u16>,
        /// Maximum vehicle class (`LD`, `MD`, `HD`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vehicle_class: Option<String>,
        /// Whether renewable natural gas (RNG) is offered.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        renewable: Option<bool>,
    },
    /// Placeholder metadata for future fuel types without schema migration.
    #[default]
    Generic,
}

/// One fuel offered at a station.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuelOffer {
    /// Fuel type code.
    pub fuel: FuelType,
    /// Optional structured metadata specific to this fuel.
    #[serde(default)]
    pub metadata: FuelMetadata,
}

impl FuelOffer {
    /// Returns `true` when this offer represents a blender pump or mid-level ethanol blend.
    #[must_use]
    pub fn is_blender_pump(&self) -> bool {
        matches!(
            self.metadata,
            FuelMetadata::Ethanol {
                blender_pump: true,
                ..
            }
        ) || self.fuel == FuelType::E50
    }
}

/// Normalized alternative fuel station record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Station {
    /// Stable canonical identifier (`"afdc:12345"`, `"osm:node:99"`, `"community:<uuid>"`).
    pub id: String,
    /// Station display name.
    pub name: String,
    /// WGS84 latitude in degrees.
    pub latitude: f64,
    /// WGS84 longitude in degrees.
    pub longitude: f64,
    /// Street address if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street_address: Option<String>,
    /// City name if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    /// State or province two-letter code if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Postal / ZIP code if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zip: Option<String>,
    /// ISO country code (`"US"` or `"CA"`).
    pub country: String,
    /// Operating hours text if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<String>,
    /// Public telephone number if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    /// Accepted payment cards text if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cards_accepted: Option<String>,
    /// Fuel offers dispensed at this station.
    pub fuels: Vec<FuelOffer>,
    /// Operational status.
    pub status: StationStatus,
    /// Public or private access classification.
    pub access: AccessType,
    /// Source provenance and verification tier.
    pub source: DataSource,
    /// Optional status note (e.g., community update note).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_note: Option<String>,
    /// Last updated RFC 3339 timestamp or ISO date string if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

impl Station {
    /// Returns `true` when the station offers `fuel`.
    #[must_use]
    pub fn offers_fuel(&self, fuel: FuelType) -> bool {
        self.fuels.iter().any(|offer| offer.fuel == fuel)
    }

    /// Returns `true` if any ethanol offer on this station is flagged as a blender pump.
    #[must_use]
    pub fn has_blender_pump(&self) -> bool {
        self.fuels.iter().any(FuelOffer::is_blender_pump)
    }

    /// Heuristic matching AFDC open-24-hour text descriptions.
    #[must_use]
    pub fn is_open_24h(&self) -> bool {
        self.hours.as_deref().is_some_and(|raw| {
            let lower = raw.to_ascii_lowercase();
            lower.contains("24 hours") || lower.contains("24/7")
        })
    }

    /// Returns the primary display fuel for pin coloring.
    #[must_use]
    pub fn primary_fuel(&self) -> Option<FuelType> {
        self.fuels.first().map(|offer| offer.fuel)
    }
}

/// Static manifest published alongside `stations.sqlite.zst` on GitHub Pages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogManifest {
    /// SQLite schema version (`1`).
    pub schema_version: u32,
    /// RFC 3339 UTC timestamp when the snapshot was built.
    pub generated_at: String,
    /// Lowercase SHA-256 hex digest of the compressed `data_url` archive.
    pub sha256: String,
    /// Byte length of the compressed `data_url` archive.
    pub byte_size: u64,
    /// Total station count indexed in the snapshot.
    pub total_stations: u64,
    /// Per-fuel station counts keyed by [`FuelType::code`].
    pub counts: BTreeMap<String, u64>,
    /// Relative filename or URL of the compressed SQLite snapshot.
    pub data_url: String,
}
