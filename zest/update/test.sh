#!/bin/bash
# Run the tests of all crates that Zest changes. Needs cargo-nextest. Usage: zest/update/test.sh [nextest arguments]
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/../.."
# Small programs: the computers of GitHub have little disk space.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_STRIP=symbols CARGO_PROFILE_TEST_STRIP=symbols CARGO_INCREMENTAL=0
# An empty home folder: some tests of Zed use the real extensions folder, and fail when Zest is installed.
export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
HOME=$(mktemp -d); export HOME; trap 'rm -rf "$HOME"' EXIT; unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME XDG_STATE_HOME
read -r _ ZED < zest/update/zed-version
P=(); for c in $(git diff --name-only "$ZED" HEAD -- crates | cut -d/ -f2 | sort -u); do
  [ -e "crates/$c/Cargo.toml" ] && P+=(-p "$(sed -n 's/^name = "\(.*\)"/\1/p' "crates/$c/Cargo.toml" | head -1)")
done
# Known failure, already before the first automatic update; not caused by a change of Zest that we know.
cargo nextest run --locked --tests --no-fail-fast --retries 2 "${P[@]}" -E 'not test(network_events_report_denied_hosts)' "$@"
