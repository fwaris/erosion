#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
usage() { echo 'Usage: bash scripts/run-android.sh gallery|falling-blocks|field-catch [--serial SERIAL | --build-only]' >&2; exit 2; }
[[ $# -gt 0 ]] || usage
sample=$1
shift
case "$sample" in
  gallery) module=gallery; id=study.samples.gallery ;;
  falling-blocks) module=fallingBlocks; id=study.samples.blocks ;;
  field-catch) module=fieldCatch; id=com.erosion.fieldcatch ;;
  *) usage ;;
esac
source scripts/android-env.sh
variant=debug
case "$#:${1:-}" in
  0:) ;;
  1:--build-only) variant=release ;;
  2:--serial) [[ -n $2 ]] || usage; export ANDROID_SERIAL="$2" ;;
  *) usage ;;
esac
if [[ $variant == debug ]]; then "$adb" get-state; fi
bash scripts/build-native-android.sh "sample-$sample" "$PWD/build/android/jni/$sample"
case $variant in debug) task=assembleDebug ;; release) task=assembleRelease ;; esac
bash android/mobile/gradlew -p android/mobile "-PerosionModule=$module" ":$module:$task"
apk="android/mobile/$module/build/outputs/apk/$variant/$module-$variant.apk"
if [[ $variant == release ]]; then echo "$apk"; exit 0; fi
"$adb" install -r "$apk"
activity=dev.erosion.host.ErosionActivity
if [[ $sample == field-catch ]]; then
  activity=com.erosion.fieldcatch.FieldCatchActivity
  if /usr/bin/plutil -extract localEndpoint raw -o /dev/null android/mobile/fieldCatch/build/generated/fieldCatchBroker/field-catch.json; then
    "$adb" reverse tcp:8787 tcp:8787
  fi
fi
"$adb" shell am start -W -n "$id/$activity"
