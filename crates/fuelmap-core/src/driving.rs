//! Pure-Rust driving camera tracking, GPS location GeoJSON, and pluggable routing seam.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::FuelMapError;

/// Device GPS / GNSS location fix used by follow and Course-Up driving camera modes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocationFix {
    /// Latitude in WGS84 degrees.
    pub latitude: f64,
    /// Longitude in WGS84 degrees.
    pub longitude: f64,
    /// Course over ground clockwise from true north in degrees, if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub course_deg: Option<f64>,
    /// Ground speed in meters per second, if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_mps: Option<f64>,
    /// Horizontal accuracy radius in meters, if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizontal_accuracy_m: Option<f64>,
}

/// Camera tracking mode supporting free browsing, north-up tracking, and Course-Up driving.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraFollowMode {
    /// User owns the camera freely.
    #[default]
    Free,
    /// Camera centers on GPS position with north locked up.
    FollowNorthUp,
    /// Camera places vehicle in the lower third, tilted and rotated along travel course.
    DrivingCourseUp,
}

/// Computed camera pose and padding returned for native/WASM map controllers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrivingCameraTarget {
    /// Target center latitude.
    pub latitude: f64,
    /// Target center longitude.
    pub longitude: f64,
    /// Target continuous MapLibre zoom level.
    pub zoom: f64,
    /// Target camera bearing clockwise from north in degrees.
    pub bearing_deg: f64,
    /// Target camera pitch away from nadir in degrees.
    pub pitch_deg: f64,
    /// Bottom logical-pixel viewport padding placing the vehicle in the lower third.
    pub padding_bottom: f64,
}

/// Turn-by-turn maneuver classification for future embedded routing engines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManeuverKind {
    /// Trip start.
    Depart,
    /// Continue straight.
    Straight,
    /// Turn left.
    TurnLeft,
    /// Turn right.
    TurnRight,
    /// Highway merge.
    Merge,
    /// Highway exit / off-ramp.
    Exit,
    /// Roundabout maneuver.
    Roundabout,
    /// U-turn.
    UTurn,
    /// Trip destination arrival.
    Arrive,
}

/// Single step within a [`DrivingRoute`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteStep {
    /// Human-readable navigation instruction.
    pub instruction: String,
    /// Step maneuver type.
    pub maneuver: ManeuverKind,
    /// Step distance in meters.
    pub distance_m: f64,
    /// Step duration in seconds.
    pub duration_s: f64,
    /// Step start location `[latitude, longitude]`.
    pub location: [f64; 2],
}

/// Origin/destination request for a pluggable [`RouteProvider`] (Valhalla, OSRM, offline graph).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteRequest {
    /// Origin `[latitude, longitude]`.
    pub origin: [f64; 2],
    /// Destination `[latitude, longitude]`.
    pub destination: [f64; 2],
    /// Intermediate waypoints `[latitude, longitude]`.
    #[serde(default)]
    pub waypoints: Vec<[f64; 2]>,
    /// Avoid toll roads when supported by the provider.
    #[serde(default)]
    pub avoid_tolls: bool,
}

/// Complete calculated driving route with polyline geometry and turn-by-turn steps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrivingRoute {
    /// Provider identifier (e.g., `"valhalla"`, `"osrm"`).
    pub provider: String,
    /// Route polyline points in `[latitude, longitude]` order.
    pub geometry: Vec<[f64; 2]>,
    /// Total route distance in meters.
    pub total_distance_m: f64,
    /// Total estimated travel time in seconds.
    pub total_duration_s: f64,
    /// Ordered turn-by-turn steps.
    pub steps: Vec<RouteStep>,
}

/// Trait seam allowing future online (Valhalla/OSRM) or offline routing backends without
/// altering UI shells or station corridor logic.
pub trait RouteProvider: Send + Sync {
    /// Stable routing backend name.
    fn name(&self) -> &'static str;

