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
rm -rf .zest-merge "$OUT"; mkdir -p .zest-merge "$OUT"; trap 'rm -rf .zest-merge' EXIT
OLD_TAG=$(git show HEAD:zest/update/zed-version | cut -d' ' -f1); NEW_TAG=$(cut -d' ' -f1 zest/update/zed-version)
MARKS='^(<<<<<<<|\|\|\|\|\|\|\||=======|>>>>>>>)'

# The commits of Zed that changed a file between the two versions: the reason for the conflict.
zed_titles() {
  curl -fsS -m 30 --retry 2 -G https://api.github.com/repos/zed-industries/zed/commits --data-urlencode "path=$1" -d "sha=$2" -d per_page=50 |
    jq -r '.[].commit.message | split("\n")[0]'
}
zed_commits() {
  local old new
  { old=$(zed_titles "$1" "$OLD_TAG") && new=$(zed_titles "$1" "$NEW_TAG"); } 2> /dev/null || { echo "unknown, GitHub did not answer"; return; }
  { grep -vxFf <(echo "$old") <<< "$new" || echo "none found"; } | paste -sd'|' | sed 's/|/; /g'
}

solve() {
  local f=$1 n m r; n=$CTX/$(tr / _ <<< "$f")
  git diff "$BASE" HEAD -- "$f" > "$n.zest.diff"; git diff "$BASE" MERGE_HEAD -- "$f" > "$n.zed.diff"
  zed_commits "$f" > "$n.prs"
  # Not a text conflict: one side deleted the file.
  [ -e "$f" ] && grep -qE "$MARKS" "$f" || return 1
  cp "$f" "$n.start"
  for m in "${MODELS[@]:0:4}"; do
    cp "$n.start" "$f"
    agent "$m" "Solve all merge conflicts in the file $f. Edit the file. You can only edit this file.

Zest is a fork of the Zed editor. HEAD is Zest. The other side is a new version of Zed. Between ||||||| and ======= is the old Zed code that both started from.
Read these first:
- $n.zest.diff: what Zest changed in this file.
- $n.zed.diff: what Zed changed in this file. The Zed commits: $(cat "$n.prs")
- zest/FORK.md: what the changes of Zest are for, and how to solve conflicts. Read 'Rules', 'Helpers', and the entry in 'Map' for this file.

Rules: zest/update/ai-rules.md. Read it first. Also:
- If Zed deleted the code that Zest changed, or moved it to another file, accept the deletion here, and say where it went.
- No line with <<<<<<<, |||||||, ======= or >>>>>>> may stay.
You cannot run commands. When the file is ready, answer as the rules say. Nothing else." "$f" > "$n.out" 2> "$n.err" && r=0 || r=$?
    if [ -s "$f" ] && ! grep -qE "$MARKS" "$f"; then
      { echo "**\`$f\`** (solved by \`${m#opencode/}\`)"; echo; echo "Zed: $(cat "$n.prs")"; echo; tail -n 12 "$n.out" | cut -c1-600; echo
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
  echo "- $f: $(cat "$CTX/$(tr / _ <<< "$f").prs")" >> $CTX/msg
done
# The history says why each conflict was there.
{ echo; echo "Conflicts, solved by free AI models, NOT REVIEWED. The Zed commits behind each:"; cat $CTX/msg; } >> "$(git rev-parse --git-path MERGE_MSG)"
exit $bad
