//! Static GitHub Pages `index.html` status page generator for published snapshots.

use fuelmap_core::CatalogManifest;

/// Renders a minimal HTML status page documenting the latest snapshot manifest.
#[must_use]
pub fn render_status_html(manifest: &CatalogManifest) -> String {
    let mut rows = String::new();
    for (fuel, count) in &manifest.counts {
        rows.push_str(&format!("<tr><td>{fuel}</td><td>{count}</td></tr>\n"));
    }
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>FuelMap Data Feed</title>
  <style>
    body {{ font-family: system-ui, -apple-system, sans-serif; max-width: 680px; margin: 2rem auto; padding: 0 1rem; color: #1f2937; line-height: 1.5; }}
    code {{ background: #f3f4f6; padding: 0.15rem 0.35rem; border-radius: 4px; font-size: 0.9em; word-break: break-all; }}
    table {{ border-collapse: collapse; width: 100%; margin: 1rem 0; }}
    th, td {{ border-bottom: 1px solid #e5e7eb; text-align: left; padding: 0.4rem 0.5rem; }}
    footer {{ margin-top: 2rem; font-size: 0.85rem; color: #6b7280; }}
  </style>
</head>
<body>
  <h1>FuelMap Data Feed</h1>
  <p>Offline-first alternative fuel snapshot published automatically from DOE/NLR AFDC and verified community overlays.</p>
  <ul>
    <li>Manifest: <a href="manifest.json"><code>manifest.json</code></a></li>
    <li>Compressed Snapshot: <a href="{data_url}"><code>{data_url}</code></a> ({byte_size} bytes)</li>
    <li>Schema Version: <code>{schema_version}</code></li>
    <li>Generated At: <code>{generated_at}</code></li>
    <li>Total Stations: <code>{total_stations}</code></li>
    <li>SHA-256: <code>{sha256}</code></li>
  </ul>
  <table>
    <thead><tr><th>Fuel</th><th>Station Offers</th></tr></thead>
    <tbody>
{rows}
    </tbody>
  </table>
  <footer>
    Data attribution: U.S. DOE Alternative Fuels Data Center (NLR), &copy; OpenStreetMap contributors, and OpenFreeMap.
    Source: <a href="https://github.com/luofang34/fuelmap">luofang34/fuelmap</a> (AGPL-3.0-or-later).
  </footer>
</body>
</html>
"#,
        data_url = manifest.data_url,
        byte_size = manifest.byte_size,
        schema_version = manifest.schema_version,
        generated_at = manifest.generated_at,
        total_stations = manifest.total_stations,
        sha256 = manifest.sha256,
        rows = rows,
    )
}
