//! MapLibre-ready GeoJSON FeatureCollection serialization for station overlays.

use serde_json::{Value, json};

use crate::model::Station;

/// Converts `stations` into a GeoJSON `FeatureCollection` suitable for clustered MapLibre sources.
#[must_use]
pub fn stations_to_geojson(stations: &[&Station]) -> Value {
    let features: Vec<Value> = stations
        .iter()
        .enumerate()
        .map(|(idx, station)| {
            let fuels_label = station
                .fuels
                .iter()
                .map(|offer| offer.fuel.code())
                .collect::<Vec<_>>()
                .join(" · ");
            let primary_fuel = station
                .primary_fuel()
                .map_or("E85", crate::model::FuelType::code);
            json!({
                "type": "Feature",
                "id": idx + 1,
                "geometry": {
                    "type": "Point",
                    "coordinates": [station.longitude, station.latitude],
                },
                "properties": {
                    "id": station.id,
                    "name": station.name,
                    "primary_fuel": primary_fuel,
                    "fuels_label": fuels_label,
                    "fuel_count": station.fuels.len(),
                    "has_blender": station.has_blender_pump(),
                    "status": station.status.as_str(),
                    "source": station.source.as_str(),
                },
            })
        })
        .collect();
    json!({
        "type": "FeatureCollection",
        "features": features,
    })
}
