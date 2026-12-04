#!/bin/sh
# Bisect helper: `git bisect run scripts/bisect-skip-red.sh [command...]`.
# Red commits (trailer `TDD: red`) fail their own tests on purpose, so they are skipped with
# exit status 125. Any other commit runs the command, by default the project's whole test
# suite (edit the default below), and exits with its status.

phase=$(git log -1 --format='%(trailers:key=TDD,valueonly)' HEAD) || exit 128
if [ "$(printf '%s' "$phase" | tr -d '[:space:]')" = "red" ]; then
    exit 125
fi

if [ "$#" -eq 0 ]; then
    set -- cargo test --workspace
fi
exec "$@"
