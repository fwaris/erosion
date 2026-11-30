#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
for sample in gallery falling-blocks field-catch; do
  bash scripts/run-android.sh "$sample" --build-only
done
