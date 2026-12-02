# M9: End-to-end tests

A fourth layer of tests that runs the real `mend` binary in a pseudo-terminal, against real git
repositories made by scripts, as named terminals would, with snapshots of characters and colours
and a gallery of pictures for review ([D072]). Further coverage is added story by story as the
areas of mend change.

## Exit criteria

- Every story of this milestone is committed.
- `cargo test --workspace` runs the smoke suite on the Mac and on the CachyOS machine
  `cachix`.
- The owner has looked at the smoke suite's gallery (S073 AC7).

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S069](S069.md) | Fixture repositories made by Python scripts | S068 | done |
| [S070](S070.md) | The clipboard setting, auto or terminal | S069 | done |
| [S071](S071.md) | The end-to-end driver and its fake terminals | S070 | done |
| [S072](S072.md) | Screen snapshots with a style grid and a legend | S071 | todo |
| [S073](S073.md) | The PNG gallery, with cached IosevkaTerm fonts | S072 | todo |
| [S074](S074.md) | End-to-end tests in the development process | S073 | todo |
| [S075](S075.md) | The end-to-end smoke suite | S074 | todo |

[D072]: ../../decisions/D072.md
