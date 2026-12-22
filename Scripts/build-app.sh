#!/usr/bin/env bash
# Build NearKey (Rust + objc2/AppKit) and assemble a double-clickable .app bundle in ./build/.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

CARGO="${CARGO:-$(command -v cargo || echo "$HOME/.cargo/bin/cargo")}"
"$CARGO" build --release --offline -p nearkey-app

BIN="$ROOT/target/release/NearKey"
APP="$ROOT/build/NearKey.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/NearKey"
cp "$ROOT/Resources/Info.plist" "$APP/Contents/Info.plist"

# Local ad-hoc signature: enough for a developer build, not notarized.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

echo "Built $APP"
echo "Run: open \"$APP\""
