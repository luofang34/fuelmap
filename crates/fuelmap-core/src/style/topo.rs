//! Topographic DEM (`color-relief` + `hillshade`) and driving overlay MapLibre Style v8 layers.

use serde_json::{Value, json};

use super::MapTheme;

/// Returns hypsometric `color-relief` and `hillshade` layers referencing `"topo_dem"` and
/// `"topo_hillshade"` sources for Light and Dark modes.
pub(super) fn topo_layers(theme: MapTheme) -> Vec<Value> {
    let (color_ramp, relief_opacity, hill_exag, highlight, shadow, accent) = match theme {
        MapTheme::Light => (
            json!([
                "interpolate",
                ["linear"],
                ["elevation"],
                -50,
                "#b8d4e8",
                0,
                "#d8e6dc",
                150,
                "#c8dfc0",
                600,
                "#e2deb8",
                1400,
                "#d6c3a5",
                2400,
                "#cbb9a8",
                3600,
                "#f2f4f7",
            ]),
            0.72,
            0.52,
            "#fffdf5",
            "#5a6570",
            "#8c99a6",
        ),
        MapTheme::Dark => (
            json!([
                "interpolate",
                ["linear"],
                ["elevation"],
                -50,
                "#0a2238",
                0,
                "#1d3848",
                150,
                "#24473e",
                600,
                "#3b5241",
                1400,
                "#5c5342",
                2400,
                "#756858",
                3600,
                "#a8b2be",
            ]),
            0.78,
            0.58,
            "#fff8e8",
            "#09111b",
            "#1c344a",
        ),
    };

    vec![
        json!({
            "id": "topo-color-relief",
            "type": "color-relief",
            "source": "topo_dem",
            "paint": {
                "color-relief-color": color_ramp,
                "color-relief-opacity": relief_opacity,
            },
        }),
        json!({
            "id": "topo-hillshade",
            "type": "hillshade",
            "source": "topo_hillshade",
            "paint": {
                "hillshade-exaggeration": hill_exag,
                "hillshade-illumination-direction": 315,
                "hillshade-highlight-color": highlight,
                "hillshade-shadow-color": shadow,
                "hillshade-accent-color": accent,
            },
        }),
    ]
}

/// Returns GeoJSON overlay layers for future active driving route lines and GPS location dot.
pub(super) fn driving_overlay_layers(theme: MapTheme) -> Vec<Value> {
    let (route_casing, route_line, dot_stroke, dot_fill, accuracy_fill) = match theme {
        MapTheme::Light => ("#1e3a8a", "#2563eb", "#ffffff", "#0ea5e9", "#38bdf8"),
        MapTheme::Dark => ("#0f172a", "#38bdf8", "#0c1219", "#38bdf8", "#0284c7"),
    };

    vec![
        json!({
            "id": "driving-route-casing",
            "type": "line",
            "source": "driving_route",
            "filter": ["==", ["geometry-type"], "LineString"],
            "layout": { "line-join": "round", "line-cap": "round" },
            "paint": {
                "line-color": route_casing,
                "line-width": 8.0,
                "line-opacity": 0.75,
            },
        }),
        json!({
            "id": "driving-route-line",
            "type": "line",
            "source": "driving_route",
            "filter": ["==", ["geometry-type"], "LineString"],
            "layout": { "line-join": "round", "line-cap": "round" },
            "paint": {
                "line-color": route_line,
                "line-width": 4.5,
            },
        }),
        json!({
            "id": "user-location-accuracy",
            "type": "circle",
            "source": "user_location",
            "paint": {
                "circle-radius": [
                    "interpolate", ["linear"], ["zoom"],
                    10, 12,
                    16, 28,
                ],
                "circle-color": accuracy_fill,
                "circle-opacity": 0.22,
                "circle-pitch-alignment": "map",
            },
        }),
        json!({
            "id": "user-location-halo",
            "type": "circle",
            "source": "user_location",
            "paint": {
                "circle-radius": 9.5,
                "circle-color": dot_stroke,
                "circle-pitch-alignment": "map",
            },
        }),
        json!({
            "id": "user-location-dot",
            "type": "circle",
            "source": "user_location",
            "paint": {
                "circle-radius": 6.5,
                "circle-color": dot_fill,
                "circle-pitch-alignment": "map",
            },
        }),
    ]
}
