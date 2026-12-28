//! Route corridor spatial query backed by `rstar` R-tree and local tangent projection.

use rstar::AABB;

use super::StationCatalog;
use crate::community::haversine_meters;
use crate::model::{Station, StationFilter};

/// Returns `(distance_to_segment_m, fraction_along_segment)`.
fn point_to_segment_distance_m(
    p_lat: f64,
    p_lon: f64,
    a_lat: f64,
    a_lon: f64,
    b_lat: f64,
    b_lon: f64,
) -> (f64, f64) {
    let ref_lat = ((a_lat + b_lat) * 0.5).to_radians();
    let cos_lat = ref_lat.cos().abs().max(0.05);
    let m_per_lat = 111_132.92;
    let m_per_lon = 111_319.49 * cos_lat;

    let ax = a_lon * m_per_lon;
    let ay = a_lat * m_per_lat;
    let bx = b_lon * m_per_lon;
    let by = b_lat * m_per_lat;
    let px = p_lon * m_per_lon;
    let py = p_lat * m_per_lat;

    let vx = bx - ax;
    let vy = by - ay;
    let seg_len_sq = vx * vx + vy * vy;
    let t = if seg_len_sq <= f64::EPSILON {
        0.0
    } else {
        (((px - ax) * vx + (py - ay) * vy) / seg_len_sq).clamp(0.0, 1.0)
    };
    let proj_lat = a_lat + t * (b_lat - a_lat);
    let proj_lon = a_lon + t * (b_lon - a_lon);
    let dist_m = haversine_meters(p_lat, p_lon, proj_lat, proj_lon);
    (dist_m, t)
}

fn polyline_cumulative_m(polyline: &[[f64; 2]]) -> Vec<f64> {
    let mut cumulative = Vec::with_capacity(polyline.len());
    let mut total = 0.0;
    let mut prev: Option<[f64; 2]> = None;
    for pt in polyline {
        if let Some(p) = prev {
            total += haversine_meters(p[0], p[1], pt[0], pt[1]);
        }
        cumulative.push(total);
        prev = Some(*pt);
    }
    cumulative
}

fn polyline_envelope(polyline: &[[f64; 2]], corridor_km: f64) -> Option<AABB<[f64; 2]>> {
    let first = polyline.first()?;
    let (mut min_lat, mut max_lat) = (first[0], first[0]);
    let (mut min_lon, mut max_lon) = (first[1], first[1]);
    for pt in polyline.iter().skip(1) {
        if !pt[0].is_finite() || !pt[1].is_finite() {
            return None;
        }
        min_lat = min_lat.min(pt[0]);
        max_lat = max_lat.max(pt[0]);
        min_lon = min_lon.min(pt[1]);
        max_lon = max_lon.max(pt[1]);
    }
    let lat_pad = (corridor_km / 110.574).max(0.01);
    let mid_lat = ((min_lat + max_lat) * 0.5).to_radians();
    let lon_pad = (corridor_km / (111.320 * mid_lat.cos().abs().max(0.1))).max(0.01);
    Some(AABB::from_corners(
        [min_lon - lon_pad, min_lat - lat_pad],
        [max_lon + lon_pad, max_lat + lat_pad],
    ))
}

impl StationCatalog {
    /// Finds stations within `corridor_km` of `polyline` (`[latitude, longitude]` points),
    /// returning `(station, detour_km, along_route_km)` sorted by progress along the route then
    /// smallest detour distance.
    #[must_use]
    pub fn query_corridor(
        &self,
        polyline: &[[f64; 2]],
        corridor_km: f64,
        filter: &StationFilter,
        limit: usize,
    ) -> Vec<(&Station, f64, f64)> {
        if polyline.len() < 2 || !corridor_km.is_finite() || corridor_km <= 0.0 || limit == 0 {
            return Vec::new();
        }
        let Some(env) = polyline_envelope(polyline, corridor_km) else {
            return Vec::new();
        };
        let cumulative = polyline_cumulative_m(polyline);
        let corridor_m = corridor_km * 1000.0;
        let mut results: Vec<(&Station, f64, f64)> = Vec::new();

        for entry in self.tree.locate_in_envelope_intersecting(&env) {
            let Some(station) = self.stations.get(entry.index) else {
                continue;
            };
            if !filter.matches(station) {
                continue;
            }
            let mut best: Option<(f64, f64)> = None;
            for (seg_idx, pair) in polyline.windows(2).enumerate() {
                let (Some(a), Some(b)) = (pair.first(), pair.get(1)) else {
                    continue;
                };
                let (dist_m, t) = point_to_segment_distance_m(
                    station.latitude,
                    station.longitude,
                    a[0],
                    a[1],
                    b[0],
                    b[1],
                );
                let start_m = cumulative.get(seg_idx).copied().unwrap_or(0.0);
                let end_m = cumulative.get(seg_idx + 1).copied().unwrap_or(start_m);
                let along_m = start_m + t * (end_m - start_m);
                match best {
                    None => best = Some((dist_m, along_m)),
                    Some((best_d, _)) if dist_m < best_d => best = Some((dist_m, along_m)),
                    _ => {}
                }
            }
            if let Some((best_dist_m, along_m)) = best
                && best_dist_m <= corridor_m
            {
                results.push((station, best_dist_m / 1000.0, along_m / 1000.0));
            }
        }

        results.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.1.total_cmp(&b.1)));
        results.truncate(limit);
        results
    }
}
