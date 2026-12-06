#!/bin/bash
set -euo pipefail
package=$1
out=$2
framework=$(cd "$(dirname "$0")/.." && pwd)
source "$framework/scripts/android-env.sh"
toolchain="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/darwin-x86_64/bin"
[[ -x "$toolchain/clang" ]] || { echo "Missing macOS NDK clang at $toolchain/clang" >&2; exit 1; }

cargo run --quiet --locked --manifest-path "$framework/build-tool/Cargo.toml" --target-dir target/erosion-tools -- "$package" android "$out/plugins"
mkdir -p "$out/classes" "$out/headers"
"$JAVA_HOME/bin/javac" --release 8 -h "$out/headers" -d "$out/classes" "$framework/framework/android/src/dev/erosion/host/ErosionBridge.java"
archive="lib${package//-/_}.a"
for abi in arm64-v8a x86_64; do
  case $abi in
    arm64-v8a) triple=aarch64-linux-android ;;
    x86_64) triple=x86_64-linux-android ;;
  esac
  cargo build --locked --release --target "$triple" --target-dir target -p "$package"
  mkdir -p "$out/lib/$abi"
  "$toolchain/clang" "--target=${triple}28" -shared -O2 -Wl,-z,max-page-size=16384 \
    -Wl,--exclude-libs,ALL -Wl,--strip-all "-I$framework/native-host" "-I$out/headers" \
    "$framework/framework/android/bridge.c" "target/$triple/release/$archive" -ldl -lm -llog -o "$out/lib/$abi/liberosion.so"
done
