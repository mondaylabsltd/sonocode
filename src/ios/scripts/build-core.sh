#!/bin/sh
# Builds the Rust core for iOS: SonoCoreKit/Artifacts/SonoFFI.xcframework (device + simulator,
# arm64) and the generated Swift bindings in SonoCoreKit/Sources/SonoCore/.
# Run it after every change under src/app or src/rust; Xcode never rebuilds the Rust.
#   SONO_IOS_SIM_ONLY=1 scripts/build-core.sh   # simulator slice only (faster)
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
SRC="$(cd "$HERE/../.." && pwd)"
APP="$SRC/app"
KIT="$SRC/ios/SonoCoreKit"
export IPHONEOS_DEPLOYMENT_TARGET=17.0

cd "$APP"
rustup target add aarch64-apple-ios aarch64-apple-ios-sim >/dev/null 2>&1 || true

# host library: the binding generator reads the interface from it
cargo build --release -p sono-ffi
cargo run --release -q -p sono-bindgen --bin uniffi-bindgen -- generate \
  --library target/release/libsono_ffi.dylib --language swift --out-dir target/bindings/swift

SIM_ONLY="${SONO_IOS_SIM_ONLY:-0}"
if [ "$SIM_ONLY" != 1 ]; then
  cargo build --release -p sono-ffi --target aarch64-apple-ios
fi
cargo build --release -p sono-ffi --target aarch64-apple-ios-sim

HDRS="target/xcframework-headers"
rm -rf "$HDRS" "$KIT/Artifacts/SonoFFI.xcframework"
ARGS=""
for SLICE in ios ios-sim; do
  mkdir -p "$HDRS/$SLICE"
  cp target/bindings/swift/sono_ffiFFI.h "$HDRS/$SLICE/"
  cp target/bindings/swift/sono_ffiFFI.modulemap "$HDRS/$SLICE/module.modulemap"
done
if [ "$SIM_ONLY" != 1 ]; then
  ARGS="-library target/aarch64-apple-ios/release/libsono_ffi.a -headers $HDRS/ios"
fi
mkdir -p "$KIT/Artifacts" "$KIT/Sources/SonoCore"
# shellcheck disable=SC2086
xcodebuild -create-xcframework $ARGS \
  -library target/aarch64-apple-ios-sim/release/libsono_ffi.a -headers "$HDRS/ios-sim" \
  -output "$KIT/Artifacts/SonoFFI.xcframework" >/dev/null
cp target/bindings/swift/sono_ffi.swift "$KIT/Sources/SonoCore/sono_ffi.swift"
echo "SonoFFI.xcframework and sono_ffi.swift updated"
