//! OpenMapTiles Light/Dark basemap layers and clustered fuel station overlay layers.

use serde_json::{Value, json};

use super::MapTheme;

struct Palette {
    bg: &'static str,
    water: &'static str,
    park: &'static str,
    landuse: &'static str,
    road_minor: &'static str,
    road_major: &'static str,
    highway: &'static str,
    boundary: &'static str,
    label_text: &'static str,
    label_halo: &'static str,
    cluster_fill: &'static str,
    cluster_stroke: &'static str,
    pin_stroke: &'static str,
}

const fn palette(theme: MapTheme) -> Palette {
    match theme {
        MapTheme::Light => Palette {
            bg: "#eef1f4",
            water: "#a8d0ee",
            park: "#d7ebd2",
            landuse: "#e4e7ea",
            road_minor: "#ffffff",
            road_major: "#f6d79a",
            highway: "#f0a968",
            boundary: "#b0bac5",
            label_text: "#2c3642",
            label_halo: "#ffffff",
            cluster_fill: "#0f766e",
            cluster_stroke: "#ffffff",
            pin_stroke: "#ffffff",
        },
        MapTheme::Dark => Palette {
            bg: "#101720",
            water: "#16304b",
            park: "#193026",
            landuse: "#16202c",
            road_minor: "#263342",
            road_major: "#39485a",
            highway: "#5c4d35",
            boundary: "#3c4b5e",
            label_text: "#d5dfe9",
            label_halo: "#0c1219",
            cluster_fill: "#14b8a6",
            cluster_stroke: "#0c1219",
            pin_stroke: "#0c1219",
        },
    }
}

pub(super) fn background_layer(theme: MapTheme) -> Value {
    let p = palette(theme);
    json!({
        "id": "background",
        "type": "background",
        "paint": { "background-color": p.bg },
    })
}

pub(super) fn basemap_layers(theme: MapTheme, has_topo: bool, has_glyphs: bool) -> Vec<Value> {
    let p = palette(theme);
    let land_opacity = if has_topo { 0.28 } else { 0.6 };
    let park_opacity = if has_topo { 0.28 } else { 1.0 };
    let mut layers = vec![
        json!({
            "id": "landuse-residential",
            "type": "fill",
            "source": "openmaptiles",
            "source-layer": "landuse",
            "paint": { "fill-color": p.landuse, "fill-opacity": land_opacity },
        }),
        json!({
            "id": "park",
            "type": "fill",
            "source": "openmaptiles",
            "source-layer": "park",
            "paint": { "fill-color": p.park, "fill-opacity": park_opacity },
        }),
        json!({
            "id": "water",
            "type": "fill",
            "source": "openmaptiles",
            "source-layer": "water",
            "paint": { "fill-color": p.water },
        }),
        json!({
            "id": "boundary-state",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "boundary",
            "filter": ["<=", ["get", "admin_level"], 4],
            "paint": {
                "line-color": p.boundary,
                "line-width": 1.0,
                "line-dasharray": [3, 2],
            },
        }),
        json!({
            "id": "road-minor",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "transportation",
            "minzoom": 10,
            "filter": ["in", ["get", "class"], ["literal", ["minor", "service", "tertiary"]]],
            "paint": { "line-color": p.road_minor, "line-width": 1.2 },
        }),
        json!({
            "id": "road-major",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "transportation",
            "minzoom": 6,
            "filter": ["in", ["get", "class"], ["literal", ["primary", "secondary", "trunk"]]],
            "paint": { "line-color": p.road_major, "line-width": 2.0 },
        }),
        json!({
            "id": "road-motorway",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "transportation",
            "minzoom": 4,
            "filter": ["==", ["get", "class"], "motorway"],
            "paint": { "line-color": p.highway, "line-width": 2.6 },
        }),
        json!({
            "id": "road-shields",
            "type": "symbol",
            "source": "openmaptiles",
            "source-layer": "transportation_name",
            "minzoom": 5,
            "filter": [
                "all",
                ["any", ["has", "route_1_network"], ["has", "network"]],
                ["any", ["has", "route_1_ref"], ["has", "ref"]]
            ],
            "layout": {
                "symbol-placement": "line",
                "symbol-spacing": 300,
                "icon-image": [
                    "concat",
                    "roadshield:",
                    ["coalesce", ["get", "route_1_network"], ["get", "network"], ""],
                    "|",
                    ["coalesce", ["get", "route_1_ref"], ["get", "ref"], ""],
                    "|",
                    ["coalesce", ["get", "route_1_name"], ["get", "name"], ""]
                ],
                "icon-rotation-alignment": "viewport",
                "icon-pitch-alignment": "viewport",
                "icon-padding": 4,
            },
        }),
    ];
    if has_glyphs {
        layers.push(json!({
            "id": "place-city",
            "type": "symbol",
            "source": "openmaptiles",
            "source-layer": "place",
            "filter": ["in", ["get", "class"], ["literal", ["city", "town"]]],
            "layout": {
                "text-field": ["get", "name"],
                "text-font": ["Noto Sans Regular"],
                "text-size": ["interpolate", ["linear"], ["zoom"], 4, 11, 10, 15],
            },
            "paint": {
                "text-color": p.label_text,
                "text-halo-color": p.label_halo,
                "text-halo-width": 1.2,
            },
        }));
    }
    layers
}

