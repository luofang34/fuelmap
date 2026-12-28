//! MapLibre Style v8 JSON builder supporting Globe/Mercator projections, OpenFreeMap,
//! offline `pmtiles://` vector & DEM topo sources, Light/Dark themes, and driving overlays.

mod layers;
mod sprites;
mod topo;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub use sprites::{PinSprite, generate_fuel_pin_sprites};

/// Default OpenFreeMap OpenMapTiles TileJSON URL.
pub const DEFAULT_OPENFREEMAP_URL: &str = "https://tiles.openfreemap.org/planet";
/// Default OpenFreeMap Noto Sans glyph range URL template.
pub const DEFAULT_GLYPHS_URL: &str = "https://tiles.openfreemap.org/fonts/{fontstack}/{range}.pbf";
/// Default Mapterhorn online DEM TileJSON URL.
pub const DEFAULT_MAPTERHORN_URL: &str = "https://tiles.mapterhorn.com/tilejson.json";

/// Visual map appearance aligned with iOS/iPadOS/Android system Light & Dark modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapTheme {
    /// Bright daytime map theme.
    Light,
    /// Low-glare nighttime map theme.
    Dark,
}

/// Root map projection mode emitted in Style JSON `"projection"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapProjection {
    /// Default 3D globe at low zoom blending smoothly into Mercator at high zoom.
    #[default]
    Globe,
    /// Flat Web Mercator map at every zoom level.
    Mercator,
    /// Pure vertical-perspective globe at every zoom level (free-globe navigation).
    VerticalPerspective,
}

impl MapProjection {
    /// MapLibre Style Specification `"projection.type"` string.
    #[must_use]
    pub const fn style_type(self) -> &'static str {
        match self {
            Self::Globe => "globe",
            Self::Mercator => "mercator",
            Self::VerticalPerspective => "vertical-perspective",
        }
    }
}

/// Elevation encoding used by raster DEM tiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DemEncoding {
    /// Terrarium RGB encoding (`(R*256 + G + B/256) - 32768`).
    #[default]
    Terrarium,
    /// Mapbox Terrain-RGB encoding.
    Mapbox,
}

impl DemEncoding {
    /// MapLibre Style Specification `"encoding"` string.
    #[must_use]
    pub const fn style_value(self) -> &'static str {
        match self {
            Self::Terrarium => "terrarium",
            Self::Mapbox => "mapbox",
        }
    }
}

/// Topographic DEM elevation source for shaded relief and optional 3D terrain.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TopoSource {
    /// No topographic elevation layers.
    #[default]
    None,
    /// Online Mapterhorn DEM TileJSON source.
    OnlineMapterhorn {
        /// Enable 3D terrain extrusion in addition to `color-relief` and `hillshade`.
        enable_3d_terrain: bool,
    },
    /// Local or remote `pmtiles://` raster DEM archive.
    OfflinePmTiles {
        /// Archive URI or absolute local path (normalized to `pmtiles://...`).
        uri: String,
        /// Tile elevation encoding.
        encoding: DemEncoding,
        /// Enable 3D terrain extrusion in addition to `color-relief` and `hillshade`.
        enable_3d_terrain: bool,
    },
}

/// Vector tile basemap source backing the OpenMapTiles layer stack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BasemapSource {
    /// Online OpenFreeMap vector tiles with on-disk HTTP caching.
    OpenFreeMap,
    /// Local bundle, downloaded file, or remote `pmtiles://` vector tile archive.
    PmTiles {
        /// Archive URI or absolute local path (normalized to `pmtiles://...`).
        uri: String,
    },
    /// Omit vector basemap source (for offline topo-only relief rendering).
    None,
}

/// Full MapLibre Style v8 configuration supporting Globe, topo DEM, offline packs, and driving UI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StyleConfig {
    /// Light or Dark visual palette.
    pub theme: MapTheme,
    /// Root map projection (`Globe` by default).
    pub projection: MapProjection,
    /// Vector basemap source (or `None` for topo-only offline rendering).
    pub basemap: BasemapSource,
    /// Optional topographic DEM source for relief/hillshade/3D terrain.
    pub topo: TopoSource,
    /// Optional glyph URL template or local directory path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glyphs_url: Option<String>,
    /// Whether to emit `"sky": {}` for globe projections.
    pub show_sky: bool,
    /// Vertical exaggeration factor for 3D terrain (clamped to `0.1..=5.0`).
    pub terrain_exaggeration: f64,
}

impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            theme: MapTheme::Light,
            projection: MapProjection::Globe,
            basemap: BasemapSource::OpenFreeMap,
            topo: TopoSource::None,
            glyphs_url: None,
            show_sky: true,
            terrain_exaggeration: 1.0,
        }
    }
}

/// Normalizes a local path or URL into a valid `pmtiles://` source URL.
#[must_use]
pub fn normalize_pmtiles_uri(uri: &str) -> String {
    let trimmed = uri.trim();
    if trimmed.starts_with("pmtiles://") {
        trimmed.to_owned()
    } else if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("file://")
    {
        format!("pmtiles://{trimmed}")
    } else {
        format!("pmtiles://file://{trimmed}")
    }
}

/// Normalizes a glyph directory path or URL template into a MapLibre `{fontstack}/{range}.pbf` URL.
#[must_use]
pub fn normalize_glyphs_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    let base = if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("file://")
    {
        trimmed.to_owned()
    } else {
        format!("file://{trimmed}")
    };
    if base.contains("{fontstack}") {
        base
    } else {
        format!("{base}/{{fontstack}}/{{range}}.pbf")
    }
}

