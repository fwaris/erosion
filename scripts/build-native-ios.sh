#!/bin/bash
set -euo pipefail
package=$1
destination=$2
framework=$(cd "$(dirname "$0")/.." && pwd)
cargo run --quiet --locked --manifest-path "$framework/build-tool/Cargo.toml" --target-dir target/erosion-tools -- "$package" ios "${destination%.xcframework}-plugins"
archive=lib$(echo "$package" | tr '-' '_').a
for triple in aarch64-apple-ios aarch64-apple-ios-sim; do
  cargo build --locked --release --target "$triple" --target-dir target -p "$package"
done
mkdir -p "$(dirname "$destination")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
xcodebuild -create-xcframework -library "target/aarch64-apple-ios/release/$archive" \
  -library "target/aarch64-apple-ios-sim/release/$archive" -output "$tmp/App.xcframework"
ditto "$tmp/App.xcframework" "$destination"
