#!/bin/sh
# Rust and mingw-w64 on Linux: target/x86_64-pc-windows-gnu/release/Berserk.dll is the .asi.
# No path of the computer that it is built on goes into it.
cd "$(dirname "$0")" && RUSTC_BOOTSTRAP=1 RUSTFLAGS="-Clink-arg=-static --remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=." exec cargo build --release --target x86_64-pc-windows-gnu -Zbuild-std=std,panic_unwind "$@"
