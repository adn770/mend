# M8: Enhancements

Improvements deferred from the first release so that the edtui fork and mend stay small while
the core is built ([D063]).

## Exit criteria

- Every story of this milestone is committed, with its fork changes on their own branches and
  merged into `mend`.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S062](S062.md) | Configurable undo limits, with a total size cap | S061 | done |
| [S066](S066.md) | Band styles: smooth wedges and improved blocks | S062 | done |
| [S067](S067.md) | Keys overlay by topic, in columns, with Mac key symbols | S066 | done |
| [S068](S068.md) | Keys a MacBook types with fn | S067 | done |
| [S090](S090.md) | A touched but unchanged binary file is not listed | S089 | done |
| [S091](S091.md) | A walk cut short by a failed page says so | S090 | done |
| [S092](S092.md) | Test tooling cleanup | S091 | done |
| [S094](S094.md) | The binary check names a rebuild that works | S093 | done |
| [S098](S098.md) | A rule above the commit details, and bold keys | S097 | done |
| [S102](S102.md) | A smoke set of end-to-end tests, the full suite on demand | S101 | done |
| [S103](S103.md) | The keys overlay looks focused | S102 | done |
| [S104](S104.md) | Converting syntax colours on upstream's multiline highlighter | S103 | to do |

[D063]: ../../decisions/D063.md
