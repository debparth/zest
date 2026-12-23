#!/bin/bash
# Fast type check, no build. Usage: check.sh <crate>...   Prints errors and warnings only.
cd "$(dirname "$(readlink -f "$0")")/.." || exit 1
export PATH=$HOME/.cargo/bin:$PATH RUSTUP_TOOLCHAIN=1.100.1-x86_64-unknown-linux-gnu
export CARGO_TARGET_DIR=$PWD/../target CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=1
f=$(df --output=avail -BG "$HOME" | tail -1 | tr -dc 0-9); [ "$f" -lt 12 ] && { echo "disk below 12 GB: STOP"; exit 9; }
a=(); for c in "$@"; do a+=(-p "$c"); done
nice -n 12 cargo check --locked --message-format short -q -j 10 "${a[@]}" 2>&1 | grep -vE '^\s*$' | tail -60
r=${PIPESTATUS[0]}; echo "check exit=$r"; exit $r
