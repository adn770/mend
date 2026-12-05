#!/bin/sh
# Publishes the demo GIFs (D078, S101): sets the local branch `demos` to one new commit without a
# parent holding only the four GIFs of target/demos/, made in a temporary worktree outside the
# repository. It never pushes: it prints the push for the owner. Run from anywhere in the
# repository after `MEND_DEMOS=1 cargo test -p mend-e2e --test demos`. POSIX sh.

set -u

NAMES="review.gif edit.gif history.gif bands.gif"
DEMOS=target/demos
TRAILER="Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"

# Every message of the script begins "publish-demos.sh: ".
say() {
    printf 'publish-demos.sh: %s\n' "$1" >&2
}

fail() {
    say "$1"
    exit 1
}

repo=$(git rev-parse --show-toplevel) || fail "not in a git repository"
cd "$repo" || fail "cannot enter $repo"

for name in $NAMES; do
    [ -f "$DEMOS/$name" ] ||
        fail "missing $DEMOS/$name: film it with MEND_DEMOS=1 cargo test -p mend-e2e --test demos"
done

short=$(git rev-parse --short main) || fail "no branch main"

scratch=$(mktemp -d "${TMPDIR:-/tmp}/publish-demos.XXXXXX") || fail "cannot make a temporary folder"
tree="$scratch/worktree"
cleanup() {
    git -C "$repo" worktree remove --force "$tree" >/dev/null 2>&1
    rm -rf "$scratch"
    git -C "$repo" worktree prune
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

# A worktree with an empty index: the commit is made from it alone, without a parent, and only
# then does `demos` move, so a failure leaves the branch as it was.
git worktree add --quiet --detach --no-checkout "$tree" || fail "cannot add the temporary worktree"
git -C "$tree" read-tree --empty || fail "cannot empty the temporary index"
for name in $NAMES; do
    cp "$DEMOS/$name" "$tree/$name" || fail "cannot copy $name"
done
# shellcheck disable=SC2086 # the names are fixed words without spaces
(cd "$tree" && git add -- $NAMES) || fail "cannot stage the GIFs"
files=$(git -C "$tree" write-tree) || fail "cannot write the tree"
commit=$(git -C "$tree" commit-tree "$files" -m "demos: $short" -m "$TRAILER") ||
    fail "cannot commit the GIFs"
git branch --force demos "$commit" || fail "cannot set the branch demos"

say "demos is $(git rev-parse --short demos), the GIFs of main $short; publish it with:"
printf '%s\n' "git push --force origin demos"
