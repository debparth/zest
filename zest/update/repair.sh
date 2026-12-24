#!/bin/bash
# Check that the reviewed code compiles. If not, and with ZEST_AI=1, a free AI model proposes a repair, one time. Its code is not compiled:
# a person reviews it first. Usage: zest/update/repair.sh. Needs a clean tree.
# Exit 0 = it compiles; 4 = the AI proposed a repair (committed, not compiled); 3 = it does not compile.
# The report is in .git/zest-ai/repair.md.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/../.."
source zest/update/agent.sh
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "Commit your changes first." >&2; exit 1; }
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
CTX=.zest-merge; OUT=$(git rev-parse --git-path zest-ai); mkdir -p "$OUT" .zest-merge; trap 'rm -rf .zest-merge' EXIT
rm -f "$OUT/repair.md"

# Zed's lock file, and only our own packages added to it.
cargo metadata -q --format-version 1 > /dev/null
git diff --quiet -- Cargo.lock || git commit -q --no-verify -m "Lock file: the packages of Zest on top of the new Zed" -- Cargo.lock

# Warnings count too: a lost use often shows only as "unused".
ok=1; cargo check --keep-going --locked -p zed -p cli 2> $CTX/check.log || ok=
grep -vE '^ *(Compiling|Checking|Downloaded|Downloading|Finished|Blocking|Updating) ' $CTX/check.log > $CTX/errors.txt || true
mapfile -t FILES < <(grep -oP '^ *--> \Kcrates/[^:]+' $CTX/errors.txt | sort -u)
if [ -n "$ok" ] && [ ${#FILES[@]} = 0 ]; then echo "It compiles."; exit 0; fi

{ echo "**The code does not compile without errors and warnings.** First messages of the compiler:"; echo '```'; head -n 80 $CTX/errors.txt; echo '```'; echo; } > "$OUT/repair.md"
if [ "${ZEST_AI:-}" = 1 ] && [ ${#FILES[@]} -gt 0 ]; then
  L=$(free_models); mapfile -t MODELS <<< "$L"
  for m in "${MODELS[@]:0:4}"; do
    echo "$m: ${FILES[*]}"; r=0
    agent "$m" "The Rust code in this folder does not compile without errors and warnings. The output of cargo check is in $CTX/errors.txt. Repair it. You can only edit these files: ${FILES[*]}

This is Zest, a fork of the Zed editor. A new version of Zed was just merged. Most errors come from Zest code that still uses an old function of Zed, or from a wrongly solved merge conflict.
Read zest/update/ai-rules.md first, then 'Rules', 'Helpers' and 'Map' in zest/FORK.md. Then read the changed function of Zed in the source, and change the Zest code to it.
You cannot run commands. When the files are ready, answer as the rules say. Nothing else." "${FILES[@]}" > $CTX/out 2> $CTX/err || r=$?
    [ $r != 75 ] || { touch "$OUT/limit"; tail -n 1 $CTX/err >> "$OUT/repair.md"; break; }
    if [ $r = 0 ] && ! git diff --quiet; then
      { echo "**Repair by \`${m#opencode/}\`, not compiled, not reviewed**, in ${FILES[*]}"; echo; tail -n 15 $CTX/out | cut -c1-600; echo; } >> "$OUT/repair.md"
      git commit -qa --no-verify -m "Repair of the build by ${m#opencode/}, NOT REVIEWED" -m "$(grep -m 20 -E '^(error|warning)' $CTX/errors.txt | sort -u)"
      echo "The AI proposed a repair. Review it: git show"; exit 4
    fi
    git checkout -q -- "${FILES[@]}"
  done
fi
tail -n 60 $CTX/errors.txt; exit 3