pub(super) fn fuel_station_layers(theme: MapTheme, has_glyphs: bool) -> Vec<Value> {
    let p = palette(theme);
    let mut layers = vec![
        json!({
            "id": "fuel-clusters",
            "type": "circle",
            "source": "fuel_stations",
            "filter": ["has", "point_count"],
            "paint": {
                "circle-color": p.cluster_fill,
                "circle-radius": ["step", ["get", "point_count"], 16, 25, 21, 100, 26],
                "circle-stroke-width": 2.0,
                "circle-stroke-color": p.cluster_stroke,
            },
        }),
        json!({
            "id": "fuel-stations-pin",
            "type": "circle",
            "source": "fuel_stations",
            "filter": ["!", ["has", "point_count"]],
            "paint": {
                "circle-radius": [
                    "case",
                    ["boolean", ["feature-state", "selected"], false],
                    11.0,
                    7.5,
                ],
                "circle-color": [
                    "match", ["get", "primary_fuel"],
                    "E85", "#f59e0b",
                    "E15", "#3b82f6",
                    "E50", "#ea580c",
                    "BD", "#16a34a",
                    "RD", "#0d9488",
                    "#64748b",
                ],
                "circle-stroke-width": [
                    "case",
                    ["boolean", ["feature-state", "selected"], false],
                    3.0,
                    1.8,
                ],
                "circle-stroke-color": p.pin_stroke,
            },
        }),
    ];
    if has_glyphs {
        layers.push(json!({
            "id": "fuel-cluster-count",
            "type": "symbol",
            "source": "fuel_stations",
            "filter": ["has", "point_count"],
            "layout": {
                "text-field": ["get", "point_count_abbreviated"],
                "text-font": ["Noto Sans Bold"],
                "text-size": 12,
            },
            "paint": { "text-color": "#ffffff" },
        }));
        layers.push(json!({
            "id": "fuel-stations-label",
            "type": "symbol",
            "source": "fuel_stations",
            "minzoom": 10,
            "filter": ["!", ["has", "point_count"]],
            "layout": {
                "text-field": ["get", "fuels_label"],
                "text-font": ["Noto Sans Bold"],
                "text-size": 10,
                "text-offset": [0, 1.35],
                "text-anchor": "top",
            },
            "paint": {
                "text-color": p.label_text,
                "text-halo-color": p.label_halo,
                "text-halo-width": 1.4,
            },
        }));
    }
    layers
}
