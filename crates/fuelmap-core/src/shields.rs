//! OSM Americana ShieldJSON highway shield generation and straight-alpha RGBA8 rasterization
//! powered by [`roadshield`].

#[cfg(feature = "native")]
use std::collections::HashMap;
#[cfg(feature = "native")]
use std::io::Cursor;

#[cfg(feature = "native")]
use roadshield::ResourceResolver;
use roadshield::{
    DisplayContext, Engine, Rendering, ResourcePack, RouteDescriptor, ShieldError, ShieldSymbol,
    TextHaloJoin, UnknownNetworkPolicy,
};

use crate::error::FuelMapError;

/// Image-ID prefix emitted by the `"road-shields"` MapLibre symbol layer.
pub const ROADSHIELD_PREFIX: &str = "roadshield:";

/// Rasterized straight-alpha RGBA8 highway shield sprite with an owned cache ID.
#[derive(Clone, Debug, PartialEq)]
pub struct ShieldSprite {
    /// Dynamic sprite identifier (e.g., `"roadshield:US:I|95|"`).
    pub id: String,
    /// Image width in physical pixels.
    pub width: u32,
    /// Image height in physical pixels.
    pub height: u32,
    /// Straight-alpha RGBA8 pixel bytes (`width * height * 4`).
    pub rgba: Vec<u8>,
    /// Device pixel ratio used when rasterizing.
    pub pixel_ratio: f32,
}

#[cfg(feature = "native")]
const BUNDLED_PACK_ZST: &[u8] = include_bytes!("../assets/roadshield-americana.pack.zst");

#[cfg(feature = "native")]
const PACK_MAGIC: &[u8; 8] = b"FMRSPK01";

#[cfg(feature = "native")]
const MAX_RASTER_DIM: u32 = 256;

#[cfg(feature = "native")]
struct MapResourceResolver(HashMap<String, Vec<u8>>);

#[cfg(feature = "native")]
impl ResourceResolver for MapResourceResolver {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }
}

#[cfg(feature = "native")]
fn read_u32_le(bytes: &[u8], offset: &mut usize) -> Result<u32, FuelMapError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| FuelMapError::InvalidInput("roadshield pack offset overflow".to_owned()))?;
    let slice = bytes
        .get(*offset..end)
        .ok_or_else(|| FuelMapError::InvalidInput("truncated roadshield pack".to_owned()))?;
    let arr: [u8; 4] = slice
        .try_into()
        .map_err(|_| FuelMapError::InvalidInput("invalid u32 slice in pack".to_owned()))?;
    *offset = end;
    Ok(u32::from_le_bytes(arr))
}

