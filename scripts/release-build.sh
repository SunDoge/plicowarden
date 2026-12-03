#!/usr/bin/env bash
set -euo pipefail

if (( $# < 2 )) || [[ "$1" != build && "$1" != warm ]]; then
    printf 'Usage: %s {build|warm} TARGET [TARGET ...]\n' "$0" >&2
    exit 2
fi

mode=$1
shift
cd "$(dirname "$0")/.."
# Resolve the toolchain binaries instead of picking up a Cargo shim from PATH.
cargo_bin=$(rustup which cargo)
RUSTC=$(rustup which rustc)
export RUSTC
export CARGO_INCREMENTAL=0
if [[ "$OSTYPE" == msys ]]; then
    cargo_bin=$(cygpath -u "$cargo_bin")
fi

for target in "$@"; do
    build=("$cargo_bin" build --locked --release --package plicowarden --target "$target")
    if [[ "$target" == x86_64-unknown-linux-gnu ]]; then
        build+=(--features linux-bundled-freetype)
    fi
    "${build[@]}"
done

if [[ "$mode" == warm ]]; then
    for target in "$@"; do
        "$cargo_bin" clean --locked --release --package plicowarden --target "$target"
    done
fi
