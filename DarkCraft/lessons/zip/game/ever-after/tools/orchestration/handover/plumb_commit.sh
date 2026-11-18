#!/bin/bash
# Orchestrator DOCS-ONLY commit through git plumbing (L73, L76). Never touches the shared working tree or index, so the
# builders' uncommitted work is never staged and their next pull simply brings the new content in.
#
#   TRAILER="Co-Authored-By: ...\nClaude-Session: ..." \
#   bash tools/orchestration/handover/plumb_commit.sh "subject" "body" game/ever-after/X.md=/abs/new_X.md game/ever-after/Y.md+=/abs/lines.txt
#
#   path=SRC   replace the file at path with SRC's bytes (new file or full rewrite)
#   path+=SRC  append SRC's lines to the branch's CURRENT version of path (rebuilt on every retry, so concurrent edits survive)
#   DRY=1      build the commit and print its diffstat, push nothing
# Paths are relative to the repo root. Sources must live OUTSIDE the tree (scratchpad). Never pass a path a builder has
# modified or left untracked in the tree (its pull would abort, L73), and never code a builder runs: docs only.
set -u
R=/home/user/worldsmithstudio; B=${BRANCH:-claude/motion-bricks-cpp-install-8378jf}
[ -n "${TRAILER:-}" ] || { echo "set TRAILER (the session's Co-Authored-By + Claude-Session lines)"; exit 2; }
SUBJ=$1; BODY=$2; shift 2
TMP=$(mktemp -d); IDX=$TMP/idx; cd $R || exit 1
for i in 1 2 3 4 5 6; do
  git fetch -q origin $B || { sleep $((2**i)); continue; }
  BASE=$(git rev-parse FETCH_HEAD); rm -f $IDX
  GIT_INDEX_FILE=$IDX git read-tree $BASE
  for pair in "$@"; do
    if [[ $pair == *+=* ]]; then p=${pair%%+=*}; s=${pair#*+=}
      { git show $BASE:"$p" 2>/dev/null; cat "$s"; } > $TMP/body; s=$TMP/body
    else p=${pair%%=*}; s=${pair#*=}; fi
    m=100644; [ -x "$s" ] && m=100755
    h=$(git hash-object -w "$s") && GIT_INDEX_FILE=$IDX git update-index --add --cacheinfo $m,$h,"$p" || { echo "BAD $pair"; exit 3; }
  done
  T=$(GIT_INDEX_FILE=$IDX git write-tree)
  C=$(printf '%s\n\n%s\n\n%b\n' "$SUBJ" "$BODY" "$TRAILER" | git commit-tree $T -p $BASE)
  if [ "${DRY:-0}" = 1 ]; then git diff --stat $BASE $C | tail -15; echo "DRY ${C:0:10} (not pushed)"; exit 0; fi
  git push -q origin $C:refs/heads/$B 2>/dev/null && { echo "PUSHED ${C:0:10}"; rm -rf $TMP; exit 0; }
  sleep 3
done
echo "PUSH FAILED after 6 tries"; exit 1
