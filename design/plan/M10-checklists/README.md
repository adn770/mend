# M10: The owner's checklists as end-to-end tests

The manual checklists of S061, S066, S067, S068, S073 and S074 become end-to-end tests where the
harness can see the result, with real tmux in the middle for the tmux items and SSH simulated;
what stays manual is recorded in [`manual-checks.md`](manual-checks.md) ([D074]). The suites
give the same result on the Mac and on `cachix` ([D075]).

## Exit criteria

- Every story of this milestone is committed.
- [`manual-checks.md`](manual-checks.md) names the tests of every automated item.
- `cargo test --workspace` passes on the Mac and on `cachix`.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S076](S076.md) | A fixture with every kind of change and a conflict | S075 | done |
| [S077](S077.md) | A real tmux between the harness and mend | S076 | done |
| [S078](S078.md) | Keys, mouse and colours in iTerm2 (S061 AC9, AC10) | S077 | done |
| [S079](S079.md) | tmux and SSH (S061 AC11, AC12) | S078 | done |
| [S080](S080.md) | A full review in each setup (S061 AC13) | S079 | done |
| [S081](S081.md) | Bands, the keys overlay and MacBook keys (S066, S067, S068) | S080 | done |
| [S082](S082.md) | The suites pass on Linux | S081 | planned |

[D074]: ../../decisions/D074.md
[D075]: ../../decisions/D075.md