#[cfg(feature = "native")]
fn unpack_americana_archive(zstd_bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>, FuelMapError> {
    let raw = zstd::stream::decode_all(Cursor::new(zstd_bytes))?;
    let magic = raw
        .get(0..8)
        .ok_or_else(|| FuelMapError::InvalidInput("roadshield pack missing header".to_owned()))?;
    if magic != PACK_MAGIC {
        return Err(FuelMapError::InvalidInput(
            "invalid roadshield pack magic".to_owned(),
        ));
    }
    let mut offset = 8_usize;
    let count = read_u32_le(&raw, &mut offset)? as usize;
    let mut files = HashMap::with_capacity(count);
    for _ in 0..count {
        let key_len = read_u32_le(&raw, &mut offset)? as usize;
        let key_end = offset
            .checked_add(key_len)
            .ok_or_else(|| FuelMapError::InvalidInput("roadshield key overflow".to_owned()))?;
        let key_bytes = raw
            .get(offset..key_end)
            .ok_or_else(|| FuelMapError::InvalidInput("truncated roadshield key".to_owned()))?;
        let key = std::str::from_utf8(key_bytes)
            .map_err(|err| FuelMapError::InvalidInput(format!("invalid UTF-8 pack key: {err}")))?
            .to_owned();
        offset = key_end;

        let val_len = read_u32_le(&raw, &mut offset)? as usize;
        let val_end = offset
            .checked_add(val_len)
            .ok_or_else(|| FuelMapError::InvalidInput("roadshield value overflow".to_owned()))?;
        let val_bytes = raw
            .get(offset..val_end)
            .ok_or_else(|| FuelMapError::InvalidInput("truncated roadshield value".to_owned()))?;
        offset = val_end;
        files.insert(key, val_bytes.to_vec());
    }
    Ok(files)
}

/// Normalizes OpenMapTiles fallback short network codes into Americana ShieldJSON network keys.
#[must_use]
pub fn normalize_network_code(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.contains(':') {
        return trimmed;
    }
    match trimmed {
        "us-interstate" => "US:I",
        "us-highway" => "US:US",
        "ca-transcanada" => "CA:transcanada",
        "gb-motorway" => "GB:M",
        "gb-trunk" => "GB:A",
        other => other,
    }
}

/// Parses `"roadshield:<network>|<ref>|<name>"` into `(network, ref, optional_name)`.
#[must_use]
pub fn parse_shield_image_id(image_id: &str) -> Option<(&str, &str, Option<&str>)> {
    let payload = image_id.strip_prefix(ROADSHIELD_PREFIX)?;
    let mut parts = payload.splitn(3, '|');
    let network = normalize_network_code(parts.next()?);
    let reference = parts.next()?.trim();
    if network.is_empty() || reference.is_empty() {
        return None;
    }
    let name = parts.next().map(str::trim).filter(|s| !s.is_empty());
    Some((network, reference, name))
}

#[cfg(feature = "native")]
fn premultiplied_to_straight_rgba(src: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len());
    for &[r, g, b, a] in src.as_chunks::<4>().0 {
        if a == 0 || a == 255 {
            out.extend_from_slice(&[r, g, b, a]);
        } else {
            let af = f32::from(a);
            let unpremul =
                |c: u8| -> u8 { ((f32::from(c) * 255.0) / af).round().clamp(0.0, 255.0) as u8 };
            out.extend_from_slice(&[unpremul(r), unpremul(g), unpremul(b), a]);
        }
    }
    out
}

/// Thread-safe road shield renderer backed by the bundled OSM Americana ShieldJSON pack.
pub struct RoadShieldRenderer {
    engine: Engine,
}

impl RoadShieldRenderer {
    /// Loads the embedded Americana ShieldJSON pack and constructs a [`roadshield::Engine`].
    #[cfg(feature = "native")]
    pub fn bundled() -> Result<Self, FuelMapError> {
        let files = unpack_americana_archive(BUNDLED_PACK_ZST)?;
        let resolver = MapResourceResolver(files);
        let pack = ResourcePack::load(&resolver)
            .map_err(|err| FuelMapError::InvalidInput(format!("roadshield pack error: {err}")))?;
        let engine = Engine::new(pack)
            .map_err(|err| FuelMapError::InvalidInput(format!("roadshield engine error: {err}")))?;
        Ok(Self { engine })
    }

    /// Constructs a renderer from an already loaded [`ResourcePack`].
    pub fn from_pack(pack: ResourcePack) -> Result<Self, FuelMapError> {
        let engine = Engine::new(pack)
            .map_err(|err| FuelMapError::InvalidInput(format!("roadshield engine error: {err}")))?;
        Ok(Self { engine })
    }

    /// Renders a `"roadshield:<network>|<ref>|<name>"` ID into a self-contained SVG symbol.
    /// Returns `Ok(None)` cleanly for unknown networks, empty refs, or declined shields.
    pub fn render_svg(&self, image_id: &str) -> Result<Option<ShieldSymbol>, FuelMapError> {
        self.render_svg_for_dpr(image_id, 2.0)
    }

