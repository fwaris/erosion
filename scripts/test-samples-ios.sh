#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${1:?Pass the UDID of a bootable iOS simulator}"
bash scripts/build-ios.sh
xcrun simctl bootstatus "$1" -b
stamp=$(date +%Y%m%d-%H%M%S)
# Native control tests use @testable access to the UIKit renderers.
xcodebuild -project samples/gallery/ios/Gallery.xcodeproj -scheme Gallery -configuration Debug ENABLE_TESTABILITY=YES \
  -destination "id=$1" -derivedDataPath samples/gallery/build/ios -parallel-testing-enabled NO \
  -only-testing:GalleryTests/CanvasPathTests/testFilledAndStrokedCurves \
  -only-testing:GalleryTests/MapControlTests \
  -resultBundlePath "samples/gallery/build/Controls-${stamp}.xcresult" test
for sample in gallery falling-blocks field-catch; do
  case "$sample" in
    gallery) scheme=Gallery ;;
    falling-blocks) scheme=FallingBlocks ;;
    field-catch) scheme=FieldCatch ;;
  esac
  xcodebuild -project "samples/$sample/ios/$scheme.xcodeproj" -scheme "$scheme" -configuration Release \
    -destination "id=$1" -derivedDataPath "samples/$sample/build/ios" -parallel-testing-enabled NO \
    -resultBundlePath "samples/$sample/build/${scheme}-${stamp}.xcresult" test
done
