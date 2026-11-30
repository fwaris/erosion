#!/bin/bash
set -euo pipefail

# The Swift package ships the framework and publishes its dSYMs separately.
binary=${1:?WebRTC device binary required}
destination=${2:?dSYM output folder required}
version=158.0.0
asset=WebRTC-M158-dSYM.zip
digest=ffc0c27ad6362a12583e54c572084d12dfe960614dd545cc82f4d6ae9eb5276b
cache="$HOME/Library/Caches/Erosion/WebRTC/$version"
mkdir -p "$cache" "$destination"
scratch=$(mktemp -d "$cache/stage.XXXXXX")
trap 'rm -rf "$scratch"' EXIT

verify_zip() {
    printf '%s  %s\n' "$digest" "$1" | shasum -a 256 --check --status
}
if [[ ! -f "$cache/$asset" ]] || ! verify_zip "$cache/$asset"; then
    curl --fail --location --silent --show-error --retry 3 \
        "https://github.com/stasel/WebRTC/releases/download/$version/$asset" -o "$scratch/$asset"
    verify_zip "$scratch/$asset"
    mv "$scratch/$asset" "$cache/$asset"
fi

unzip -q "$cache/$asset" 'WebRTC-ios-arm64.dSYM/*' -d "$scratch"
symbols="$scratch/WebRTC-ios-arm64.dSYM"
uuid() { xcrun dwarfdump --uuid "$1" | awk '$3 == "(arm64)" {print $2}'; }
expected=$(uuid "$binary")
if [[ -z "$expected" || "$(uuid "$symbols/Contents/Resources/DWARF/WebRTC")" != "$expected" ]]; then
    echo "error: WebRTC device symbols do not match the embedded framework" >&2
    exit 1
fi
ditto "$symbols" "$destination/WebRTC.framework.dSYM"
echo "Included WebRTC symbols for $expected"
