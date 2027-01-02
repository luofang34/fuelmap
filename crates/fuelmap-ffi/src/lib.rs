//! UniFFI bindings exposing [`FuelMapEngine`] and FuelMap domain types to Swift 6 and Kotlin.

#![deny(missing_docs)]

mod engine;
mod types;

pub use engine::FuelMapEngine;
pub use types::{
    FfiAccessType, FfiBasemapSource, FfiBlendInput, FfiBlendPlan, FfiCameraFollowMode, FfiCoord,
    FfiCorridorStation, FfiDataSource, FfiDemEncoding, FfiDrivingCameraTarget, FfiFavorite,
    FfiFuelDescriptor, FfiFuelOffer, FfiFuelType, FfiGeoBounds, FfiInstalledOfflinePack,
    FfiLocationFix, FfiManifest, FfiMapProjection, FfiMapTapTarget, FfiMapTheme, FfiNavApp,
    FfiNavLaunchUrls, FfiNavTarget, FfiOfflinePackDescriptor, FfiOfflinePackKind, FfiPinSprite,
    FfiStation, FfiStationDistance, FfiStationFilter, FfiStationNote, FfiStationStatus,
    FfiStyleConfig, FfiTopoSource, FfiVehicleProfile, FuelMapFfiError,
};

uniffi::setup_scaffolding!();
