# M2: Core: git and files

`mend-core` can list a real repository's review, read every kind of entry, and read, save, recover
and restore files safely, all proven by tests.

## Exit criteria

- Integration tests against throwaway repositories cover every listing, content, revision, conflict
  and restore case of the stories.
- Unit tests cover decoding, atomic saving, disk-change detection, recovery and the review model.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S011](S011.md) | git runner: options, environment, timeout, typed errors, repository discovery | S001 | done |
| [S012](S012.md) | Listing the review: `diff --raw`, renames, modes, pathspecs, untracked, binary | S011 | done |
| [S013](S013.md) | Resolving the left side: `--base`, `--merge-base`, empty tree | S011 | todo |
| [S014](S014.md) | Reading contents: filtered blobs, symlink targets, submodule summaries | S011 | todo |
| [S015](S015.md) | Unmerged files: stages, in-progress operation, labels | S011, S014 | todo |
| [S016](S016.md) | Restoring a deleted file | S011 | todo |
| [S017](S017.md) | Decoding files: line endings, final newline, BOM, UTF-8, read-only reasons | S001 | todo |
| [S018](S018.md) | Atomic saving, unchanged buffers, permissions, symlink targets | S017 | todo |
| [S019](S019.md) | Detecting changes on disk and reload rules | S017 | todo |
| [S020](S020.md) | Recovery store | S017, S018 | todo |
| [S021](S021.md) | Review model: entries, groups, order, filter, selection across refresh | S012, S015, S020 | todo |
| [S022](S022.md) | `--no-index` sources: two files, two directories, temporary copies | S017 | todo |
| [S023](S023.md) | Indentation detection | S001 | todo |
| [S024](S024.md) | Size limits and entry kinds | S012, S017 | todo |
