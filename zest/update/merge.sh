#!/bin/bash
# Merge a Zed version into the current branch. Usage: zest/update/merge.sh v1.34.0
# Result: exit 0 = merged and committed; exit 3 = conflicts are left in the files (list: git diff --name-only --diff-filter=U).
#
# Zed's own history is very large, so it is not in this repository. Each Zed version is one commit with
# the source of that version ("zed commit"). zest/update/zed-version has the last one: "<tag> <zed commit>".
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/../.."
TAG=$1; [[ $TAG =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Not a stable Zed tag: $TAG" >&2; exit 1; }
read -r OLD_TAG BASE < zest/update/zed-version
[ "$TAG" != "$OLD_TAG" ] || { echo "$TAG is merged already." >&2; exit 1; }
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "Commit your changes first." >&2; exit 1; }
git merge-base --is-ancestor "$BASE" HEAD || { echo "zest/update/zed-version is wrong: $BASE is not in this branch." >&2; exit 1; }

git fetch -q --no-tags --depth 1 https://github.com/zed-industries/zed "refs/tags/$TAG"
SRC=$(git rev-parse 'FETCH_HEAD^{commit}')
# Without Zed's .github: its forms send people to the support of Zed, and the robot of GitHub may not push changes to workflows.
IDX=$(mktemp -u); GIT_INDEX_FILE=$IDX git read-tree "$SRC"
GIT_INDEX_FILE=$IDX git rm -rq --cached --ignore-unmatch .github
TREE=$(GIT_INDEX_FILE=$IDX git write-tree); rm -f "$IDX"
ZED=$(git commit-tree "$TREE" -p "$BASE" -m "Zed ${TAG#v}: source" -m "https://github.com/zed-industries/zed/commit/$SRC")

# Files that always stay ours, see "Rules" in zest/FORK.md.
git config merge.ours.driver true
git merge -q --no-ff --no-commit "$ZED" || true
[ -e "$(git rev-parse --git-path MERGE_HEAD)" ] || { echo "The merge did not start." >&2; exit 1; }
git show "$ZED:README.md" > README-ZED.md
echo "$TAG $ZED" > zest/update/zed-version
git add README-ZED.md zest/update/zed-version
# The lock file is generated: take Zed's, then cargo adds only our own packages.
if ! git diff --quiet "$BASE" "$ZED" -- Cargo.lock; then git checkout -q "$ZED" -- Cargo.lock; git add Cargo.lock; fi

echo "Zest: Zed ${OLD_TAG#v} -> ${TAG#v}" > "$(git rev-parse --git-path MERGE_MSG)"
if [ -n "$(git diff --name-only --diff-filter=U)" ]; then echo "Conflicts:"; git diff --name-only --diff-filter=U; exit 3; fi
git commit -q --no-verify --no-edit; echo "Merged $TAG without conflicts."
