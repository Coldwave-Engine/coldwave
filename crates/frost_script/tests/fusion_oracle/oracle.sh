#!/usr/bin/env bash
# Compile the independent tree printer's Rust, never the emitter's folded trees.
# oracle.sh PRINTED.rs OUT.wasm
set -eu
rustc --edition 2021 --crate-name oracle --target wasm32-unknown-unknown --crate-type cdylib \
    -C opt-level=3 -C codegen-units=1 -C panic=abort -C target-feature=+simd128 -C strip=symbols \
    -C link-arg=--no-entry -C link-arg=--import-memory -C link-arg=-zstack-size=32768 \
    -o "$2" "$1"
