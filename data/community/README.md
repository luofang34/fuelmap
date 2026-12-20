# Community Station Overlays

Verified community additions and corrections live here as one JSON file per station so PRs never merge-conflict:

- `additions/<uuid>.json` — new stations missing from DOE/NLR AFDC (e.g., standalone E15 / Unleaded 88 or newly opened E85/RD pumps).
- `overrides/<afdc_id>.json` — edits applied on top of an existing AFDC station (e.g., blender pump confirmation, tested seasonal E%, corrected hours or status).

Do not commit user photos or EXIF metadata into this repository. Optional pump photos submitted through `fuelmap-submit` are stripped of metadata client-side, stored in short-lived object storage for PR review, and deleted on merge/close.

Validate locally:

```bash
cargo run -p fuelmap-ingest -- validate-community --community-dir data/community
```
