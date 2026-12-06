#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
usage() { echo 'Usage: bash scripts/run-android.sh [--serial SERIAL | --build-only]' >&2; exit 2; }
build_only=false
case "$#:${1:-}" in
  0:) ;;
  1:--build-only) build_only=true ;;
  2:--serial) [[ -n $2 ]] || usage; export ANDROID_SERIAL="$2" ;;
  *) usage ;;
esac
framework=$(cargo run --quiet --locked --example erosion-root)
source "$framework/scripts/android-env.sh"
if [[ $build_only == false ]]; then "$adb" get-state; fi
bash "$framework/scripts/build-native-android.sh" '@PACKAGE@' "$PWD/build/android/jni"
bash "$framework/framework/android/gradlew" -p "$PWD/android" "-PerosionRoot=$framework" :app:assembleDebug
apk="android/app/build/outputs/apk/debug/app-debug.apk"
if [[ $build_only == true ]]; then echo "$apk"; exit 0; fi
"$adb" install -r "$apk"
"$adb" shell am start -W -n '@ID@/dev.erosion.host.ErosionActivity'
