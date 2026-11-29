# M3: Core: comparison, keys and configuration

`mend-core` computes changes, changed words, linked scrolling, bands and conflict blocks, and parses
keys, configuration and the vim command line, all proven by tests.

## Exit criteria

- Unit tests cover every acceptance criterion of the stories without a terminal.
- `mend-core` still has no terminal dependency ([D027]).

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S025](S025.md) | Line diff and the change list | S001 | done |
| [S026](S026.md) | Changed words | S025 | done |
| [S027](S027.md) | Sync-row mapping | S025 | done |
| [S028](S028.md) | Change navigation, counter and take/put replacement | S025 | done |
| [S029](S029.md) | Connector band geometry | S027 | done |
| [S030](S030.md) | Conflict blocks | S025 | done |
| [S031](S031.md) | Key notation and key events | S001 | done |
| [S032](S032.md) | Configuration file: loading, validation, defaults | S031 | done |
| [S033](S033.md) | Actions and the default vim and meld tables | S031, S032 | done |
| [S034](S034.md) | Key sequence matching: prefixes, replay, counts, modes, panes | S033 | done |
| [S035](S035.md) | vim command line | S033 | done |

[D027]: ../../decisions/D027.md
