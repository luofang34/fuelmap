# FuelMap — Architecture & Design Specification (`AGENTS.md`)

FuelMap is an offline-first, cross-platform alternative fuel station map powered by [`maplibre-rs-experimental`](https://github.com/luofang34/maplibre-rs-experimental). All domain logic, spatial indexing, filtering, data ingestion, and map styling live in Rust; iOS/iPadOS and Android provide thin, platform-native UI shells.

---

## 1. Project Overview & MVP Scope

- **License:** `AGPL-3.0-or-later` (see [`LICENSE`](LICENSE)), aligned with `maplibre-rs-experimental`. Preserve required attribution notices for DOE/NREL AFDC, OpenStreetMap (`© OpenStreetMap contributors`), and OpenFreeMap in app UI and documentation.
- **Base Data Source:** U.S. Department of Energy Alternative Fuels Data Center (AFDC) via the NREL Developer Network API (`https://developer.nrel.gov/api/alt-fuel-stations/v1`), optionally enriched with OpenStreetMap (`amenity=fuel` + `fuel:e15=yes`) to cover standalone retail E15 pumps outside EPAct's alternative-fuel definition.

### MVP Target Fuels (Liquid)
| Fuel | Code / Source Mapping | Notes |
| --- | --- | --- |
| **E85** | AFDC `fuel_type=E85` | Flex-fuel stations (US & Canada) |
| **E15 (Unleaded 88)** | AFDC `e85_other_ethanol_blends` contains `E15` + optional OSM `fuel:e15=yes` | AFDC alone omits standalone retail E15 stations |
| **E50 / Mid-Level Blends** | AFDC `e85_blender_pump=true` + `e85_other_ethanol_blends` (`E20-E25`, `E30-E35`, `E40-Plus`) | E50 is not a top-level AFDC code; tracked via blender metadata |
| **Biodiesel (B20+)** | AFDC `fuel_type=BD` | Includes `bd_blends` level |
| **Renewable Diesel (R20+)** | AFDC `fuel_type=RD` | Includes `rd_blends` level |

### Schema Extensibility (Post-MVP)
- Gaseous fuels (`CNG`, `LPG`, `LNG`, `HY`) and optional electric charging (`ELEC`) must fit cleanly in the normalized station/fuel-offer schema without breaking migrations (e.g., per-fuel metadata enum/JSON column for CNG PSI/fill-type/vehicle class, hydrogen pressure, EV connectors).

### MVP Platform Target
- **MVP:** iOS & iPadOS (`SwiftUI`, `xcodegen`) — adaptive draggable `.sheet` detents on iPhone, floating inspector/sidebar on iPadOS, SF Symbols, system Light/Dark mode synced to the map style, one-tap navigation handoff (Apple Maps, Google Maps, Waze).
- **Post-MVP:** Android (`Jetpack Compose` + Material 3) reusing the same Rust core and UniFFI-generated Kotlin bindings.

---

## 2. Two-Layer Architecture

```text
┌─────────────────────────────────────────────────────────────────────────┐
│  Native UI Shells (thin, platform-idiomatic, zero business logic)       │
│  • iOS / iPadOS (MVP): SwiftUI + MapLibreKit SwiftPM                    │
│  • Android (Post-MVP): Jetpack Compose + Material 3 + maplibre-android  │
└────────────────────────────────────┬────────────────────────────────────┘
                                     │  UniFFI (Swift 6 Sendable / Kotlin)
                                     │  + minimal C/JNI GPU surface shim
┌────────────────────────────────────▼────────────────────────────────────┐
│  Layer B: FuelMap Rust Workspace (/Users/claw/fuelmap)                  │
│  • crates/fuelmap-core   — domain model, SQLite + rstar, filters, sync, │
│                            corridor search, E-blend calculator, styles  │
│  • crates/fuelmap-ingest — build-time / CI CLI (AFDC + OSM -> SQLite)   │
│  • crates/fuelmap-ffi    — UniFFI exports (FuelMapCore.xcframework)     │
├─────────────────────────────────────────────────────────────────────────┤
│  Layer A: Reusable MapLibreKit SDK (~/maplibre-rs-experimental)         │
│  • Upgraded maplibre-ffi (UniFFI + camera/gestures + async GeoJSON)     │
│  • Zero-copy GPU surface shim (MTLTexture / CAMetalLayer, ANativeWindow)│
│  • apple/MapLibreKit SwiftPM package + MapLibreRs.xcframework           │
└─────────────────────────────────────────────────────────────────────────┘
```

### Layer A — Reusable `MapLibreKit` FFI Framework (in `~/maplibre-rs-experimental`)
- Upgrade `maplibre-ffi` into a unified, cross-platform mobile map SDK **without breaking `apple/visionos`** (which `Simulate/flightdeck` currently compiles directly).
- **UniFFI** exports idiomatic Swift 6 (`Sendable`, `async`) and Kotlin (`suspend`, data classes) APIs:
  - `MapController` lifecycle, viewport resize, pixel ratio, `set_available_memory(bytes)`.
  - Camera & gesture physics in Rust: pan, anchored pinch-zoom, rotate, pitch, fling inertia, `fly_to`, `jump_to`, `fit_bounds`, `screen_to_lat_lon`.
  - Built-in off-thread async GeoJSON pipeline: `set_geojson_source(id, data)` prepares/diffs on a worker thread and swaps atomically on the next frame (eliminating per-app `OpaquePointer` boxing and lock boilerplate).
  - Queries: `query_rendered_features(point_or_box, options)` and symbol hit-testing for pin/cluster taps.
  - Runtime styling: `set_style_json`, `set_filter`, `set_paint_property`, `set_layout_property`, `set_feature_state`, `add_image_rgba8`.
  - Battery-aware frame pacing: `needs_redraw()` and `has_ready_work()` so `MTKView` / `CADisplayLink` / Android `Choreographer` sleep cleanly when idle.
- **Zero-copy GPU surface shim:** Minimal C/JNI hook hidden inside `MapLibreKit` / `maplibre-android`:
  - **Apple:** Zero-copy `MTLTexture` + shared `MTLCommandQueue` (proven in `Simulate/flightdeck`) or direct `CAMetalLayer` `wgpu::Surface`.
  - **Android:** Direct `ANativeWindow` (`SurfaceView`) → `wgpu::Surface` (Vulkan / GLES).
  - Interactive mobile views must **never** rely on CPU RGBA8 pixel readback.
- **Thin platform wrappers:**
  - `apple/MapLibreKit`: SwiftPM package wrapping `MapLibreRs.xcframework` with a resize-safe SwiftUI `MapLibreView` (`MTKView`/`CAMetalLayer` host + gesture forwarding + idle pacing).
  - `android/` (post-MVP): AAR + Jetpack Compose `MapLibreView` mirroring the same `MapController` API.

### Layer B — FuelMap Workspace (`/Users/claw/fuelmap`)
- **`crates/fuelmap-core`:**
  - Normalized station & fuel-offer domain model (MVP liquid fuels + extensible gaseous/EV variants).
  - Local SQLite (`rusqlite`) reader/writer with `rstar` spatial index for fast offline viewport, radius, and nearest-station queries.
  - Multi-fuel and attribute filtering (fuel types, public-only, available/open-24h, blender/blend-level filters).
  - Route corridor search (polyline buffering via `geo` + `rstar`).
  - Ethanol blend/mix calculator (tank size, current fill & E%, pump E%, target E% → exact E85 + pump-gas gallons).
  - Favorites and local per-station user notes (e.g., tested seasonal E%).
  - MapLibre Style JSON builder for OpenFreeMap Light/Dark themes and `pmtiles://` sources, plus bundled fuel pin sprite descriptors and clustering layers.
- **`crates/fuelmap-ingest`:**
  - Standalone Rust CLI run at build time and in scheduled GitHub Actions.
  - Fetches AFDC stations using `NREL_API_KEY` from the environment; optionally fetches & deduplicates OSM `fuel:e15=yes` nodes/ways.
  - Validates schema and minimum station-count thresholds before publishing to prevent empty/corrupt snapshots.
  - Emits a compact pre-indexed snapshot (`stations.sqlite.zst` ~1–3 MB, optional uncompressed `stations.sqlite`) and `manifest.json`:
    ```json
    {
      "schema_version": 1,
      "generated_at": "2026-12-20T06:00:00Z",
      "sha256": "<hex>",
      "byte_size": 1234567,
      "counts": { "E85": 4760, "E15": 0, "BD": 2005, "RD": 1240 },
      "data_url": "stations.sqlite.zst"
    }
    ```
- **`crates/fuelmap-ffi`:**
  - UniFFI exports over `fuelmap-core` compiled into `FuelMapCore.xcframework` (`aarch64-apple-ios`, `aarch64-apple-ios-sim`, `aarch64-apple-darwin`) and later Android `.so`/AAR.
- **`apple/`:**
  - `xcodegen` project spec (`project.yml`), local SwiftPM `FuelMapKit` wrapping `FuelMapCore.xcframework`, and the SwiftUI iOS/iPadOS app consuming both `MapLibreKit` and `FuelMapKit`.
- **`android/` (Post-MVP):**
  - Jetpack Compose + Material 3 app consuming `maplibre-android` and UniFFI-generated Kotlin bindings.

---

## 3. Serverless Data Pipeline & GitHub Pages Redistribution

- **Zero user API key:** Users never enter or manage an API key. `NREL_API_KEY` is stored exclusively in GitHub Actions repository secrets (or a developer's local environment for manual build-time runs). It is **never** committed, logged, echoed, or embedded in mobile binaries.
- **GitHub Actions Scheduled Workflow:**
  - Triggered on a daily/weekly `schedule` plus manual `workflow_dispatch`.
  - Runs `fuelmap-ingest` with `NREL_API_KEY: ${{ secrets.NREL_API_KEY }}`.
  - Enforces sanity checks (schema version, non-empty per-fuel counts, valid SHA-256).
  - Deploys `manifest.json` + `stations.sqlite.zst` as static files via GitHub Pages (`actions/deploy-pages`).
- **Private Repository & GitHub Pages Access Note:**
  - On GitHub, enabling Pages on a **private** repository requires **GitHub Pro, Team, or Enterprise**, and Pages sites are accessible according to repository visibility/plan (unauthenticated mobile clients need public read access to fetch `manifest.json` and snapshots).
  - **Alternatives if keeping source private on GitHub Free or wanting public static CDN:**
    1. Push only the generated static artifacts (`manifest.json` + `stations.sqlite.zst`) from CI to a dedicated tiny public data repo (e.g., `luofang34/fuelmap-data`) served via GitHub Pages, or
    2. Upload the same artifacts to Cloudflare Pages / R2 (free tier, global CDN, custom domain, `ETag` support).
- **Offline-First Client Sync:**
  - Bundle a build-time snapshot inside the app so first launch works 100% offline.
  - On refresh, `fuelmap-core` sends a conditional request (`If-None-Match` / `ETag`) for `manifest.json`.
  - If newer, download `stations.sqlite.zst` to a temp path, decompress, verify SHA-256 against `manifest.json`, validate SQLite integrity, and atomically swap the active database (retaining the previous snapshot on any failure).

---

## 4. Basemap & PMTiles Strategy

- **Default Online Basemap:** [OpenFreeMap](https://openfreemap.org/) (`tiles.openfreemap.org`, OpenMapTiles schema) with persistent on-disk HTTP caching (`cache_dir`) and bundled Noto Sans PBF glyphs.
- **Theme Parity:** `fuelmap-core` builds matching Light and Dark MapLibre Style JSON documents synced automatically with OS appearance.
- **First-Class `pmtiles://` Support:**
  - The style builder accepts either the OpenFreeMap source or a `pmtiles://` URI (local bundle path, downloaded file path, or remote archive URL).
  - Supports an optional bundled low-zoom `world_basemap.pmtiles` fallback for offline overview rendering and future regional offline `.pmtiles` packs without changing app or layer code.

---

## 5. Engineering Invariants & Code Quality Rules

Aligned with `maplibre-rs-experimental` and `Simulate`:
- **Rust Edition:** `2024`.
- **Docs:** `#![deny(missing_docs)]` on all public crate APIs.
- **Workspace Lints:** Deny `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `indexing_slicing`, `await_holding_lock`, and `unsafe_code`.
  - Any unavoidable `unsafe` (strictly inside minimal FFI/GPU surface shims) requires `#[expect(unsafe_code, reason = "...")]`.
  - No bare `#[allow(...)]` outside test modules.
- **File & Module Structure:**
  - Max `500` lines per `.rs` file (`lib.rs <= 100` lines, starting with a `//!` crate doc comment).
  - Max `80` lines per function.
  - Never create `mod.rs`, `utils.rs`, `helpers.rs`, or `common.rs`; use `name.rs` + `name/` directory layout.
- **Security Hygiene:**
  - Never print, echo, log, or commit `NREL_API_KEY` or any token/credential.
  - Redact secrets in `Debug` impls and error messages.

---

## 6. Phased Roadmap

1. **Phase 0 — Foundation (Current):** Design doc (`AGENTS.md`), AGPLv3 `LICENSE`, `.gitignore`, and private GitHub repository (`luofang34/fuelmap`).
2. **Phase 1 — Reusable `MapLibreKit` SDK (`~/maplibre-rs-experimental`):** UniFFI-backed `maplibre-ffi` upgrades (camera/gestures, async GeoJSON, queries, idle frame pacing) + zero-copy Metal surface shim + `apple/MapLibreKit` SwiftPM package + headless/macOS smoke verification.
3. **Phase 2 — Fuel Data Core & Serverless Pipeline:** `crates/fuelmap-core` (schema, SQLite + `rstar`, filters, blend calculator, Light/Dark OpenFreeMap + `pmtiles://` style builder), `crates/fuelmap-ingest` (AFDC + optional OSM E15), and GitHub Actions workflow deploying `manifest.json` + `stations.sqlite.zst` with `NREL_API_KEY`.
4. **Phase 3 — iOS & iPadOS MVP:** `crates/fuelmap-ffi` (UniFFI → `FuelMapCore.xcframework`) and SwiftUI app (`apple/`) with clustering, fuel filter chips, station detail sheet, navigation handoff, ethanol blend calculator, favorites/notes, and offline atomic sync.
5. **Phase 4 — Android & Expansion:** Direct `ANativeWindow` surface in `maplibre-android`, UniFFI Kotlin bindings, Jetpack Compose + Material 3 shell, gaseous fuels (`CNG`, `LPG`, `LNG`, `HY`), route corridor search, and downloadable regional `.pmtiles` packs.