    /// Computes a driving route for `request`.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError`] if the backend cannot compute a valid route.
    fn route(&self, request: &RouteRequest) -> Result<DrivingRoute, FuelMapError>;
}

/// Computes the target camera pose and bottom padding for `mode` given the latest GPS `fix`.
///
/// Returns `None` in [`CameraFollowMode::Free`] or when `fix` coordinates are non-finite.
#[must_use]
pub fn compute_driving_camera(
    fix: &LocationFix,
    mode: CameraFollowMode,
    viewport_height_px: f64,
    fallback_zoom: f64,
    fallback_bearing_deg: f64,
) -> Option<DrivingCameraTarget> {
    if !fix.latitude.is_finite() || !fix.longitude.is_finite() {
        return None;
    }
    let safe_height = if viewport_height_px.is_finite() && viewport_height_px > 0.0 {
        viewport_height_px
    } else {
        0.0
    };
    let safe_zoom = if fallback_zoom.is_finite() {
        fallback_zoom.clamp(1.0, 20.0)
    } else {
        14.0
    };
    let safe_bearing = if fallback_bearing_deg.is_finite() {
        fallback_bearing_deg
    } else {
        0.0
    };

    match mode {
        CameraFollowMode::Free => None,
        CameraFollowMode::FollowNorthUp => Some(DrivingCameraTarget {
            latitude: fix.latitude.clamp(-85.051_128_78, 85.051_128_78),
            longitude: (fix.longitude + 540.0).rem_euclid(360.0) - 180.0,
            zoom: safe_zoom,
            bearing_deg: 0.0,
            pitch_deg: 0.0,
            padding_bottom: 0.0,
        }),
        CameraFollowMode::DrivingCourseUp => {
            let speed = fix
                .speed_mps
                .filter(|s| s.is_finite() && *s >= 0.0)
                .unwrap_or(0.0);
            let zoom = if speed < 10.0 {
                16.5
            } else if speed < 24.0 {
                14.8
            } else {
                13.4
            };
            let bearing_deg = match fix.course_deg {
                Some(course) if course.is_finite() && speed >= 1.5 => course.rem_euclid(360.0),
                _ => safe_bearing.rem_euclid(360.0),
            };
            let padding_bottom = (safe_height * 0.35).clamp(0.0, safe_height * 0.45);
            Some(DrivingCameraTarget {
                latitude: fix.latitude.clamp(-85.051_128_78, 85.051_128_78),
                longitude: (fix.longitude + 540.0).rem_euclid(360.0) - 180.0,
                zoom,
                bearing_deg,
                pitch_deg: 52.0,
                padding_bottom,
            })
        }
    }
}

/// Converts a [`DrivingRoute`] polyline into a MapLibre GeoJSON `FeatureCollection`.
#[must_use]
pub fn route_to_geojson(route: &DrivingRoute) -> Value {
    let coords: Vec<[f64; 2]> = route.geometry.iter().map(|pt| [pt[1], pt[0]]).collect();
    if coords.len() < 2 {
        return json!({ "type": "FeatureCollection", "features": [] });
    }
    json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "properties": {
                "provider": route.provider,
                "distance_m": route.total_distance_m,
                "duration_s": route.total_duration_s,
            },
            "geometry": {
                "type": "LineString",
                "coordinates": coords,
            },
        }],
    })
}

/// Converts a [`LocationFix`] into a MapLibre GeoJSON `FeatureCollection` point feature.
#[must_use]
pub fn user_location_to_geojson(fix: &LocationFix) -> Value {
    if !fix.latitude.is_finite() || !fix.longitude.is_finite() {
        return json!({ "type": "FeatureCollection", "features": [] });
    }
    json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "properties": {
                "course_deg": fix.course_deg,
                "speed_mps": fix.speed_mps,
                "horizontal_accuracy_m": fix.horizontal_accuracy_m,
            },
            "geometry": {
                "type": "Point",
                "coordinates": [fix.longitude, fix.latitude],
            },
        }],
    })
}
