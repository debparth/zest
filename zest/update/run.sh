#!/bin/bash
# One update without tests: merge, conflicts, compile check, log. Usage: zest/update/run.sh v1.34.0
# The free AI is off: conflicts wait for a person. ZEST_AI=1 turns it on.
# When an AI changed code, it stops there: nothing is compiled before the review ("Review" in zest/FORK.md).
# Writes .git/zest-ai/result: clean | ai | conflicts | broken, and .git/zest-ai/report.md. Exit 0 for clean and ai.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/../.."
TAG=$1; OUT=$(git rev-parse --git-path zest-ai); rm -rf "$OUT"; mkdir -p "$OUT"
read -r OLD _ < zest/update/zed-version
AI_FILES=(); r=0; zest/update/merge.sh "$TAG" || r=$?
if [ $r = 3 ]; then
  mapfile -t AI_FILES < <(git diff --name-only --diff-filter=U)
  { [ "${ZEST_AI:-}" = 1 ] && zest/update/resolve.sh; } || { echo conflicts > "$OUT/result"
    { echo "Zed $TAG has conflicts. A person must solve them:"; echo; git diff --name-only --diff-filter=U | sed 's/.*/- `&`/'
      [ ! -e "$OUT/limit" ] || { echo; echo "The limit of the free AI models was reached. Start the update again later: Actions > Zest update > Run workflow, version $TAG."; }; } > "$OUT/report.md"; exit 3; }
  git commit -q --no-verify --no-edit
elif [ $r != 0 ]; then exit $r; fi

RESULT=clean
if [ ${#AI_FILES[@]} -gt 0 ]; then RESULT=ai; else
  r=0; zest/update/repair.sh || r=$?
  case $r in 0) ;; 4) RESULT=ai;; *) RESULT=broken;; esac
fi
echo $RESULT > "$OUT/result"

{ echo "## $(date +%F): Zed ${OLD#v} → ${TAG#v}"; echo
  read -r _ NEW < zest/update/zed-version
  echo "Zed changed $(git diff --name-only "$NEW^" "$NEW" | wc -l) files. Conflicts: ${#AI_FILES[@]}. Result: $(case $RESULT in
    clean) echo "merged without AI.";; ai) echo "AI changed code. Not reviewed, not compiled.";; broken) echo "does not compile.";; esac)"; echo
  find "$OUT" -name '*.md' ! -name report.md ! -name repair.md | sort | xargs -r cat
  cat "$OUT/repair.md" 2> /dev/null || true
} > "$OUT/report.md"
# Newest first, below the heading of the log.
{ sed '/^## /,$d' zest/UPDATES.md; cat "$OUT/report.md"; echo; sed -n '/^## /,$p' zest/UPDATES.md; } > "$OUT/log"
cp "$OUT/log" zest/UPDATES.md; git add zest/UPDATES.md
git commit -q --no-verify -m "Update log: Zed ${TAG#v}"
echo "Result: $RESULT"; [ $RESULT != broken ]
