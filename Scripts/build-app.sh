#!/usr/bin/env bash
# Build NearKey (Rust + objc2/AppKit) and assemble a double-clickable .app bundle in ./build/.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

CARGO="${CARGO:-$(command -v cargo || echo "$HOME/.cargo/bin/cargo")}"
CARGO_ARGS=(build --release -p nearkey-app)
if [ "${NEARKEY_ONLINE:-0}" != "1" ]; then
  CARGO_ARGS+=(--offline)
fi
if [ -n "${NEARKEY_TARGET:-}" ]; then
  CARGO_ARGS+=(--target "$NEARKEY_TARGET")
  BIN="$ROOT/target/$NEARKEY_TARGET/release/NearKey"
else
  BIN="$ROOT/target/release/NearKey"
fi
"$CARGO" "${CARGO_ARGS[@]}"
APP="$ROOT/build/NearKey.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/NearKey"
cp "$ROOT/Resources/Info.plist" "$APP/Contents/Info.plist"
cp "$ROOT/Resources/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
if [ -f "$ROOT/Resources/Assets.car" ]; then
  cp "$ROOT/Resources/Assets.car" "$APP/Contents/Resources/Assets.car"
fi
if [ -d "$ROOT/Resources/icons" ]; then
  cp -R "$ROOT/Resources/icons" "$APP/Contents/Resources/icons"
fi

# Local ad-hoc signature: enough for a developer build, not notarized.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

echo "Built $APP"
echo "Run: open \"$APP\""
