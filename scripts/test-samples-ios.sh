#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${1:?Pass the UDID of a bootable iOS simulator}"
bash scripts/build-ios.sh
xcrun simctl bootstatus "$1" -b
stamp=$(date +%Y%m%d-%H%M%S)
# Native control tests use @testable access to the UIKit renderers.
xcodebuild -project ios/Gallery.xcodeproj -scheme Gallery -configuration Debug ENABLE_TESTABILITY=YES \
  -destination "id=$1" -derivedDataPath build/ios/Gallery -parallel-testing-enabled NO \
  -only-testing:GalleryTests/CanvasPathTests/testFilledAndStrokedCurves \
  -only-testing:GalleryTests/MapControlTests \
  -resultBundlePath "build/Controls-${stamp}.xcresult" test
for scheme in Gallery FallingBlocks FieldCatch; do
  xcodebuild -project "ios/$scheme.xcodeproj" -scheme "$scheme" -configuration Release \
    -destination "id=$1" -derivedDataPath "build/ios/$scheme" -parallel-testing-enabled NO \
    -resultBundlePath "build/${scheme}-${stamp}.xcresult" test
done