fn build_sources(config: &StyleConfig) -> (Map<String, Value>, Option<Value>) {
    let mut sources = Map::new();
    match &config.basemap {
        BasemapSource::OpenFreeMap => {
            sources.insert(
                "openmaptiles".to_owned(),
                json!({
                    "type": "vector",
                    "url": DEFAULT_OPENFREEMAP_URL,
                    "attribution": "© OpenFreeMap © OpenMapTiles © OpenStreetMap contributors",
                }),
            );
        }
        BasemapSource::PmTiles { uri } => {
            sources.insert(
                "openmaptiles".to_owned(),
                json!({
                    "type": "vector",
                    "url": normalize_pmtiles_uri(uri),
                    "attribution": "© OpenFreeMap © OpenMapTiles © OpenStreetMap contributors",
                }),
            );
        }
        BasemapSource::None => {}
    }

    let terrain = match &config.topo {
        TopoSource::None => None,
        TopoSource::OnlineMapterhorn { enable_3d_terrain } => {
            let dem = json!({
                "type": "raster-dem",
                "url": DEFAULT_MAPTERHORN_URL,
                "attribution": "© Mapterhorn",
            });
            sources.insert("topo_dem".to_owned(), dem.clone());
            sources.insert("topo_hillshade".to_owned(), dem);
            enable_3d_terrain.then(|| {
                json!({
                    "source": "topo_dem",
                    "exaggeration": config.terrain_exaggeration.clamp(0.1, 5.0),
                })
            })
        }
        TopoSource::OfflinePmTiles {
            uri,
            encoding,
            enable_3d_terrain,
        } => {
            let dem = json!({
                "type": "raster-dem",
                "url": normalize_pmtiles_uri(uri),
                "encoding": encoding.style_value(),
                "attribution": "© Mapterhorn (Offline Topo)",
            });
            sources.insert("topo_dem".to_owned(), dem.clone());
            sources.insert("topo_hillshade".to_owned(), dem);
            enable_3d_terrain.then(|| {
                json!({
                    "source": "topo_dem",
                    "exaggeration": config.terrain_exaggeration.clamp(0.1, 5.0),
                })
            })
        }
    };

    let empty_fc = json!({ "type": "FeatureCollection", "features": [] });
    sources.insert(
        "driving_route".to_owned(),
        json!({ "type": "geojson", "data": empty_fc }),
    );
    sources.insert(
        "user_location".to_owned(),
        json!({ "type": "geojson", "data": empty_fc }),
    );
    sources.insert(
        "fuel_stations".to_owned(),
        json!({
            "type": "geojson",
            "data": empty_fc,
            "cluster": true,
            "clusterRadius": 44,
            "clusterMaxZoom": 11,
        }),
    );
    (sources, terrain)
}

/// Builds a complete MapLibre Style v8 JSON document from [`StyleConfig`].
#[must_use]
pub fn build_style_json(config: &StyleConfig) -> String {
    let resolved_glyphs = config
        .glyphs_url
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(normalize_glyphs_url)
        .or_else(|| {
            (config.basemap == BasemapSource::OpenFreeMap).then(|| DEFAULT_GLYPHS_URL.to_owned())
        });
    let has_glyphs = resolved_glyphs.is_some();
    let has_topo = config.topo != TopoSource::None;
    let has_vector = config.basemap != BasemapSource::None;

    let mut style_layers = Vec::new();
    style_layers.push(layers::background_layer(config.theme));
    if has_topo {
        style_layers.extend(topo::topo_layers(config.theme));
    }
    if has_vector {
        style_layers.extend(layers::basemap_layers(config.theme, has_topo, has_glyphs));
    }
    style_layers.extend(topo::driving_overlay_layers(config.theme));
    style_layers.extend(layers::fuel_station_layers(config.theme, has_glyphs));

    let (sources, terrain) = build_sources(config);
    let mut doc = Map::new();
    doc.insert("version".to_owned(), json!(8));
    doc.insert(
        "name".to_owned(),
        json!(match config.theme {
            MapTheme::Light => "FuelMap Light",
            MapTheme::Dark => "FuelMap Dark",
        }),
    );
    doc.insert("center".to_owned(), json!([-98.5, 39.8]));
    doc.insert(
        "zoom".to_owned(),
        json!(match config.projection {
            MapProjection::Mercator => 4.0,
            MapProjection::Globe | MapProjection::VerticalPerspective => 2.5,
        }),
    );
    doc.insert(
        "projection".to_owned(),
        json!({ "type": config.projection.style_type() }),
    );
    if config.show_sky && config.projection != MapProjection::Mercator {
        doc.insert("sky".to_owned(), json!({}));
    }
    if let Some(glyphs) = resolved_glyphs {
        doc.insert("glyphs".to_owned(), json!(glyphs));
    }
    if let Some(t) = terrain {
        doc.insert("terrain".to_owned(), t);
    }
    doc.insert("sources".to_owned(), Value::Object(sources));
    doc.insert("layers".to_owned(), Value::Array(style_layers));
    serde_json::to_string(&Value::Object(doc)).unwrap_or_else(|_| "{}".to_owned())
}

/// Builds a MapLibre Style v8 JSON string using the default Globe projection.
#[must_use]
pub fn build_map_style_json(
    theme: MapTheme,
    basemap: &BasemapSource,
    glyphs_url: Option<&str>,
) -> String {
    build_style_json(&StyleConfig {
        theme,
        projection: MapProjection::Globe,
        basemap: basemap.clone(),
        topo: TopoSource::None,
        glyphs_url: glyphs_url.map(str::to_owned),
        show_sky: true,
        terrain_exaggeration: 1.0,
    })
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
