#!/usr/bin/env bash
# Run from the source checkout. Packaging rules may come from a newer workflow.
set -euo pipefail
tools=$(realpath "${1:?provide the directory prepared by macos-cross-tools.sh}")
rules=$(cd "$(dirname "$0")/.." && pwd)
export SDKROOT="$tools/MacOSX15.4.sdk" MACOSX_DEPLOYMENT_TARGET=13.0
export PATH="$tools/bin:$PATH"
export CARGO_TARGET_DIR="$PWD/target"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
for arch in x86_64 arm64; do
    target="${arch/arm64/aarch64}-apple-darwin"
    cargo zigbuild --release --locked --no-default-features --target "$target" --bin plicowarden

    root="$stage/$arch"
    mkdir "$root"
    cp "target/$target/release/plicowarden" Cargo.toml "$root/"
    cp -R "$rules"/{rules,packaging} "$root/"
    cp "$root/packaging/prebuilt.ts" "$root/BUILD.ts"
    anvix package "$root" --target "$target" :portable --out-dir "$stage/dist"
    unzip -q "$stage"/dist/*-macos-"$arch".zip -d "$root/check"
    contents="$root/check/Plicowarden.app/Contents"
    bin="$contents/MacOS/plicowarden"
    test -x "$bin"
    test -s "$contents/Resources/plicowarden.icns"
    test -s "$contents/_CodeSignature/CodeResources"
    file -b "$bin" | grep -F "Mach-O 64-bit $arch executable"
    # Inspect the ad-hoc CodeDirectory. Full Apple verification requires a Mac.
    rcodesign print-signature-info "$bin" > "$root/signatures"
    grep -Fq 'flags: CodeSignatureFlags(ADHOC)' "$root/signatures"
    grep -Fq 'identifier: io.github.sundoge.plicowarden' "$root/signatures"
done
mkdir -p dist
cp "$stage"/dist/*.zip dist/
