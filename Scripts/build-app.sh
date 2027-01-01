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

# Sign with a stable local identity when available so macOS TCC permissions
# (Accessibility / Post Event / Input Monitoring) survive rebuilds.
# Falls back to ad-hoc signing with a fixed identifier requirement when none exists.
SIGN_ID="${NEARKEY_CODESIGN_ID:-}"
if [ -z "$SIGN_ID" ] && [ "${GITHUB_ACTIONS:-}" != "true" ]; then
  SIGN_ID="$(security find-identity -v -p codesigning 2>/dev/null | awk '/[0-9A-F]{40}/ { for (i=1;i<=NF;i++) if ($i ~ /^[0-9A-F]{40}$/) { print $i; exit } }' || true)"
fi
if [ -n "$SIGN_ID" ]; then
  codesign --force --deep --sign "$SIGN_ID" "$APP"
  echo "Signed with identity $SIGN_ID"
else
  codesign --force --deep --sign - -r='designated => identifier "com.steve.nearkey"' "$APP"
  echo "Signed ad-hoc (identifier requirement)"
fi

echo "Built $APP"
echo "Run: open \"$APP\""
