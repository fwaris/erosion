#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
for sample in gallery falling-blocks field-catch; do
  case "$sample" in
    gallery) app=Gallery ;;
    falling-blocks) app=FallingBlocks ;;
    field-catch) app=FieldCatch ;;
  esac
  bash scripts/prepare-ios.sh "$app"
  xcodebuild -project "samples/$sample/ios/$app.xcodeproj" -scheme "$app" -configuration Release \
    -destination 'generic/platform=iOS Simulator' -derivedDataPath "samples/$sample/build/ios" ARCHS=arm64 "FIELD_CATCH_BROKER=${FIELD_CATCH_BROKER:-}" build
done
