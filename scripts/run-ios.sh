#!/bin/bash
set -euo pipefail
usage() { echo "Usage: bash scripts/run-ios.sh {gallery|falling-blocks|field-catch} [SIMULATOR_UDID | --device DEVICE_UDID]" >&2; exit 2; }
case "${1:-}" in
  gallery) scheme=Gallery; bundle=study.samples.gallery ;;
  falling-blocks) scheme=FallingBlocks; bundle=study.samples.fallingblocks ;;
  field-catch) scheme=FieldCatch; bundle=com.erosion.fieldcatch ;;
  *) usage ;;
esac
sample=$1
shift
cd "$(dirname "$0")/.."
args=(-project "samples/$sample/ios/$scheme.xcodeproj" -scheme "$scheme" -configuration Debug -derivedDataPath "samples/$sample/build/ios"
      "FIELD_CATCH_BROKER=${FIELD_CATCH_BROKER:-}")
if [[ -n "${FIELD_CATCH_DEVICE_BROKER:-}" ]]; then args+=("FIELD_CATCH_DEVICE_BROKER=$FIELD_CATCH_DEVICE_BROKER"); fi
if [[ "${1:-}" == --device ]]; then
  [[ $# == 2 && -n "$2" ]] || usage
  device=$2
  : "${DEVELOPMENT_TEAM:?Set DEVELOPMENT_TEAM to your Apple development team ID}"
  bash scripts/prepare-ios.sh "$scheme"
  xcodebuild "${args[@]}" -destination "id=$device" -allowProvisioningUpdates "DEVELOPMENT_TEAM=$DEVELOPMENT_TEAM" build
  xcrun devicectl device install app --device "$device" "samples/$sample/build/ios/Build/Products/Debug-iphoneos/$scheme.app"
  xcrun devicectl device process launch --terminate-existing --device "$device" "$bundle"
else
  [[ $# -le 1 ]] || usage
  device=${1:-booted}
  if [[ "$device" == booted ]]; then
    device=$(xcrun simctl getenv booted SIMULATOR_UDID) || { echo "Boot an iPhone simulator or pass its UDID (xcrun simctl list devices available)." >&2; exit 1; }
  fi
  xcrun simctl bootstatus "$device" -b
  bash scripts/prepare-ios.sh "$scheme"
  xcodebuild "${args[@]}" -destination "id=$device" build
  xcrun simctl install "$device" "samples/$sample/build/ios/Build/Products/Debug-iphonesimulator/$scheme.app"
  xcrun simctl launch --terminate-running-process "$device" "$bundle"
fi
