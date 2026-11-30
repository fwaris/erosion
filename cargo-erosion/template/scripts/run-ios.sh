#!/bin/bash
set -euo pipefail
usage() { echo 'Usage: bash scripts/run-ios.sh [SIMULATOR_UDID | --device DEVICE_UDID]' >&2; exit 2; }
cd "$(dirname "$0")/.."
framework=$(cargo run --quiet --locked --example erosion-root)
mkdir -p ios/generated
ln -sfn "$framework" ios/generated/framework
bash "$framework/scripts/build-native-ios.sh" '@PACKAGE@' ios/generated/App.xcframework
(cd ios && xcodegen generate)
args=(-project ios/App.xcodeproj -scheme App -configuration Debug -derivedDataPath build/ios)
if [[ "${1:-}" == --device ]]; then
  [[ $# == 2 && -n "$2" ]] || usage
  device=$2
  : "${DEVELOPMENT_TEAM:?Set DEVELOPMENT_TEAM to your Apple development team ID}"
  xcodebuild "${args[@]}" -destination "id=$device" -allowProvisioningUpdates "DEVELOPMENT_TEAM=$DEVELOPMENT_TEAM" build
  xcrun devicectl device install app --device "$device" "build/ios/Build/Products/Debug-iphoneos/App.app"
  xcrun devicectl device process launch --terminate-existing --device "$device" "@ID@"
else
  [[ $# -le 1 ]] || usage
  device=${1:-booted}
  if [[ "$device" == booted ]]; then
    device=$(xcrun simctl getenv booted SIMULATOR_UDID) || { echo "Boot an iPhone simulator or pass its UDID (xcrun simctl list devices available)." >&2; exit 1; }
  fi
  xcrun simctl bootstatus "$device" -b
  xcodebuild "${args[@]}" -destination "id=$device" build
  xcrun simctl install "$device" "build/ios/Build/Products/Debug-iphonesimulator/App.app"
  xcrun simctl launch --terminate-running-process "$device" "@ID@"
fi
