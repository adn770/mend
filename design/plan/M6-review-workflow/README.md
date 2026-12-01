# M6: Review workflow

The rest of the review workflow: refresh, search, conflicts, restoring deleted files, the mouse,
`--no-index` and help.

## Exit criteria

- Tests cover every acceptance criterion of the stories.
- In iTerm2 the owner can resolve a rebase conflict, restore a deleted file, use `git difftool -d`
  with mend and find every key in the overlay.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S053](S053.md) | Refresh and refresh on focus regained | S013, S019, S021, S051 | done |
| [S055](S055.md) | Search and the sidebar filter | S010, S047 | done |
| [S056](S056.md) | Conflict resolution | S015, S030, S042, S050, S051 | done |
| [S057](S057.md) | Restoring deleted files | S016, S053 | done |
| [S058](S058.md) | Mouse | S049 | todo |
| [S059](S059.md) | `--no-index` sessions | S022, S046, S051 | todo |
| [S060](S060.md) | Help: keys overlay and status-line hints | S043, S046 | todo |
