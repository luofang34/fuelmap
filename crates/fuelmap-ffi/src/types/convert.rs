//! Conversions between `fuelmap-core` domain types and UniFFI wire records.

use fuelmap_core::{
    AccessType, BasemapSource, BlendInput, BlendPlan, CatalogManifest, DataSource, FavoriteEntry,
    FuelMapError, FuelMetadata, FuelOffer, FuelType, GeoBounds, MapTheme, PinSprite, Station,
    StationFilter, StationNote, StationStatus, VehicleProfile,
};

use super::{
    FfiAccessType, FfiBasemapSource, FfiBlendInput, FfiBlendPlan, FfiDataSource, FfiFavorite,
    FfiFuelOffer, FfiFuelType, FfiGeoBounds, FfiManifest, FfiMapTheme, FfiPinSprite, FfiStation,
    FfiStationFilter, FfiStationNote, FfiStationStatus, FfiVehicleProfile, FuelMapFfiError,
};

impl From<FuelMapError> for FuelMapFfiError {
    fn from(error: FuelMapError) -> Self {
        Self::Core {
            message: error.to_string(),
        }
    }
}

impl From<FuelType> for FfiFuelType {
    fn from(value: FuelType) -> Self {
        match value {
            FuelType::E85 => Self::E85,
            FuelType::E15 => Self::E15,
            FuelType::E50 => Self::E50,
            FuelType::Biodiesel => Self::Biodiesel,
            FuelType::RenewableDiesel => Self::RenewableDiesel,
            FuelType::Cng => Self::Cng,
            FuelType::Lpg => Self::Lpg,
            FuelType::Lng => Self::Lng,
            FuelType::Hydrogen => Self::Hydrogen,
            FuelType::Electric => Self::Electric,
        }
    }
}

impl From<FfiFuelType> for FuelType {
    fn from(value: FfiFuelType) -> Self {
        match value {
            FfiFuelType::E85 => Self::E85,
            FfiFuelType::E15 => Self::E15,
            FfiFuelType::E50 => Self::E50,
            FfiFuelType::Biodiesel => Self::Biodiesel,
            FfiFuelType::RenewableDiesel => Self::RenewableDiesel,
            FfiFuelType::Cng => Self::Cng,
            FfiFuelType::Lpg => Self::Lpg,
            FfiFuelType::Lng => Self::Lng,
            FfiFuelType::Hydrogen => Self::Hydrogen,
            FfiFuelType::Electric => Self::Electric,
        }
    }
}

impl From<StationStatus> for FfiStationStatus {
    fn from(value: StationStatus) -> Self {
        match value {
            StationStatus::Available => Self::Available,
            StationStatus::TemporarilyUnavailable => Self::TemporarilyUnavailable,
            StationStatus::Planned => Self::Planned,
            StationStatus::Closed => Self::Closed,
        }
    }
}

impl From<AccessType> for FfiAccessType {
    fn from(value: AccessType) -> Self {
        match value {
            AccessType::Public => Self::Public,
            AccessType::Private => Self::Private,
        }
    }
}

impl From<DataSource> for FfiDataSource {
    fn from(value: DataSource) -> Self {
        match value {
            DataSource::Afdc => Self::Afdc,
            DataSource::Osm => Self::Osm,
            DataSource::CommunityVerified => Self::CommunityVerified,
            DataSource::CommunityReported => Self::CommunityReported,
        }
    }
}

impl From<FfiMapTheme> for MapTheme {
    fn from(value: FfiMapTheme) -> Self {
        match value {
            FfiMapTheme::Light => Self::Light,
            FfiMapTheme::Dark => Self::Dark,
        }
    }
}

impl From<FfiBasemapSource> for BasemapSource {
    fn from(value: FfiBasemapSource) -> Self {
        match value {
            FfiBasemapSource::OpenFreeMap => Self::OpenFreeMap,
            FfiBasemapSource::PmTiles { uri } => Self::PmTiles { uri },
            FfiBasemapSource::None => Self::None,
        }
    }
}

impl From<BasemapSource> for FfiBasemapSource {
    fn from(value: BasemapSource) -> Self {
        match value {
            BasemapSource::OpenFreeMap => Self::OpenFreeMap,
            BasemapSource::PmTiles { uri } => Self::PmTiles { uri },
            BasemapSource::None => Self::None,
        }
    }
}

