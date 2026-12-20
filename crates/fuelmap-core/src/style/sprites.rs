//! Procedural straight-alpha RGBA8 pin sprite generator for `MapController::add_image_rgba8`.

/// Straight-alpha RGBA8 sprite image ready to upload into `maplibre-rs`.
#[derive(Clone, Debug, PartialEq)]
pub struct PinSprite {
    /// Image identifier referenced by MapLibre style `icon-image` expressions.
    pub id: &'static str,
    /// Sprite width in pixels.
    pub width: u32,
    /// Sprite height in pixels.
    pub height: u32,
    /// Display scale factor (`2.0` for crisp Retina pins).
    pub pixel_ratio: f32,
    /// Tightly packed RGBA8 bytes (`width * height * 4`).
    pub rgba: Vec<u8>,
}

const SPECS: [(&str, [u8; 3]); 6] = [
    ("pin-e85", [245, 158, 11]),
    ("pin-e15", [59, 130, 246]),
    ("pin-e50", [234, 88, 12]),
    ("pin-bd", [22, 163, 74]),
    ("pin-rd", [13, 148, 136]),
    ("pin-multi", [100, 116, 139]),
];

/// Generates 32×32 (@2x) anti-aliased circular fuel pin sprites with white border rings.
#[must_use]
pub fn generate_fuel_pin_sprites() -> Vec<PinSprite> {
    let size = 32_u32;
    SPECS
        .iter()
        .map(|(id, rgb)| PinSprite {
            id,
            width: size,
            height: size,
            pixel_ratio: 2.0,
            rgba: render_badge(size, *rgb),
        })
        .collect()
}

fn render_badge(size: u32, fill: [u8; 3]) -> Vec<u8> {
    let mut out = vec![0_u8; (size as usize) * (size as usize) * 4];
    let center = (size as f32 - 1.0) * 0.5;
    let outer_r = size as f32 * 0.42;
    let inner_r = outer_r - 2.6;

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = (outer_r + 0.5 - dist).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let ring_mix = (dist - inner_r).clamp(0.0, 1.0);
            let r = f32::from(fill[0]) * (1.0 - ring_mix) + 255.0 * ring_mix;
            let g = f32::from(fill[1]) * (1.0 - ring_mix) + 255.0 * ring_mix;
            let b = f32::from(fill[2]) * (1.0 - ring_mix) + 255.0 * ring_mix;
            let idx = ((y as usize) * (size as usize) + (x as usize)) * 4;
            if let Some(px) = out.get_mut(idx..idx + 4) {
                px.copy_from_slice(&[
                    r.round() as u8,
                    g.round() as u8,
                    b.round() as u8,
                    (alpha * 255.0).round() as u8,
                ]);
            }
        }
    }
    out
}
