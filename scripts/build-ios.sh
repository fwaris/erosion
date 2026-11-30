#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
for app in Gallery FallingBlocks FieldCatch; do
  bash scripts/prepare-ios.sh "$app"
  xcodebuild -project "ios/$app.xcodeproj" -scheme "$app" -configuration Release \
    -destination 'generic/platform=iOS Simulator' -derivedDataPath "build/ios/$app" ARCHS=arm64 "FIELD_CATCH_BROKER=${FIELD_CATCH_BROKER:-}" build
done
