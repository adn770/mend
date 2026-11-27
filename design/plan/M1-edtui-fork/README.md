# M1: edtui fork

The nine generic changes mend needs from edtui exist in the fork, each on its own `<feature>`
branch and merged into `mend`.

## Exit criteria

- Every change has its own branch from upstream `main`, with a red and a green commit.
- The fork's whole suite passes on `mend` with all nine changes merged.
- Nothing is pushed and no pull request is opened ([D062]).

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S002](S002.md) | Layered highlight ranges | S001 | done |
| [S003](S003.md) | Export `Selection` | S001 | done |
| [S004](S004.md) | A new edit clears the redo history | S001 | done |
| [S005](S005.md) | Public undo capture and replacing lines as one undo step | S004 | done |
| [S006](S006.md) | Buffer revision counter | S005 | done |
| [S007](S007.md) | Horizontal scrolling that need not follow the cursor | S001 | done |
| [S008](S008.md) | Tab stops, column-based horizontal offset, caret notation | S007 | done |
| [S009](S009.md) | Stateful syntax highlighting with a shared line-state cache | S002 | done |
| [S010](S010.md) | Smartcase search | S001 | done |

[D062]: ../../decisions/D062.md
