//! MapLibre Style v8 JSON builder supporting OpenFreeMap and `pmtiles://` sources in Light/Dark.

mod layers;
mod sprites;

use serde::{Deserialize, Serialize};
use serde_json::json;

pub use sprites::{PinSprite, generate_fuel_pin_sprites};

/// Default OpenFreeMap OpenMapTiles TileJSON URL.
pub const DEFAULT_OPENFREEMAP_URL: &str = "https://tiles.openfreemap.org/planet";
/// Default OpenFreeMap Noto Sans glyph range URL template.
pub const DEFAULT_GLYPHS_URL: &str = "https://tiles.openfreemap.org/fonts/{fontstack}/{range}.pbf";

/// Visual map appearance aligned with iOS/iPadOS/Android system Light & Dark modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapTheme {
    /// Bright daytime map theme.
    Light,
    /// Low-glare nighttime map theme.
    Dark,
}

/// Vector tile basemap source backing the OpenMapTiles layer stack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BasemapSource {
    /// Online OpenFreeMap vector tiles with on-disk HTTP caching.
    OpenFreeMap,
    /// Local bundle, downloaded file, or remote `pmtiles://` vector tile archive.
    PmTiles {
        /// Archive URI (automatically prefixed with `pmtiles://` if omitted).
        uri: String,
    },
}

/// Builds a complete MapLibre Style v8 JSON string combining the chosen basemap, theme, glyphs,
/// and clustered `"fuel_stations"` GeoJSON source with `feature-state` selection highlight.
#[must_use]
pub fn build_map_style_json(
    theme: MapTheme,
    basemap: &BasemapSource,
    glyphs_url: Option<&str>,
) -> String {
    let source_url = match basemap {
        BasemapSource::OpenFreeMap => DEFAULT_OPENFREEMAP_URL.to_owned(),
        BasemapSource::PmTiles { uri } => {
            if uri.starts_with("pmtiles://") {
                uri.clone()
            } else {
                format!("pmtiles://{uri}")
            }
        }
    };
    let glyphs = glyphs_url.unwrap_or(DEFAULT_GLYPHS_URL);
    let mut style_layers = layers::basemap_layers(theme);
    style_layers.extend(layers::fuel_station_layers(theme));

    let doc = json!({
        "version": 8,
        "name": match theme {
            MapTheme::Light => "FuelMap Light",
            MapTheme::Dark => "FuelMap Dark",
        },
        "center": [-98.5, 39.8],
        "zoom": 4.0,
        "glyphs": glyphs,
        "sources": {
            "openmaptiles": {
                "type": "vector",
                "url": source_url,
                "attribution": "© OpenFreeMap © OpenMapTiles © OpenStreetMap contributors",
            },
            "fuel_stations": {
                "type": "geojson",
                "data": {
                    "type": "FeatureCollection",
                    "features": [],
                },
                "cluster": true,
                "clusterRadius": 44,
                "clusterMaxZoom": 11,
            }
        },
        "layers": style_layers,
    });
    serde_json::to_string(&doc).unwrap_or_else(|_| "{}".to_owned())
}

/// Utility helper returning the primary fuel pin sprite ID for a station property string.
#[must_use]
pub fn pin_sprite_id(primary_fuel: &str) -> &'static str {
    match primary_fuel {
        "E85" => "pin-e85",
        "E15" => "pin-e15",
        "E50" => "pin-e50",
        "BD" => "pin-bd",
        "RD" => "pin-rd",
        _ => "pin-multi",
    }
}
