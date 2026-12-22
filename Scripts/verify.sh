#!/usr/bin/env bash
# Reproduce the verification record in docs/verification.md.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
swift test
swift build
./Scripts/build-app.sh
./build/NearKey.app/Contents/MacOS/NearKey --version
