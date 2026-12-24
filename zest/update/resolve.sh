#!/bin/bash
# Let free AI models solve the merge conflicts that merge.sh left. Usage: zest/update/resolve.sh [model...]
# Exit 0 = all solved and staged, not committed; 3 = some are not solved (the others are staged).
# One report for each file is in .git/zest-ai: which model, what it did, which Zest lines are gone.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/../.."
source zest/update/agent.sh
git rev-parse -q --verify MERGE_HEAD > /dev/null || { echo "No merge is running. Start with zest/update/merge.sh." >&2; exit 1; }
mapfile -t FILES < <(git diff --name-only --diff-filter=U); [ ${#FILES[@]} -gt 0 ] || { echo "No conflicts."; exit 0; }
if [ $# -gt 0 ]; then MODELS=("$@"); else L=$(free_models); mapfile -t MODELS <<< "$L"; fi

BASE=$(git merge-base HEAD MERGE_HEAD); CTX=.zest-merge; OUT=$(git rev-parse --git-path zest-ai)
rm -rf $CTX "$OUT"; mkdir -p $CTX "$OUT"; trap 'rm -rf "$PWD/$CTX"' EXIT
MARKS='^(<<<<<<<|\|\|\|\|\|\|\||=======|>>>>>>>)'

solve() {
  local f=$1 n m r; n=$CTX/$(tr / _ <<< "$f")
  git diff "$BASE" HEAD -- "$f" > "$n.zest.diff"; git diff "$BASE" MERGE_HEAD -- "$f" > "$n.zed.diff"
  # Not a text conflict: one side deleted the file.
  [ -e "$f" ] && grep -qE "$MARKS" "$f" || return 1
  cp "$f" "$n.start"
  for m in "${MODELS[@]:0:4}"; do
    cp "$n.start" "$f"
    agent "$m" "Solve all merge conflicts in the file $f. Edit the file. You can only edit this file.

Zest is a fork of the Zed editor. HEAD is Zest. The other side is a new version of Zed. Between ||||||| and ======= is the old Zed code that both started from.
Read these first:
- $n.zest.diff: what Zest changed in this file.
- $n.zed.diff: what Zed changed in this file.
- zest/FORK.md: what the changes of Zest are for, and how to solve conflicts. Read 'Rules', 'Helpers', and the entry in 'Map' for this file.

Rules:
1. Start from the new Zed code and put the Zest change into it again. Do not bring back code that Zed removed, unless it is the Zest change itself.
2. If Zed deleted the code that Zest changed, or moved it to another file, accept the deletion here.
3. After this, an import or function without use in the file must go. If the file uses it, it must stay. Search the file to know it.
4. Change only the conflict areas and what must change with them. No other edits, no new comments.
5. No line with <<<<<<<, |||||||, ======= or >>>>>>> may stay.
You cannot run commands. When the file is ready, answer with one short line for each conflict: what each side did, and what you kept. Nothing else." "$f" > "$n.out" 2> "$n.err" && r=0 || r=$?
    if [ -s "$f" ] && ! grep -qE "$MARKS" "$f"; then
      { echo "**\`$f\`** (solved by \`${m#opencode/}\`)"; echo; tail -n 12 "$n.out" | cut -c1-600; echo
        # Lines that Zest added and that are not in the result: a person must look at these.
        grep '^+[^+]' "$n.zest.diff" | cut -c2- | grep -E '[[:alnum:]]' | grep -vxFf "$f" > "$n.lost" || true
        if [ -s "$n.lost" ]; then echo "Zest lines that are not in the file now:"; echo '```'; head -40 "$n.lost"; echo '```'; echo; fi
      } > "$OUT/$(basename "$n").md"
      return 0
    fi
    echo "   $f: $m did not solve it. $(tail -n 1 "$n.err" | cut -c1-200)"
    [ $r != 75 ] || { touch "$OUT/limit"; break; }
  done
  cp "$n.start" "$f"; return 1
}

# Show the common ancestor in each conflict too. Not in parallel: git locks its index.
git checkout -q --conflict=diff3 -- "${FILES[@]}" 2> /dev/null || true
declare -A PIDS
for f in "${FILES[@]}"; do
  # Each agent needs up to 2 GB of memory: 16 at once stopped the laptop on 2026-12-24.
  while [ "$(jobs -rp | wc -l)" -ge "${AI_JOBS:-2}" ]; do sleep 1; done
  solve "$f" & PIDS[$f]=$!
done
bad=0
for f in "${FILES[@]}"; do
  if wait "${PIDS[$f]}"; then git add -- "$f"; echo "solved: $f"; else echo "NOT SOLVED: $f"; bad=3; fi
done
exit $bad
