#!/bin/sh
# Build the Raku shell for postmarketOS phones in an alpine:3.24 container on the Mac
# (same aarch64 + musl as the phone), then optionally copy it to a phone.
#   scripts/cbuild/build.sh                 build only
#   scripts/cbuild/build.sh ari@100.113.204.1   build and copy to ~/raku-bin on the phone
# Registry and target dirs live on the host, so rebuilds are incremental.
set -e
cd "$(dirname "$0")/../.."
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/rakubuild"
mkdir -p "$CACHE/registry" "$CACHE/git" target/phone
container image inspect rakubuild >/dev/null 2>&1 || container build -t rakubuild scripts/cbuild
container run --rm -c "$(sysctl -n hw.ncpu)" -m 12G \
  -v "$PWD:/src" -v "$CACHE/registry:/root/.cargo/registry" -v "$CACHE/git:/root/.cargo/git" \
  -e CARGO_TARGET_DIR=/src/target/phone -e CARGO_INCREMENTAL=1 \
  rakubuild sh -c 'cd /src && cargo build --release -p raku --features gtk'
BIN=target/phone/release/raku
ls -l "$BIN"
if [ -n "$1" ]; then
  ssh "$1" 'mkdir -p ~/raku-bin/icons/mobile ~/raku-bin/wallpapers'
  scp -q "$BIN" "$1:raku-bin/raku.new"
  scp -q assets/icons/mobile/*.svg "$1:raku-bin/icons/mobile/"
  scp -q assets/wallpapers/*.svg "$1:raku-bin/wallpapers/"
  ssh "$1" 'mv ~/raku-bin/raku.new ~/raku-bin/raku'
  echo "copied to $1:raku-bin/"
fi
