#!/bin/bash
# Send the review back to a free AI model: it corrects its own work. Usage: zest/update/revise.sh <review.md> <file>...
# The review says for each point: file and line, what is wrong, why, and what to do. The model can edit only the given files.
# The correction is committed with the review in the message. Nothing is compiled: review it again.
set -euo pipefail
[ $# -gt 1 ] && [ -s "$1" ] || { echo "Usage: zest/update/revise.sh <review.md> <file>..." >&2; exit 1; }
REVIEW=$(readlink -f "$1"); shift
cd "$(dirname "$(readlink -f "$0")")/../.."
source zest/update/agent.sh
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "Commit your changes first." >&2; exit 1; }
CTX=.zest-merge; mkdir -p .zest-merge; trap 'rm -rf .zest-merge' EXIT
read -r _ ZED < zest/update/zed-version
cp "$REVIEW" $CTX/review.md; git diff "$ZED" HEAD -- "$@" > $CTX/zest.diff
L=$(free_models); mapfile -t MODELS <<< "$L"
for m in "${MODELS[@]:0:4}"; do
  r=0; agent "$m" "A reviewer refused parts of the merge of a new Zed version into Zest, a fork of the Zed editor. The review is in $CTX/review.md. Correct each point, and nothing else. You can only edit: $*
Read zest/update/ai-rules.md first, then the review, then zest/FORK.md. $CTX/zest.diff shows how these files differ from Zed now.
You cannot run commands. When the files are ready, answer with one line for each point of the review: what you changed. If you think that a point is wrong, do not change it, and say why. Nothing else." "$@" > $CTX/out 2> $CTX/err || r=$?
  [ $r != 75 ] || { tail -n 1 $CTX/err >&2; exit 75; }
  cat $CTX/out
  if [ $r = 0 ] && ! git diff --quiet; then
    git commit -qa --no-verify -m "Correction by ${m#opencode/} after the review, NOT REVIEWED" -m "$(cat "$REVIEW")"
    echo "Review it again: git show"; exit 0
  fi
  git checkout -q -- "$@"
done
echo "No model changed anything." >&2; exit 3
