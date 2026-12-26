#!/bin/sh
# Builds PengTube as a PengVIn mod folder, target/pengtube; arguments go to cargo build.
set -eu
cd "$(dirname "$0")"
cargo build --release "$@"
out=target/pengtube
rm -rf "$out"
mkdir -p "$out"
cp target/release/libpengtube.so "$out/"
cp mod.toml README.md icon.png LICENSE "$out/"
mkdir "$out/fonts"
cp fonts/LICENSE "$out/fonts/"