    /// Renders a `"roadshield:<network>|<ref>|<name>"` ID on a 1x or 2x Americana pixel grid.
    pub fn render_svg_for_dpr(
        &self,
        image_id: &str,
        pixel_ratio: f32,
    ) -> Result<Option<ShieldSymbol>, FuelMapError> {
        let Some((network, reference, name)) = parse_shield_image_id(image_id) else {
            return Ok(None);
        };
        let mut route = RouteDescriptor::new(network, reference);
        if let Some(route_name) = name {
            route = route.with_name(route_name);
        }
        let ctx = DisplayContext {
            pixel_grid: if pixel_ratio >= 1.5 { 2 } else { 1 },
            unknown_network: UnknownNetworkPolicy::Unsupported,
            text_halo_join: TextHaloJoin::Round,
            ..DisplayContext::default()
        };
        match self.engine.render(&route, &ctx) {
            Ok(Rendering::Symbol(symbol)) => Ok(Some(*symbol)),
            Ok(Rendering::NoShield { .. }) => Ok(None),
            Err(ShieldError::UnknownNetwork { .. } | ShieldError::InvalidInput { .. }) => Ok(None),
            Err(err) => Err(FuelMapError::InvalidInput(format!(
                "roadshield render failed for {image_id}: {err}"
            ))),
        }
    }

    /// Renders a `"roadshield:<network>|<ref>|<name>"` ID into a straight-alpha RGBA8 sprite
    /// ready for `MapController::add_image_rgba8`.
    #[cfg(feature = "native")]
    pub fn render_rgba8(
        &self,
        image_id: &str,
        pixel_ratio: f32,
    ) -> Result<Option<ShieldSprite>, FuelMapError> {
        let dpr = if pixel_ratio.is_finite() {
            pixel_ratio.clamp(1.0, 4.0)
        } else {
            2.0
        };
        let Some(symbol) = self.render_svg_for_dpr(image_id, dpr)? else {
            return Ok(None);
        };
        let tree = resvg::usvg::Tree::from_str(
            &symbol.svg,
            &resvg::usvg::Options::default(),
            &resvg::usvg::Resolvers::default(),
        )
        .map_err(|err| FuelMapError::InvalidInput(format!("shield SVG parse error: {err}")))?;
        let base_size = tree.size();
        let width = ((base_size.width() * dpr).ceil() as u32).clamp(1, MAX_RASTER_DIM);
        let height = ((base_size.height() * dpr).ceil() as u32).clamp(1, MAX_RASTER_DIM);
        let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or_else(|| {
            FuelMapError::InvalidInput(format!("failed to allocate {width}x{height} shield pixmap"))
        })?;
        let sx = (width as f32) / base_size.width().max(1e-3);
        let sy = (height as f32) / base_size.height().max(1e-3);
        let transform = tiny_skia::Transform::from_scale(sx, sy);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        let rgba = premultiplied_to_straight_rgba(pixmap.data());
        Ok(Some(ShieldSprite {
            id: image_id.to_owned(),
            width,
            height,
            rgba,
            pixel_ratio: dpr,
        }))
    }
}

#[cfg(all(test, feature = "native"))]
mod tests {
    use super::{RoadShieldRenderer, parse_shield_image_id};

    #[test]
    fn normalizes_openmaptiles_short_networks() {
        let parsed = parse_shield_image_id("roadshield:us-interstate|80|");
        assert_eq!(parsed, Some(("US:I", "80", None)));
        let full = parse_shield_image_id("roadshield:US:CA|101|Hollywood Freeway");
        assert_eq!(full, Some(("US:CA", "101", Some("Hollywood Freeway"))));
        assert_eq!(parse_shield_image_id("pin-e85"), None);
    }

    #[test]
    fn renders_us_shields_and_ignores_unknown() -> Result<(), Box<dyn std::error::Error>> {
        let renderer = RoadShieldRenderer::bundled()?;
        for id in [
            "roadshield:US:I|95|",
            "roadshield:US:US|66|",
            "roadshield:us-interstate|80|",
            "roadshield:US:CA|101|",
        ] {
            let sprite = renderer
                .render_rgba8(id, 2.0)?
                .ok_or_else(|| format!("expected shield sprite for {id}"))?;
            assert!(sprite.width > 8 && sprite.height > 8);
            assert_eq!(
                sprite.rgba.len(),
                (sprite.width * sprite.height * 4) as usize
            );
            assert!(
                sprite.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 200),
                "expected opaque pixels in {id}"
            );
        }
        assert!(matches!(
            renderer.render_rgba8("roadshield:UNKNOWN:NET|99|", 2.0),
            Ok(None)
        ));
        assert!(matches!(
            renderer.render_rgba8("roadshield:US:I||", 2.0),
            Ok(None)
        ));
        Ok(())
    }
}
