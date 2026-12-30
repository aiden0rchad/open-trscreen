#!/bin/bash
# Everything that must pass. Two build folders, so that both halves can run at the same time.
set -uo pipefail; cd "$(dirname "$0")"
[ -d .cargo-home ] && export CARGO_HOME="$PWD/.cargo-home" CARGO_NET_OFFLINE=true
WIN=x86_64-pc-windows-gnu; ALL="--workspace --features trscreen-core/edit"
cargo fmt --all --check || exit 1
( cargo clippy -q $ALL --all-targets -- -D warnings && cargo test -q $ALL ) & mac=$!
( export CARGO_TARGET_DIR=target-win RUSTFLAGS="--remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=."  # no private paths in the programs
  cargo clippy -q --release -p trscreen -p trscreen-player --target $WIN -- -D warnings &&
  cargo build -q --release -p trscreen -p trscreen-player --target $WIN &&
  ls -l target-win/$WIN/release/*.exe ) & win=$!
wait $mac; a=$?; wait $win; b=$?
[ $a = 0 ] && [ $b = 0 ] && echo VERIFIED
