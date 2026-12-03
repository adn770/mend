# M11: History mode

mend walks a repository's commits as `tig` does: a commit navigator below the panes lists the
commits by subject beside the selected commit's message and details, the sidebar lists that
commit's files, and the panes show each file against the commit's first parent ([D076]).

## Exit criteria

- Every story of this milestone is committed.
- `mend --log` walks the history of the `history` fixture and of mend's own repository; the
  owner tries it in iTerm2 and through tmux.
- `cargo test --workspace` passes on the Mac and on `cachix`.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S083](S083.md) | A fixture with a history | S082 | planned |
| [S084](S084.md) | The commit walk and a commit's files | S083 | planned |
| [S085](S085.md) | `--log` and the commit navigator on screen | S084 | planned |
| [S086](S086.md) | Moving through the history | S085 | planned |
| [S087](S087.md) | Switching between the review and the history | S086 | planned |
| [S088](S088.md) | Filtering the commit list | S087 | planned |
| [S089](S089.md) | History mode in the README | S088 | planned |

[D076]: ../../decisions/D076.md
