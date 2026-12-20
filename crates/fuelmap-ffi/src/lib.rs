//! UniFFI bindings exposing [`FuelMapEngine`] and FuelMap domain types to Swift 6 and Kotlin.

#![deny(missing_docs)]

mod engine;
mod types;

pub use engine::FuelMapEngine;
pub use types::{
    FfiAccessType, FfiBasemapSource, FfiBlendInput, FfiBlendPlan, FfiDataSource, FfiFavorite,
    FfiFuelOffer, FfiFuelType, FfiGeoBounds, FfiManifest, FfiMapTheme, FfiPinSprite, FfiStation,
    FfiStationDistance, FfiStationFilter, FfiStationNote, FfiStationStatus, FfiVehicleProfile,
    FuelMapFfiError,
};

uniffi::setup_scaffolding!();
