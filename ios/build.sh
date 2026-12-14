#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
case "${1:-build}" in
  build|run|ipa|prepare) ;;
  *) echo 'Usage: bash ios/build.sh [build|run|ipa|prepare]' >&2; exit 2 ;;
esac
if [[ ! -x node_modules/.bin/vue-tsc ]]; then npm ci --no-audit --no-fund; fi
node_modules/.bin/vue-tsc --noEmit
node ios/web.mjs
(
  export SDKROOT="${IPHONEOS_SDKROOT:-$HOME/.swiftpm/swift-sdks/darwin.artifactbundle/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk}"
  [[ -f "$SDKROOT/usr/include/stdlib.h" ]] || { echo "iPhoneOS SDK missing: $SDKROOT" >&2; exit 1; }
  export IPHONEOS_DEPLOYMENT_TARGET=17.0
  export CC_aarch64_apple_ios=clang AR_aarch64_apple_ios=llvm-ar RANLIB_aarch64_apple_ios=llvm-ranlib
  export CFLAGS_aarch64_apple_ios="-isysroot $SDKROOT -target arm64-apple-ios17.0"
  cargo build --target-dir target --locked -j "${CARGO_BUILD_JOBS:-4}" -p sweethome-ios --release --target aarch64-apple-ios
)
lib=target/aarch64-apple-ios/release/libsweethome_ios.a
if ! cmp -s "$lib" ios/generated/libsweethome_ios.a; then
  cp "$lib" ios/generated/libsweethome_ios.a
  # SwiftPM cannot see changes in the separately built archive.
  touch ios/Sources/SweetHomeMenu/SweetHomeMenuApp.swift
fi
cd ios
case "${1:-build}" in
  build) xtool dev build ;;
  run) xtool dev run --usb ;;
  ipa) xtool dev build --ipa ;;
  prepare) echo 'Web and Rust prepared' ;;
esac
