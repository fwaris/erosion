#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
case "$1" in
  Gallery) sample=gallery ;;
  FallingBlocks) sample=falling-blocks ;;
  FieldCatch) sample=field-catch ;;
  *) echo "Unknown scheme: $1" >&2; exit 2 ;;
esac
scheme=$1
bash scripts/build-native-ios.sh "sample-$sample" "samples/$sample/ios/generated/$scheme.xcframework"
(cd "samples/$sample/ios" && xcodegen generate)
