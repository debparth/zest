#!/bin/bash
# Check that the merged code compiles. If not, free AI models may repair the files with errors, four rounds at most.
# Usage: zest/update/repair.sh. Needs a clean tree. Exit 0 = it compiles (repairs are committed); 3 = it does not.
# The report is in .git/zest-ai/repair.md.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/../.."
source zest/update/agent.sh
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "Commit your changes first." >&2; exit 1; }
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
CTX=.zest-merge; OUT=$(git rev-parse --git-path zest-ai); mkdir -p "$OUT" $CTX; trap 'rm -rf "$PWD/$CTX"' EXIT
rm -f "$OUT/repair.md"

# Zed's lock file, and only our own packages added to it.
cargo metadata -q --format-version 1 > /dev/null
MODELS=()
for round in 0 1 2 3 4; do
  # Warnings count too: a lost use often shows only as "unused".
  ok=1; cargo check --keep-going --locked -p zed -p cli 2> $CTX/check.log || ok=
  grep -vE '^ *(Compiling|Checking|Downloaded|Downloading|Finished|Blocking|Updating) ' $CTX/check.log > $CTX/errors.txt || true
  mapfile -t FILES < <(grep -oP '^ *--> \Kcrates/[^:]+' $CTX/errors.txt | sort -u)
  if [ -n "$ok" ] && { [ ${#FILES[@]} = 0 ] || [ $round = 4 ]; }; then
    git add -u; git diff --cached --quiet || git commit -q --no-verify -m "Zest: repair the build after the update"
    echo "It compiles (AI rounds: $round)."; exit 0
  fi
  [ ${#FILES[@]} -gt 0 ] && [ $round -lt 4 ] || break
  [ ${#MODELS[@]} -gt 0 ] || { L=$(free_models); mapfile -t MODELS <<< "$L"; }
  m=${MODELS[$((round % ${#MODELS[@]}))]}
  echo "Round $((round + 1)), $m: ${FILES[*]}"
  agent "$m" "The Rust code in this folder does not compile without errors and warnings. The output of cargo check is in $CTX/errors.txt. Repair it. You can only edit these files: ${FILES[*]}

This is Zest, a fork of the Zed editor. A new version of Zed was just merged. Most errors come from Zest code that still uses an old function of Zed, or from a wrongly solved merge conflict.
Read 'Rules', 'Helpers' and 'Map' in zest/FORK.md first. Then read the changed function of Zed in the source, and change the Zest code to it.
Keep each feature of Zest. Do not delete a Zest feature, a test or a check to make an error go away. Do not add allow attributes. No other edits.
You cannot run commands. When the files are ready, answer with one short line for each repair. Nothing else." "${FILES[@]}" > $CTX/out 2> $CTX/err && r=0 || r=$?
  { echo "**Repair round $((round + 1))** by \`${m#opencode/}\` in ${FILES[*]}"; echo; tail -n 15 $CTX/out | cut -c1-600; echo; [ $r != 75 ] || tail -n 1 $CTX/err; } >> "$OUT/repair.md"
  [ $r != 75 ] || break
done
{ echo "**The code does not compile.** First messages of the compiler:"; echo '```'; head -n 80 $CTX/errors.txt; echo '```'; } >> "$OUT/repair.md"
tail -n 60 $CTX/errors.txt; exit 3
