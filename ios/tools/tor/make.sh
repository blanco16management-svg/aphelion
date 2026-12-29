#!/bin/sh
# Builds Tor for the iPhone app. Run it once before the first build in Xcode, and again when ios/tor or src/socks.rs has changed.
#   ios/tools/tor/make.sh        for the simulator and for a real iPhone
#   ios/tools/tor/make.sh sim    only for the simulator
# Needs Rust with: rustup target add aarch64-apple-ios aarch64-apple-ios-sim
set -e
here=$(cd "$(dirname "$0")/../.." && pwd)
# Keeps the builder's name out of the app.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build" CFLAGS="-ffile-prefix-map=$HOME=/build"
export IPHONEOS_DEPLOYMENT_TARGET=26.0 CARGO_TARGET_DIR="$here/build/tor/work"
one() {
  cargo build --manifest-path "$here/tor/Cargo.toml" --release --locked --lib --target "$1"
  mkdir -p "$here/build/tor/$2"
  cp "$CARGO_TARGET_DIR/$1/release/libapheliontor.a" "$here/build/tor/$2/"
}
one aarch64-apple-ios-sim iphonesimulator
[ "$1" = sim ] || one aarch64-apple-ios iphoneos
