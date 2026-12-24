#!/bin/bash
# Each Zed file that Zest changes must be in the map of zest/FORK.md. Prints the missing ones; exit 1 if any.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/../.."
read -r _ ZED < zest/update/zed-version
mapfile -t PATTERNS < <(sed -n '/^## Map/,/^## How/p' zest/FORK.md | grep -oE '`[^` ]*[/.][^` ]*`' | tr -d '`' | sort -u)
missing=0
while read -r f; do
  for p in "${PATTERNS[@]}"; do [[ $f == $p ]] && continue 2; done
  echo "Not in zest/FORK.md: $f"; missing=1
done < <(git diff --name-only "$ZED" HEAD)
[ $missing = 0 ] && echo "zest/FORK.md has all changed files."
exit $missing