impl From<&FuelOffer> for FfiFuelOffer {
    fn from(offer: &FuelOffer) -> Self {
        let (blender_pump, blend_summary, tested_e_pct) = match &offer.metadata {
            FuelMetadata::Ethanol {
                blender_pump,
                other_blends,
                tested_e_pct,
            } => {
                let summary = (!other_blends.is_empty()).then(|| {
                    other_blends
                        .iter()
                        .map(|b| format!("{b:?}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                });
                (*blender_pump, summary, *tested_e_pct)
            }
            FuelMetadata::Biodiesel { blends } | FuelMetadata::RenewableDiesel { blends } => {
                (false, blends.clone(), None)
            }
            FuelMetadata::Cng {
                fill_type,
                psi,
                vehicle_class,
                ..
            } => {
                let mut parts = Vec::new();
                if !psi.is_empty() {
                    parts.push(
                        psi.iter()
                            .map(|p| format!("{p} PSI"))
                            .collect::<Vec<_>>()
                            .join("/"),
                    );
                }
                if let Some(ft) = fill_type {
                    parts.push(ft.clone());
                }
                if let Some(vc) = vehicle_class {
                    parts.push(vc.clone());
                }
                (false, (!parts.is_empty()).then(|| parts.join(" · ")), None)
            }
            FuelMetadata::Generic => (false, None, None),
        };
        Self {
            fuel: offer.fuel.into(),
            blender_pump,
            blend_summary,
            tested_e_pct,
        }
    }
}

impl From<&Station> for FfiStation {
    fn from(s: &Station) -> Self {
        Self {
            id: s.id.clone(),
            name: s.name.clone(),
            latitude: s.latitude,
            longitude: s.longitude,
            street_address: s.street_address.clone(),
            city: s.city.clone(),
            state: s.state.clone(),
            zip: s.zip.clone(),
            country: s.country.clone(),
            hours: s.hours.clone(),
            phone: s.phone.clone(),
            cards_accepted: s.cards_accepted.clone(),
            fuels: s.fuels.iter().map(FfiFuelOffer::from).collect(),
            status: s.status.into(),
            access: s.access.into(),
            source: s.source.into(),
            status_note: s.status_note.clone(),
            updated_at: s.updated_at.clone(),
        }
    }
}

impl TryFrom<FfiGeoBounds> for GeoBounds {
    type Error = FuelMapFfiError;

    fn try_from(b: FfiGeoBounds) -> Result<Self, Self::Error> {
        Self::new(b.south, b.west, b.north, b.east).ok_or_else(|| FuelMapFfiError::Core {
            message: "invalid geographic bounds".to_owned(),
        })
    }
}

impl From<FfiStationFilter> for StationFilter {
    fn from(f: FfiStationFilter) -> Self {
        Self {
            fuel_types: f.fuel_types.into_iter().map(FuelType::from).collect(),
            public_only: f.public_only,
            available_only: f.available_only,
            open_24h_only: f.open_24h_only,
            blender_pump_only: f.blender_pump_only,
            search_query: f.search_query,
        }
    }
}

impl From<FfiBlendInput> for BlendInput {
    fn from(v: FfiBlendInput) -> Self {
        Self {
            tank_gallons: v.tank_gallons,
            current_gallons: v.current_gallons,
            current_e_pct: v.current_e_pct,
            target_e_pct: v.target_e_pct,
            e85_pump_e_pct: v.e85_pump_e_pct,
            base_gas_e_pct: v.base_gas_e_pct,
        }
    }
}

impl From<BlendPlan> for FfiBlendPlan {
    fn from(v: BlendPlan) -> Self {
        Self {
            add_e85_gallons: v.add_e85_gallons,
            add_base_gas_gallons: v.add_base_gas_gallons,
            final_gallons: v.final_gallons,
            achieved_e_pct: v.achieved_e_pct,
            clamped: v.clamped,
        }
    }
}

impl From<PinSprite> for FfiPinSprite {
    fn from(s: PinSprite) -> Self {
        Self {
            id: s.id.to_owned(),
            width: s.width,
            height: s.height,
            pixel_ratio: s.pixel_ratio,
            rgba: s.rgba,
        }
    }
}

impl From<FavoriteEntry> for FfiFavorite {
    fn from(e: FavoriteEntry) -> Self {
        Self {
            station_id: e.station_id,
            added_at: e.added_at,
        }
    }
}

impl From<StationNote> for FfiStationNote {
    fn from(n: StationNote) -> Self {
        Self {
            station_id: n.station_id,
            note: n.note,
            tested_e_pct: n.tested_e_pct,
            updated_at: n.updated_at,
        }
    }
}

impl From<VehicleProfile> for FfiVehicleProfile {
    fn from(v: VehicleProfile) -> Self {
        Self {
            id: v.id,
            name: v.name,
            tank_gallons: v.tank_gallons,
            target_e_pct: v.target_e_pct,
            default_e85_pct: v.default_e85_pct,
        }
    }
}

impl From<FfiVehicleProfile> for VehicleProfile {
    fn from(v: FfiVehicleProfile) -> Self {
        Self {
            id: v.id,
            name: v.name,
            tank_gallons: v.tank_gallons,
            target_e_pct: v.target_e_pct,
            default_e85_pct: v.default_e85_pct,
        }
    }
}

impl From<CatalogManifest> for FfiManifest {
    fn from(m: CatalogManifest) -> Self {
        Self {
            schema_version: m.schema_version,
            generated_at: m.generated_at,
            sha256: m.sha256,
            byte_size: m.byte_size,
            total_stations: m.total_stations,
            counts: m.counts.into_iter().collect(),
            data_url: m.data_url,
        }
    }
}
