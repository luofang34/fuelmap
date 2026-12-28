//! Cross-platform navigation handoff deeplinks (Apple Maps, Google Maps, Waze).

use serde::{Deserialize, Serialize};

use crate::error::FuelMapError;

const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

/// External turn-by-turn navigation application supported for one-tap handoff.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavApp {
    /// Apple Maps (`maps://` with `https://maps.apple.com/` fallback).
    AppleMaps,
    /// Google Maps (`comgooglemaps://` with `https://www.google.com/maps/dir/` fallback).
    GoogleMaps,
    /// Waze (`waze://` with `https://waze.com/ul` fallback).
    Waze,
}

impl NavApp {
    /// Canonical storage code persisted in local preferences.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::AppleMaps => "apple_maps",
            Self::GoogleMaps => "google_maps",
            Self::Waze => "waze",
        }
    }

    /// Parses a stored navigation preference code.
    #[must_use]
    pub fn from_code(raw: &str) -> Option<Self> {
        match raw {
            "apple_maps" => Some(Self::AppleMaps),
            "google_maps" => Some(Self::GoogleMaps),
            "waze" => Some(Self::Waze),
            _ => None,
        }
    }
}

/// Destination metadata passed to navigation deeplink builders.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavTarget {
    /// Destination latitude in WGS84 degrees (`-90.0..=90.0`).
    pub latitude: f64,
    /// Destination longitude in WGS84 degrees (`-180.0..=180.0`).
    pub longitude: f64,
    /// Display name for the destination pin.
    pub label: String,
    /// Optional formatted street address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

/// Native app scheme URL paired with a universal HTTPS fallback URL.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavLaunchUrls {
    /// Target navigation application.
    pub app: NavApp,
    /// App-specific URI scheme URL (faster launch when installed).
    pub native_url: String,
    /// Universal HTTPS fallback URL (opens browser or App Clip when app is absent).
    pub fallback_url: String,
}

fn validate_coords(target: &NavTarget) -> Result<(), FuelMapError> {
    if !target.latitude.is_finite()
        || !target.longitude.is_finite()
        || !(-90.0..=90.0).contains(&target.latitude)
        || !(-180.0..=180.0).contains(&target.longitude)
    {
        return Err(FuelMapError::InvalidInput(
            "navigation target coordinates must be finite WGS84 degrees".to_owned(),
        ));
    }
    Ok(())
}

/// Percent-encodes an arbitrary UTF-8 query parameter per RFC 3986 unreserved characters.
#[must_use]
pub fn percent_encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(char::from(byte));
        } else {
            let hi = usize::from(byte >> 4);
            let lo = usize::from(byte & 0x0f);
            let hi_char = HEX_UPPER.get(hi).copied().unwrap_or(b'0');
            let lo_char = HEX_UPPER.get(lo).copied().unwrap_or(b'0');
            out.push('%');
            out.push(char::from(hi_char));
            out.push(char::from(lo_char));
        }
    }
    out
}

/// Builds native and HTTPS fallback launch URLs for a single [`NavApp`].
///
/// # Errors
///
/// Returns [`FuelMapError::InvalidInput`] if `target` coordinates are non-finite or out of range.
pub fn build_navigation_link(
    app: NavApp,
    target: &NavTarget,
) -> Result<NavLaunchUrls, FuelMapError> {
    validate_coords(target)?;
    let lat = format!("{:.6}", target.latitude);
    let lon = format!("{:.6}", target.longitude);
    let label_src = match target.address.as_deref() {
        Some(addr) if !addr.trim().is_empty() => format!("{} ({addr})", target.label),
        _ => target.label.clone(),
    };
    let encoded_label = percent_encode_component(&label_src);

    let (native_url, fallback_url) = match app {
        NavApp::AppleMaps => (
            format!("maps://?daddr={lat},{lon}&q={encoded_label}&dirflg=d"),
            format!("https://maps.apple.com/?daddr={lat},{lon}&q={encoded_label}&dirflg=d"),
        ),
        NavApp::GoogleMaps => (
            format!("comgooglemaps://?daddr={lat},{lon}&directionsmode=driving"),
            format!(
                "https://www.google.com/maps/dir/?api=1&destination={lat},{lon}&travelmode=driving"
            ),
        ),
        NavApp::Waze => (
            format!("waze://?ll={lat},{lon}&navigate=yes"),
            format!("https://waze.com/ul?ll={lat},{lon}&navigate=yes"),
        ),
    };
    Ok(NavLaunchUrls {
        app,
        native_url,
        fallback_url,
    })
}

/// Builds native and fallback launch URLs for Apple Maps, Google Maps, and Waze.
///
/// # Errors
///
/// Returns [`FuelMapError::InvalidInput`] if `target` coordinates are non-finite or out of range.
pub fn build_navigation_links(target: &NavTarget) -> Result<Vec<NavLaunchUrls>, FuelMapError> {
    Ok(vec![
        build_navigation_link(NavApp::AppleMaps, target)?,
        build_navigation_link(NavApp::GoogleMaps, target)?,
        build_navigation_link(NavApp::Waze, target)?,
    ])
}
