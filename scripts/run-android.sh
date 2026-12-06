#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
usage() { echo 'Usage: bash scripts/run-android.sh gallery|falling-blocks|field-catch [--serial SERIAL | --build-only]' >&2; exit 2; }
[[ $# -gt 0 ]] || usage
sample=$1
shift
case "$sample" in
  gallery) id=study.samples.gallery ;;
  falling-blocks) id=study.samples.blocks ;;
  field-catch) id=com.erosion.fieldcatch ;;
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
bash scripts/build-native-android.sh "sample-$sample" "$PWD/samples/$sample/build/android/jni"
case $variant in debug) task=assembleDebug ;; release) task=assembleRelease ;; esac
bash framework/android/gradlew -p "samples/$sample/android" ":app:$task"
apk="samples/$sample/android/app/build/outputs/apk/$variant/app-$variant.apk"
if [[ $variant == release ]]; then echo "$PWD/$apk"; exit 0; fi
"$adb" install -r "$apk"
activity=dev.erosion.host.ErosionActivity
if [[ $sample == field-catch ]]; then
  activity=com.erosion.fieldcatch.FieldCatchActivity
  if /usr/bin/plutil -extract localEndpoint raw -o /dev/null samples/field-catch/android/app/build/generated/fieldCatchBroker/field-catch.json; then
    "$adb" reverse tcp:8787 tcp:8787
  fi
fi
"$adb" shell am start -W -n "$id/$activity"
