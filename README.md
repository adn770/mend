# mend

A terminal side-by-side diff viewer and editor, in the spirit of [Meld](https://meldmerge.org/).

![mend reviewing a project: sidebar, side-by-side panes with bands, next change, file][review-gif]

*Reviewing changes: the next change, the next file and the file filter.*

```sh
mend .          # review every change in the current git repository
```

`mend` shows each modified file as two syntax-highlighted panes, the original on one side and the
working-tree file on the other. You can edit it in place while you review: reword a
comment, fix a typo, or bring a change back from the original, without leaving the review.
The bands in the gutter between the panes join each change on one side to its place on the
other, and bend as the file scrolls.

![mend scrolling a Rust file with the mouse wheel: the gutter's bands slide and bend][bands-gif]

*Scrolling a file: the bands follow each change from one pane to the other.*

## Status

mend is implemented as designed in [`design/mend.md`](design/mend.md) (decisions D001–D068).
Stack: Rust, ratatui, a fork of edtui, syntect, imara-diff and the `git` command.

## Installation

mend builds from source. It depends on a fork of [edtui](https://github.com/preiter93/edtui)
whose changes are not yet contributed upstream, so mend and the fork must be cloned side by side,
in the same parent folder, with the fork's `mend` branch checked out. One command checks the
tools, clones both (into `~/src` by default), builds and installs mend:

```sh
/bin/sh -c "$(curl -fsSL \
    https://raw.githubusercontent.com/adn770/mend/main/scripts/build.sh)"
```

[BUILD.md](BUILD.md) gives the script's options and the same route by hand.

## Use

```sh
mend .                            # HEAD against the working tree
mend --staged .                   # HEAD against the index
mend --base <rev> .               # <rev> against the working tree
mend --base <rev> --staged .      # <rev> against the index
mend --merge-base --base <rev> .  # merge-base of <rev> and HEAD vs working tree
mend --no-index <old> <new>       # two files or two directories, in git or not
mend --log                        # walk the history from HEAD
mend --log main..topic -- src/    # the commits of a range that touch src/
```

The left pane is read-only. Only working-tree files are edited and saved: under `--staged` both
panes are read-only, and mend never writes to the index. Paths limit the review as `git diff`'s
paths do. Untracked files appear with `--untracked`.

![mend rewording a comment in the working-tree pane, saving it, restoring a deleted file][edit-gif]

*Editing in place: reword a comment, save it, restore a deleted file.*

`--log` starts in history mode, walking the commits of a range, or of `HEAD`, as `git log` does;
paths limit the walk to the commits that touch them. A commit navigator below the panes lists one
commit per row by its subject, and beside it shows the selected commit's whole message with its
details: the full hash, the author and dates, the parents, the branches and tags pointing at it;
a line wider than the panel wraps, so the full hash stays whole. The sidebar lists the commit's
files, and the panes show each file's diff against the commit's first parent (a root commit
against the empty tree), both sides read-only: `save` says `read-only: commit`. `/` in the commit
list filters it by subject, author or hash; while nothing matches, the list says `loading…` as
long as more commits remain to load, then `no matching commits`. When git fails to send a later
page of commits, the list ends with `commits not loaded: refresh to retry` and the commit count is
followed by `!` instead of `+`, until `refresh` reads the walk again. `toggle-history` switches an
ordinary review to the history and back, each keeping its place and its unsaved edits. A walk
with no commit prints `mend: no commits`; after `refresh` empties the walk, the panes say
`no commits`.

![mend in history mode: walking commits, a file diff, the filtered list, the review][history-gif]

*History mode: walk the commits, filter them, switch back to the review.*

### Options

| Option | Meaning |
|---|---|
| `--staged`, `--cached` | Compare with the index instead of the working tree |
| `--base <rev>` | Compare `<rev>` instead of `HEAD` |
| `--merge-base` | Use the merge-base of `--base` and `HEAD` as the left side |
| `--untracked` | Include untracked files (not with `--staged`) |
| `--no-index` | Compare two files or directories outside git |
| `--log [<rev-range>]` | Walk the commits of `<rev-range>`, or of `HEAD`, in history mode |
| `--keymap <keymap>` | Use the `vim` or `meld` keymap for this run |
| `--band-style <style>` | Draw the gutter's bands `smooth` or as `blocks` for this run |
| `--clipboard <mode>` | Copy through OSC 52 only (`terminal`) or also to the system (`auto`) |
| `--config <path>` | Read this configuration file instead of the default one |
| `-h`, `--help` | Print help |
| `-V`, `--version` | Print version |

| Exit code | Meaning |
|---|---|
| `0` | Normal quit, or nothing to review (`mend: no changes`) |
| `1` | Runtime error |
| `2` | Usage error |

### Keys

The default keymap is meld; `keymap = "vim"` or `--keymap vim` selects vim. Keys are written in
the notation of the configuration file. A cell with `-` alone means no default key; `` `-` `` is
the minus key. `ctrl+i` is bound only while the kitty keyboard protocol is active. Press `?` to
see every key.

In the vim keymap the editing is vim's own: the normal, insert and visual modes with their
motions, operators and text objects (`hjkl`, `w`, `b`, `dd`, `yy`, `p`, `v`, `i` and so on) are not
mend actions, so they are not rows of the tables below. `:` opens the command line: `w`, `wa`,
`q`, `qa`, `q!`, `qa!`, `wq`, `x`, `wqa`, `xa`, `e`, `help`, and a line number to go to.

#### Review

| Action | Meld | Vim | What it does |
|---|---|---|---|
| `next-change` | `alt+down`, `ctrl+d` | `] c` | next change |
| `previous-change` | `alt+up`, `ctrl+e` | `[ c` | previous change |
| `next-file` | `alt+shift+down` | `] f` | next file |
| `previous-file` | `alt+shift+up` | `[ f` | previous file |
| `focus-left` | - | `ctrl+w h` | focus the region on the left |
| `focus-right` | - | `ctrl+w l` | focus the region on the right |
| `focus-next` | `ctrl+o` | `ctrl+w w` | focus the next region |
| `focus-previous` | `ctrl+shift+o` | `ctrl+w shift+w` | focus the previous region |
| `take-change` | `alt+shift+right` | `d o` | take change from the left |
| `put-change` | `alt+right` | `d p` | put change to the right |
| `toggle-sidebar` | `ctrl+b` | `-` | show or hide the sidebar |
| `restore-file` | `r` | `r` | restore deleted file |
| `discard-recovery` | `x` | `x` | discard recovery copy |
| `show-keys` | `?`, `ctrl+p` | `?` | show keys |
| `filter-files` | `/` | `/` | filter files |
| `next-conflict` | `ctrl+k` | `] n` | next conflict |
| `previous-conflict` | `ctrl+j` | `[ n` | previous conflict |
| `take-both` | `ctrl+u` | `g b` | take both sides |
| `cycle-conflict-side` | `ctrl+t` | `g s` | cycle conflict side |
| `save` | `ctrl+s` | - | save |
| `save-all` | `ctrl+shift+l` | - | save all |
| `refresh` | `ctrl+r`, `f5` | - | refresh |
| `quit` | `ctrl+q` | - | quit |
| `quit-discard` | - | - | quit discarding edits |
| `find` | `ctrl+f` | `/` | find |
| `find-next` | `ctrl+g`, `f3` | `n` | next match |
| `find-previous` | `ctrl+shift+g`, `shift+f3` | `shift+n` | previous match |
| `go-to-line` | `ctrl+i`, `ctrl+l` | - | go to line |
| `undo` | `ctrl+z` | `u` | undo |
| `redo` | `ctrl+shift+z`, `ctrl+y` | `ctrl+r` | redo |

#### Editing

These act in the editable pane. In the vim keymap the editing keys are vim's own
motions and operators (below), so most rows have no vim key.

| Action | Meld | Vim | What it does |
|---|---|---|---|
| `move-up` | `up` | - | cursor up |
| `move-down` | `down` | - | cursor down |
| `move-left` | `left` | - | cursor left |
| `move-right` | `right` | - | cursor right |
| `move-word-left` | `alt+left`, `ctrl+left` | - | word left |
| `move-word-right` | `alt+right`, `ctrl+right` | - | word right |
| `move-line-start` | `home` | - | line start |
| `move-line-end` | `end` | - | line end |
| `move-file-start` | `ctrl+home` | - | file start |
| `move-file-end` | `ctrl+end` | - | file end |
| `move-page-up` | `pageup` | - | page up |
| `move-page-down` | `pagedown` | - | page down |
| `select-up` | `shift+up` | - | select up |
| `select-down` | `shift+down` | - | select down |
| `select-left` | `shift+left` | - | select left |
| `select-right` | `shift+right` | - | select right |
| `select-word-left` | `ctrl+shift+left` | - | select word left |
| `select-word-right` | `ctrl+shift+right` | - | select word right |
| `select-line-start` | `shift+home` | - | select to line start |
| `select-line-end` | `shift+end` | - | select to line end |
| `select-file-start` | `ctrl+shift+home` | - | select to file start |
| `select-file-end` | `ctrl+shift+end` | - | select to file end |
| `select-page-up` | `shift+pageup` | - | select page up |
| `select-page-down` | `shift+pagedown` | - | select page down |
| `select-all` | `ctrl+a` | - | select all |
| `copy` | `ctrl+c` | - | copy |
| `cut` | `ctrl+x` | - | cut |
| `paste` | `ctrl+v` | - | paste |
| `delete-before` | `backspace` | - | delete before cursor |
| `delete-after` | `delete` | - | delete after cursor |
| `delete-word-before` | `ctrl+w` | - | delete word before cursor |
| `new-line` | `enter` | - | new line |
| `indent` | `tab` | - | indent |
| `unindent` | `shift+tab` | - | un-indent |
| `clear-selection` | `esc` | - | clear selection |
| `delete-line` | - | - | delete line |

#### Sidebar

| Action | Meld | Vim | What it does |
|---|---|---|---|
| `sidebar-up` | `k`, `up` | `k`, `up` | select previous file |
| `sidebar-down` | `down`, `j` | `down`, `j` | select next file |
| `sidebar-first` | `g`, `home` | `g`, `home` | select first file |
| `sidebar-last` | `end`, `shift+g` | `end`, `shift+g` | select last file |
| `open-file` | `enter` | `enter` | open file |
| `close-sidebar` | `esc` | `esc` | close floating sidebar |

#### History

The commit list moves, and the message panel scrolls, with the sidebar's keys. `toggle-details`
acts while the commit list or the message panel has focus.

| Action | Meld | Vim | What it does |
|---|---|---|---|
| `toggle-history` | `ctrl+n` | `g l` | show history or review |
| `next-commit` | `ctrl+shift+down` | `] l` | next commit |
| `previous-commit` | `ctrl+shift+up` | `[ l` | previous commit |
| `toggle-navigator` | `ctrl+shift+b` | `_` | show or hide the navigator |
| `toggle-details` | `i` | `i` | show or hide the details |

### Using mend as git difftool

```sh
git config --global difftool.mend.cmd 'mend --no-index "$LOCAL" "$REMOTE"'
git config --global difftool.prompt false
git difftool -t mend        # one file at a time
git difftool -d -t mend     # all files at once, with the sidebar
```

Comparing with the working tree, your edits in the right pane change the real files.

## Configuration

mend reads `$XDG_CONFIG_HOME/mend/config.toml`, by default `~/.config/mend/config.toml`, on every
platform. A missing file means the defaults; an invalid one stops mend with an error naming the
file and line. Command-line flags such as `--keymap` override the file for one run.

| Setting | Default |
|---|---|
| `keymap` | `"meld"` (or `"vim"`) |
| `theme_dark` | `"Monokai Extended"` |
| `theme_light` | `"Monokai Extended Light"` |
| `theme` | unset; one theme for any background, skipping the detection |
| `underline_color` | `"auto"` (`on`, `off`) |
| `gutter_width` | `"auto"` (5 or 3 columns), or 3 to 9 |
| `band_style` | `"smooth"` (or `"blocks"`, half blocks only) |
| `clipboard` | `"auto"`, system clipboard and OSC 52 (`terminal`, OSC 52 only) |
| `key_symbols` | `"auto"`, Mac symbols on a Mac (`mac`, `plain`) |
| `color` | `"auto"` (`truecolor`, `256`, `16`, `none`); `NO_COLOR` wins |
| `indent` | `"auto"`, detected per file (`spaces`, `tabs`) |
| `indent_width` | `2` |
| `tab_width` | `4` |
| `mouse` | `true` |
| `navigator_height` | `33`, the history navigator's percentage of the rows, 20 to 80 |
| `[keys.meld]`, `[keys.vim.<mode>]` | empty |

Key bindings are overridden in `[keys.meld]` and in `[keys.vim.normal]`, `[keys.vim.insert]` and
`[keys.vim.visual]`. Entries map a key to an action name of the key table and are merged over the
built-in tables; the action `"none"` removes a binding. Keys are written as `ctrl+s`,
`alt+shift+right` or, for a sequence, `ctrl+w l`:

```toml
keymap = "meld"

[keys.meld]
"ctrl+n" = "next-change"
"ctrl+d" = "none"
```

## Terminal setup

- **Band style:** the default `band_style = "smooth"` draws the gutter's bands with the Unicode
  13 block characters (sextants and smooth diagonal wedges). iTerm2, kitty, WezTerm, Ghostty and
  foot show them; where they show as broken cells or shift columns, `band_style = "blocks"` (or
  `--band-style blocks`) is the fallback, drawn with half blocks only.
- **iTerm2:** for copying from mend over SSH, enable Settings → General → Selection →
  "Applications in terminal may access clipboard". Option+arrow keys reach mend with Option at
  its default; if they do not in another terminal, set Option to send Esc+ (Meta).
- **Home, End, Page Up, Page Down and forward Delete on a MacBook:** a MacBook types them with
  `fn` and the arrows or Delete, written `fn←`, `fn→`, `fn↑`, `fn↓` and `fn⌫` with
  `key_symbols = "mac"`; they work in iTerm2 as they are. To reach line and file starts and ends
  with the Mac's own `⌘` arrows, add these under iTerm2's Profiles → Keys → Key Mappings, each as
  "Send Escape Sequence":

  | Press | Escape sequence | mend's move |
  |---|---|---|
  | `⌘←` | `[H` | line start |
  | `⌘→` | `[F` | line end |
  | `⌘↑` | `[1;5H` | file start |
  | `⌘↓` | `[1;5F` | file end |
  | `⇧⌘←` | `[1;2H` | select to line start |
  | `⇧⌘→` | `[1;2F` | select to line end |
  | `⇧⌘↑` | `[1;6H` | select to file start |
  | `⇧⌘↓` | `[1;6F` | select to file end |

  iTerm2's "Natural Text Editing" preset maps `⌘→` to `ctrl+e`, which is mend's previous change;
  the mappings above replace it. In Apple's Terminal, Home and End scroll the terminal unless its
  profile sends them to the program.
- **Selecting terminal text** while mend uses the mouse: Option-drag in iTerm2, or Shift-drag in
  most other terminals; or set `mouse = false`.
- **tmux:** add to `~/.tmux.conf`, so that focus changes and copying reach mend and your
  clipboard, and colours stay true:

  ```
  set -g focus-events on
  set -g set-clipboard on
  set -as terminal-features ",xterm*:RGB"
  ```

  Features tmux does not pass on fall back as in a plain terminal. Without the kitty keyboard
  protocol `ctrl+shift+l` arrives as `ctrl+l` (opening the go-to-line prompt, which `esc`
  closes), `ctrl+shift+o` as `ctrl+o`, `ctrl+shift+z` as `ctrl+z` and `ctrl+shift+g` as
  `ctrl+g`. When the terminal does not answer the background colour query, the `theme` setting
  decides, then the `COLORFGBG` variable, and otherwise mend assumes a dark background.

## Development

mend is built test first; [`AGENTS.md`](AGENTS.md) holds the rules and the commands. Besides
Rust, the tests need `python3` (3.10 or later) and `git`: the end-to-end suites in `mend-e2e` run
the real binary in a pseudo-terminal on git repositories made by the scripts in
`scripts/fixtures/`.

The default run checks the unit, integration and screen tests with a small smoke set of the
end-to-end tests; the full run adds every other end-to-end test, which the default run reports as
ignored:

```sh
cargo test --workspace                       # smoke set
cargo test --workspace -- --include-ignored  # full suite
```

To try mend by hand on one of those repositories, from the repository root:

```sh
python3 scripts/fixtures/make.py --list           # the scenarios
python3 scripts/fixtures/make.py conflict /tmp/c  # a merge left unmerged
cargo build -p mend
(cd /tmp/c && "$OLDPWD/target/debug/mend")
```

`MEND_E2E_GALLERY=1 cargo test -p mend-e2e -- --include-ignored` also draws the suites' screens
as pictures in `target/e2e-gallery/index.html`.

The README's animated GIFs are filmed by the end-to-end harness on fixture repositories and live
on their own branch, `demos`, not on `main`. After a change to what mend shows, remake them in
`target/demos/`, then publish them as the single commit of `demos` and run the push the script
prints:

```sh
MEND_DEMOS=1 cargo test -p mend-e2e --test demos -- --include-ignored
scripts/publish-demos.sh
git push --force origin demos
```

## Layout

- [`design/`](design/README.md): the design document and its decision records.
  - [`design/mend.md`](design/mend.md): the design of mend, the place to start reading.
  - [`design/decisions/`](design/decisions/README.md): one `D###.md` file per decision.
- `debug/`: scratch output from development, not tracked.

## Licence

MIT; see [`LICENSE`](LICENSE).

[review-gif]: https://raw.githubusercontent.com/adn770/mend/demos/review.gif
[edit-gif]: https://raw.githubusercontent.com/adn770/mend/demos/edit.gif
[history-gif]: https://raw.githubusercontent.com/adn770/mend/demos/history.gif
[bands-gif]: https://raw.githubusercontent.com/adn770/mend/demos/bands.gif
