# mend

A terminal side-by-side diff viewer and editor, in the spirit of [Meld](https://meldmerge.org/).

```sh
mend .          # review every change in the current git repository
```

`mend` shows each modified file as two syntax-highlighted panes, the original on one side and the
working-tree file on the other. You can edit it in place while you review: reword a
comment, fix a typo, or bring a change back from the original, without leaving the review.

## Status

Design complete ([`design/mend.md`](design/mend.md), decisions D001–D061); implementation has not
started. Planned stack: Rust, ratatui, a fork of edtui, syntect, imara-diff and the `git` command.

## Layout

- [`design/`](design/README.md): the design document and its decision records.
  - [`design/mend.md`](design/mend.md): the design of mend, the place to start reading.
  - [`design/decisions/`](design/decisions/README.md): one `D###.md` file per decision.
- `debug/`: scratch output from development, not tracked.

## Terminal setup

- **iTerm2:** for copying from mend over SSH, enable Settings → General → Selection →
  "Applications in terminal may access clipboard". Option+arrow keys reach mend with Option at
  its default; if they do not in another terminal, set Option to send Esc+ (Meta).
- **Selecting terminal text** while mend uses the mouse: hold Option while dragging in iTerm2, or
  Shift in most other terminals; or set `mouse = false`.
- **tmux:** add to `~/.tmux.conf`, so that focus changes and copying reach mend and your
  clipboard, and colours stay true:

  ```
  set -g focus-events on
  set -g set-clipboard on
  set -as terminal-features ",xterm*:RGB"
  ```

## Using mend as git difftool

```sh
git config --global difftool.mend.cmd 'mend --no-index "$LOCAL" "$REMOTE"'
git config --global difftool.prompt false
git difftool -t mend        # one file at a time
git difftool -d -t mend     # all files at once, with the sidebar
```

Comparing with the working tree, your edits in the right pane change the real files.

## Licence

MIT; see [`LICENSE`](LICENSE).
