#!/usr/bin/env bash
# Build NearKey and assemble a double-clickable .app bundle in ./build/.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

swift build -c release --product NearKey
BIN_DIR="$(swift build -c release --show-bin-path)"

APP="$ROOT/build/NearKey.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN_DIR/NearKey" "$APP/Contents/MacOS/NearKey"
cp "$ROOT/Resources/Info.plist" "$APP/Contents/Info.plist"

# Local ad-hoc signature: enough for a developer build, not notarized.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

echo "Built $APP"
echo "Run: open \"$APP\""
