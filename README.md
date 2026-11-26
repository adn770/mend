# mend

A terminal side-by-side diff viewer and editor, in the spirit of [Meld](https://meldmerge.org/).

```sh
mend .          # review every change in the current git repository
```

`mend` shows each modified file as two syntax-highlighted panes, the original on one side and the
working copy on the other. You can edit the working copy in place while you review: reword a
comment, fix a typo, or bring a change back from the original, without leaving the review.

## Status

Design complete ([`design/mend.md`](design/mend.md), decisions D001–D032); implementation has not
started. Planned stack: Rust, ratatui, a fork of edtui, syntect, imara-diff and the `git` command.

## Layout

- [`design/`](design/README.md): the design document and its decision records.
  - [`design/mend.md`](design/mend.md): the design of mend, the place to start reading.
  - [`design/decisions/`](design/decisions/README.md): one `D###.md` file per decision.
- `debug/`: scratch output from development, not tracked.
