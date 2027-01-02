#!/usr/bin/env bash
# Builds Rust Android .so libraries (`arm64-v8a`), regenerates UniFFI Kotlin bindings,
# and builds the FuelMap Jetpack Compose debug APK.
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
maplibre_root="${MAPLIBRE_RS_DIR:-$HOME/maplibre-rs-experimental}"
fm_kotlin_out="$repo_root/android/fuelmap-kit/src/main/kotlin"
fm_jni_out="$repo_root/android/fuelmap-kit/src/main/jniLibs"
ml_kotlin_out="$maplibre_root/android/maplibre-kit/src/main/kotlin"
ml_jni_out="$maplibre_root/android/maplibre-kit/src/main/jniLibs"

mkdir -p "$fm_kotlin_out" "$fm_jni_out" "$ml_kotlin_out" "$ml_jni_out"

echo "==> Building host fuelmap-ffi & maplibre-mobile for uniffi-bindgen"
cargo build --manifest-path "$repo_root/Cargo.toml" -p fuelmap-ffi --release
cargo build --manifest-path "$maplibre_root/Cargo.toml" -p maplibre-mobile --release

echo "==> Generating Kotlin UniFFI bindings"
cargo run --manifest-path "$repo_root/Cargo.toml" -p fuelmap-ffi --features bindgen-cli --bin uniffi-bindgen -- \
  generate --library "$repo_root/target/release/libfuelmap_ffi.dylib" --language kotlin --out-dir "$fm_kotlin_out"
cargo run --manifest-path "$maplibre_root/Cargo.toml" -p maplibre-mobile --features bindgen-cli --bin uniffi-bindgen -- \
  generate --library "$maplibre_root/target/release/libmaplibre_mobile.dylib" --language kotlin --out-dir "$ml_kotlin_out"

echo "==> Building arm64-v8a .so libraries via cargo-ndk"
cargo ndk -t arm64-v8a -o "$fm_jni_out" build --manifest-path "$repo_root/Cargo.toml" -p fuelmap-ffi --release
cargo ndk -t arm64-v8a -o "$ml_jni_out" build --manifest-path "$maplibre_root/Cargo.toml" -p maplibre-mobile --release

echo "==> Building Android debug APK"
(cd "$repo_root/android" && ./gradlew :app:assembleDebug)
echo "==> Done: $repo_root/android/app/build/outputs/apk/debug/app-debug.apk"
