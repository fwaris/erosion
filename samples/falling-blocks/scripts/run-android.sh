#!/bin/bash
set -euo pipefail
exec bash "$(dirname "$0")/../../../scripts/run-android.sh" falling-blocks "$@"
