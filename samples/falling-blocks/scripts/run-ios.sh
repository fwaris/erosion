#!/bin/bash
set -euo pipefail
exec bash "$(dirname "$0")/../../../scripts/run-ios.sh" falling-blocks "$@"
