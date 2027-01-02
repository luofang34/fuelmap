//! OpenMapTiles Light/Dark basemap layers and clustered fuel station overlay layers with
//! multi-zoom LOD sizing so continental, regional, and street views stay uncluttered.

use serde_json::{Value, json};

use super::MapTheme;
use crate::model::FuelType;
use crate::ui_shared::fuel_color_hex;

struct Palette {
    bg: &'static str,
    water: &'static str,
    park: &'static str,
    landuse: &'static str,
    road_minor: &'static str,
    road_secondary: &'static str,
    road_major: &'static str,
    highway: &'static str,
    boundary: &'static str,
    label_text: &'static str,
    label_halo: &'static str,
    cluster_fill: &'static str,
    cluster_opacity: f64,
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
            road_secondary: "#f5e3ba",
            road_major: "#f6d79a",
            highway: "#f0a968",
            boundary: "#b0bac5",
            label_text: "#2c3642",
            label_halo: "#ffffff",
            cluster_fill: "#0f766e",
            cluster_opacity: 0.88,
            cluster_stroke: "#ffffff",
            pin_stroke: "#ffffff",
        },
        MapTheme::Dark => Palette {
            bg: "#101720",
            water: "#16304b",
            park: "#193026",
            landuse: "#16202c",
            road_minor: "#263342",
            road_secondary: "#314050",
            road_major: "#39485a",
            highway: "#5c4d35",
            boundary: "#3c4b5e",
            label_text: "#d5dfe9",
            label_halo: "#0c1219",
            cluster_fill: "#0d9488",
            cluster_opacity: 0.86,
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

fn road_layers(p: &Palette) -> Vec<Value> {
    vec![
        json!({
            "id": "road-minor",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "transportation",
            "minzoom": 11,
            "filter": ["in", ["get", "class"], ["literal", ["minor", "service", "tertiary"]]],
            "paint": {
                "line-color": p.road_minor,
                "line-width": ["interpolate", ["linear"], ["zoom"], 11, 0.45, 14, 1.1, 16, 1.8],
                "line-opacity": 0.72,
            },
        }),
        json!({
            "id": "road-secondary",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "transportation",
            "minzoom": 9,
            "filter": ["==", ["get", "class"], "secondary"],
            "paint": {
                "line-color": p.road_secondary,
                "line-width": ["interpolate", ["linear"], ["zoom"], 9, 0.5, 12, 1.1, 15, 2.0],
                "line-opacity": 0.78,
            },
        }),
        json!({
            "id": "road-major",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "transportation",
            "minzoom": 7,
            "filter": ["in", ["get", "class"], ["literal", ["primary", "trunk"]]],
            "paint": {
                "line-color": p.road_major,
                "line-width": ["interpolate", ["linear"], ["zoom"], 7, 0.5, 10, 1.2, 14, 2.4],
                "line-opacity": ["interpolate", ["linear"], ["zoom"], 7, 0.45, 10, 0.85],
            },
        }),
        json!({
            "id": "road-motorway",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "transportation",
            "minzoom": 4,
            "filter": ["==", ["get", "class"], "motorway"],
            "paint": {
                "line-color": p.highway,
                "line-width": ["interpolate", ["linear"], ["zoom"], 4, 0.55, 7, 1.0, 10, 1.8, 14, 3.2],
                "line-opacity": ["interpolate", ["linear"], ["zoom"], 4, 0.45, 8, 0.75, 11, 0.95],
            },
        }),
        json!({
            "id": "road-shields",
            "type": "symbol",
            "source": "openmaptiles",
            "source-layer": "transportation_name",
            "minzoom": 6,
            "filter": [
                "all",
                ["any", ["has", "route_1_network"], ["has", "network"]],
                ["any", ["has", "route_1_ref"], ["has", "ref"]]
            ],
            "layout": {
                "symbol-placement": "line",
                "symbol-spacing": 380,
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
    ]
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
                "line-width": 0.8,
                "line-opacity": 0.55,
                "line-dasharray": [3, 2],
            },
        }),
    ];
    layers.extend(road_layers(&p));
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
                "circle-opacity": p.cluster_opacity,
                "circle-radius": [
                    "interpolate", ["linear"], ["get", "point_count"],
                    2, 10.5,
                    25, 13.0,
                    100, 15.5,
                    400, 18.5,
                ],
                "circle-stroke-width": 1.4,
                "circle-stroke-color": p.cluster_stroke,
            },
        }),
        json!({
            "id": "fuel-stations-pin",
            "type": "circle",
            "source": "fuel_stations",
            "filter": ["!", ["has", "point_count"]],
            "paint": {
                "circle-radius": ["interpolate", ["linear"], ["zoom"], 4, 4.0, 9, 6.0, 13, 7.5],
                "circle-color": [
                    "match", ["get", "primary_fuel"],
                    "E85", fuel_color_hex(FuelType::E85),
                    "E15", fuel_color_hex(FuelType::E15),
                    "E50", fuel_color_hex(FuelType::E50),
                    "BD", fuel_color_hex(FuelType::Biodiesel),
                    "RD", fuel_color_hex(FuelType::RenewableDiesel),
                    "#64748b",
                ],
                "circle-stroke-width": 1.3,
                "circle-stroke-color": p.pin_stroke,
            },
        }),
        json!({
            "id": "fuel-stations-selected",
            "type": "circle",
            "source": "fuel_stations",
            "filter": [
                "all",
                ["!", ["has", "point_count"]],
                ["boolean", ["feature-state", "selected"], false]
            ],
            "paint": {
                "circle-radius": ["interpolate", ["linear"], ["zoom"], 4, 9.0, 10, 10.5, 14, 12.0],
                "circle-color": "rgba(0,0,0,0)",
                "circle-stroke-width": 2.6,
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
                "text-size": 10.5,
            },
            "paint": { "text-color": "#ffffff" },
        }));
        layers.push(json!({
            "id": "fuel-stations-label",
            "type": "symbol",
            "source": "fuel_stations",
            "minzoom": 11,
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
