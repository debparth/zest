#!/bin/bash
# Optimised local Zed build: release-fast profile, no debug data. Usage: build.sh [extra cargo args]
cd "$(dirname "$(readlink -f "$0")")/.." || exit 1
export PATH=$HOME/.cargo/bin:$PATH
export CARGO_TARGET_DIR=$PWD/../target CARGO_PROFILE_RELEASE_FAST_DEBUG=0 CARGO_INCREMENTAL=0
export ZED_UPDATE_EXPLANATION="Zest does not use the updates of Zed. Run zest/update.sh to get the newest Zest."
export RELEASE_VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/zed/Cargo.toml | head -1)
# The asset crate does not notice new icon files by itself.
touch crates/assets/src/assets.rs
BUILD=(cargo build --locked --profile release-fast -p zed -p cli)
[ -z "$CI" ] || exec "${BUILD[@]}" "$@"
# On the laptop: installed toolchain, low priority, no sleep during the build, a guard for the disk.
export RUSTUP_TOOLCHAIN=1.100.1-x86_64-unknown-linux-gnu
SECONDS=0
nice -n 15 ionice -c3 systemd-inhibit --what=idle:sleep --who=zed-build --why="Zed build" \
  "${BUILD[@]}" -j "${JOBS:-10}" "$@" &
P=$!
while kill -0 $P 2>/dev/null; do
  f=$(df --output=avail -BG "$HOME" | tail -1 | tr -dc 0-9); m=$(awk '/MemAvailable/{print int($2/1048576)}' /proc/meminfo)
  echo "$(date +%T) free=${f}G ram=${m}G" >> ../guard.log
  if [ "$f" -lt "${MIN_FREE:-10}" ]; then echo "GUARD: disk below ${MIN_FREE:-10} GB, stop"; pkill_pids=$(ps -o pid= --ppid $P); kill $pkill_pids $P; fi
  sleep 15
done
wait $P; r=$?
echo "exit=$r seconds=$SECONDS"; du -sh ../target; exit $r
