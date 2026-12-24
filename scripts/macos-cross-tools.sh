#!/usr/bin/env bash
# Install Linux x86_64 tools in a private directory, without modifying the host.
set -euo pipefail
dest=${1:?provide a tool directory}
mkdir -p "$dest"
cd "$dest"

extract() {
    local url=$1 checksum=$2
    curl --fail --silent --show-error --location --retry 3 --proto '=https' "$url" -o download
    echo "$checksum  download" | sha256sum --check -
    tar --extract --file download --no-same-owner
    rm download
}

extract https://ziglang.org/download/0.17.1/zig-x86_64-linux-0.17.1.tar.xz \
    3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a
extract https://github.com/rust-cross/cargo-zigbuild/releases/download/v0.24.1/cargo-zigbuild-x86_64-unknown-linux-gnu.tar.xz \
    32581c8e13f27a807bb244aaaac870522f5b51263c766cf77b1a99771ce9fa5c
extract https://github.com/indygreg/apple-platform-rs/releases/download/apple-codesign/0.29.0/apple-codesign-0.29.0-x86_64-unknown-linux-musl.tar.gz \
    dbe85cedd8ee4217b64e9a0e4c2aef92ab8bcaaa41f20bde99781ff02e600002
extract https://github.com/joseluisq/macosx-sdks/releases/download/15.4/MacOSX15.4.sdk.tar.xz \
    a0b7b66912ac0da0e45b304a332bacdbe58ca172220820d425edb28213962f81

mkdir -p bin
ln -sf ../zig-x86_64-linux-0.17.1/zig bin/zig
ln -sf ../cargo-zigbuild-x86_64-unknown-linux-gnu/cargo-zigbuild bin/cargo-zigbuild
ln -sf ../apple-codesign-0.29.0-x86_64-unknown-linux-musl/rcodesign bin/rcodesign
bin/zig version
bin/cargo-zigbuild --version
bin/rcodesign --version
test -f MacOSX15.4.sdk/usr/lib/libSystem.tbd
