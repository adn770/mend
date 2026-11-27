# M0: Foundations

The workspace builds and tests against the edtui fork through the path dependency, with the test
tooling in place.

## Exit criteria

- `cargo test --workspace`, clippy and fmt pass in mend with the fork's `mend` branch checked out.
- The bisect helper skips commits with the `TDD: red` trailer.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S001](S001.md) | Workspace scaffolding, path dependency on the fork, test tooling | — | done |
