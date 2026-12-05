# mend: design

mend ([D001]) is a terminal side-by-side diff viewer and editor for reviewing changes, modelled on
the workflow of Meld. This document describes mend as designed: its purpose, behaviour and
architecture. The reasoning behind each choice lives in the decision records it cites.

## 1. Purpose

mend lets a developer review the uncommitted changes in a git repository from the terminal,
comparing each file side by side with syntax highlighting, and edit the working tree during the
review, for example to reword a comment, without switching to another tool.

The main use is:

```sh
mend .
```

run at the root of, or anywhere inside, a git working tree.

## 2. Goals

- Side-by-side comparison of the original and changed versions of each file.
- Syntax highlighting in both panes.
- In-place editing of the working-tree side during review.
- Navigation across all changed files in a repository, and across the changes within a file.
- Runs entirely in a terminal, including over SSH.

## 3. Non-goals

- **Three-way merging.** mend compares two sides; conflicts are resolved by editing the result
  beside one version at a time ([D042]).
- **Editing the index.** mend writes only working-tree files ([D006]).
- **Reverting modified or added files.** Only deleted files can be restored from mend ([D041]).

## 4. User interface

mend shows **one file's side-by-side comparison at a time**, with a **file-list sidebar** on its
left listing every file in the review ([D009]):

```
┌ files ──────┬ HEAD:src/a.rs ───────┬──┬ working tree ● ──────┐
│ M src/a.rs  │                      │  │                      │
│ M src/b.rs  │   original           │gu│   editable           │
│ A README.md │   (read-only)        │tt│                      │
│             │                      │er│                      │
└─────────────┴──────────────────────┴──┴──────────────────────┘
 NORMAL  file 1/3 · change 2/5                         saved src/a.rs
```

mend starts on the first file of the sidebar with the right pane focused and the cursor on the
first change. The sidebar lists recovered files first, then unmerged files, then the rest, each
group sorted by path. Each pane has its own line-number column, as wide as the larger file needs
plus one column for the change marker; the gutter holds only the bands. The status line shows the
vim mode, the position (`file i/n · change j/m`, or `conflict j/k` in an unmerged file), then
messages and hints; the find bar, command line and prompts take the whole line while open. A
wheel step scrolls 3 lines ([D061]).

A key hides and shows the sidebar, giving the panes the full width. Selecting a file in the list
opens its comparison; next/previous-file keys move through the list from the comparison too.

The sidebar is a flat list, one row per file, with paths relative to the repository root and sorted
as git lists them. A path too long for the sidebar is shortened in the middle, keeping its first
component and the file name (`src/…/mod.rs`) ([D010]). Each row starts with git's one-letter status
code, coloured by status: `M` modified, `A` added, `D` deleted, `R` renamed, `?` untracked ([D011]),
`T` type change and `C` copy ([D063]), `U` for files with merge conflicts, listed first ([D042]),
and `!` for recovered unsaved edits, listed above everything ([D044]).

The sidebar is visible at start on terminals at least 120 columns wide, and hidden on narrower
ones, where the toggle key shows it over the comparison instead of beside it and selecting a
file hides it again. The same rule applies when the terminal is resized across the threshold; a
manual toggle holds until the next crossing ([D012]).

Each pane shows its file at its natural line count; neither side is padded. A gutter between the
panes draws each change as a connector band joining a line range on the left to the matching
range on the right. The panes scroll together around a sync row, the middle row of the view: the
pane being scrolled decides which of its lines sits there, and the other pane is offset so the
corresponding line sits on the same row. Lines map one to one outside changes and
proportionally inside them; near either end of a file the offsets are clamped ([D045]).
Sideways, both panes share one horizontal offset, so the same columns are always side by side
([D039]). Line
numbers, the gutter and the connector bands belong to mend's UI, not to the editor widget
([D033]). The gutter is 5 columns wide on terminals at least 120 columns wide and 3
columns on narrower ones, unless `gutter_width` fixes it ([D035]).

When a change has lines on only one side, the band narrows to a single row on the empty side:
the row just above the gap, which is underlined in the change's colour across the whole pane. At
the very start of a file the band alone marks the gap ([D013]).

Band edges follow an S curve, so a band leaves and meets each pane level, and each gutter cell
shows the character and two colours that best match the band's shape in it. The `band_style`
setting, or `--band-style` for one run, chooses the characters: `smooth`, the default, uses the
sextants and smooth diagonal wedges of Unicode 13; `blocks` uses half blocks only, for terminals
without them. With colour off both draw shaded half blocks ([D069]).

Each pane's top border names what it shows: the left pane its revision and path
(`HEAD:src/a.rs`), the right pane `working tree` or `index`, followed by `●` while there are
unsaved edits. One status line at the bottom shows the vim editing mode when the vim keymap is in
use, the position in the review (`file 3/12 · change 2/5`), and either the latest message or
short key hints ([D014]).

The right end of the status line always shows how to quit and how to list the keys
(`ctrl+q quit · ctrl+p keys`, or `:q quit · ? keys` in the vim keymap), preceded by hints for
the current context when there is room. The keys overlay lists every action of the active keymap
once, under a topic, with all its keys on one line, including the user's overrides; the topics
flow into as many columns as the screen holds; its border and topic headings take the focused
border's style. Information messages last until the next key
press; errors stay until Esc ([D050]). Keys on screen are written with the Mac's symbols (`⌥⇧↓`,
`⌃D`) where the keyboard is a Mac's, and in the configuration notation otherwise
(`key_symbols`, [D070]); Home, End, Page Up, Page Down and Delete are written as a MacBook types
them, `fn←` `fn→` `fn↑` `fn↓` `fn⌫` ([D071]).

Focus moves among three regions in screen order, sidebar → left pane → right pane, wrapping
around and skipping the sidebar while it is hidden ([D046]). The cursor can enter the left pane
to move, search, select and copy, but not to edit ([D015]).

A **change** is one run of consecutive differing lines. `next-change` and `previous-change` put
the cursor on the first line of the next or previous change, on the sync row, and stop at the
ends of the file with `last change` or `first change`. `take-change` (right pane focused) and
`put-change` (left pane focused) replace the right side's lines of the change under the cursor
with the left side's, as one undo step ([D046]).

The mouse works for the basics: a click focuses a region and places the cursor, a click on a
sidebar row opens that file, the wheel scrolls the pane under the pointer with the other pane
following, and dragging selects text. Taking and putting changes stays on the keyboard;
`mouse = false` leaves the mouse to the terminal ([D037]).

Review keys follow each keymap's tool: vimdiff conventions in the vim keymap, Meld's own
shortcuts in the meld keymap, with mend's own keys only where the tool has none, and none that
needs PageUp, PageDown or a function key ([D036]):

| Action | vim keymap | meld keymap |
|---|---|---|
| Next / previous change | `]c` / `[c` | Alt+Down / Alt+Up, Ctrl+D / Ctrl+E |
| Next / previous file | `]f` / `[f` | Alt+Shift+Down / Alt+Shift+Up |
| Move focus | `Ctrl-w h` / `Ctrl-w l`, `Ctrl-w w` | Ctrl+O / Ctrl+Shift+O |
| Take the change from the left | `do` | Alt+Shift+Right |
| Put the change to the right | `dp` | Alt+Right |
| Toggle the sidebar | `-` | Ctrl+B |

mend works inside tmux. The README documents the tmux options that pass mend's keys, mouse,
focus, colours and clipboard through, and every feature that does not come through falls back as
in a plain terminal ([D060]).

mend enables the kitty keyboard protocol where the terminal supports it, so that keys such as
Ctrl+Shift+Z are distinct; without it, each such binding has a fallback or degrades as [D036] and
[D055] describe, and modifiers are matched exactly. No default binding uses Alt with a letter or
with Tab, so the Option key can keep typing characters on macOS ([D036]).

## 5. Comparison sources

By default mend compares **`HEAD`** (left pane, read-only) with the **working tree** (right pane,
editable): every change since the last commit, staged or not ([D005]). Two independent flags
select other comparisons: `--base <rev>` replaces the left side, `--staged` replaces the right
side with the index ([D007]):

| Command | Left pane | Right pane |
|---|---|---|
| `mend .` | `HEAD` | working tree |
| `mend --staged .` | `HEAD` | index |
| `mend --base <rev> .` | `<rev>` | working tree |
| `mend --base <rev> --staged .` | `<rev>` | index |
| `mend --merge-base --base <rev> .` | merge-base of `<rev>` and `HEAD` | working tree |

`--merge-base`, which requires `--base`, compares against the merge-base of `<rev>` and `HEAD`, as
`git diff --merge-base` does; it combines with `--staged`. When the left side is not `HEAD`, its
pane title shows the name and the resolved commit, such as `main (a1b2c3d)` ([D047]).

Only working-tree files are ever edited and saved. Under `--staged` both panes are read-only, and
mend never writes to the index ([D006]).

mend lists the files that differ between the two sides. Untracked files are left out unless
`--untracked` is given, in which case they appear with an empty left pane; ignored files never
appear. `--untracked` cannot be combined with `--staged` ([D008]).

A deleted file opens with its old content in the left pane and an empty, read-only right pane.
Pressing `r` on its sidebar row restores it from the comparison's base with `git restore
--source=<base> --worktree`, without confirmation, since nothing on disk is overwritten; the
review is then refreshed. Restoring is available only for deleted files and not under
`--staged` ([D041]).

Renames are detected as `git diff` detects them, following the user's git configuration. A
renamed file is one entry, `R old/path → new/path`, comparing the old file with the new one;
the new file is editable as usual ([D020]).

Binary files, as git defines them (`.gitattributes` included), are listed like any other file;
opening one shows a read-only summary of its sizes instead of the two panes ([D021]).

Path arguments limit the review as `git diff`'s paths do: relative to the current directory,
files or folders, repeatable. With no path mend reviews the whole repository; `mend .` inside
`src/` reviews only `src/`. The repository is the one containing the current directory; a path
outside it, or running outside a git repository, is an error ([D022]).

`mend --no-index <old> <new>` compares two files or two directories, inside or outside a
repository, so mend can serve as a `git difftool`, including `git difftool -d` ([D048]). Two
files open without a sidebar, and `/dev/null` stands for an empty side. Two directories are
walked and the files that differ are listed in the sidebar. The left side is read-only. On the
right, a symlink is followed and its target is edited and saved, never the link; a file inside
the system temporary folder is a temporary copy and opens read-only. It cannot be combined
with the comparison flags.

### Conflicts

During a merge, rebase, cherry-pick or revert, files with conflicts are listed first with status
`U` ([D042]). Their right pane is the working-tree file, conflict markers included, and editable
as usual; their left pane shows **ours** by default and can be switched to **theirs** or the
common **ancestor**. Pane titles name the role and the real ref, which matters in a rebase,
where ours is the upstream and theirs is the user's own commit. mend recognises each conflict
block and colours its sections. On the block under the cursor, `take-change` replaces the block
with the left pane's version, `take-both` with ours followed by theirs, and `next-conflict` /
`previous-conflict` move between blocks, with the status line showing `conflict 2/3`. Saving a
file with markers left warns but saves; once none remain, its row shows `✓` until the user stages
it, since mend does not stage files. Under `--staged` an unmerged file shows only a summary.

### Special entries

A mode change is noted in the right pane's title (`mode 644 → 755`); a symlink shows its target
as one read-only line; a submodule shows a read-only summary of its old and new commits, noting
uncommitted changes inside it. mend never changes modes, link targets or submodules ([D038]).

### History mode

`mend --log [<rev-range>] [--] [<path>...]` walks a repository's commits instead of reviewing a
comparison, and `toggle-history` switches a review to the history view and back ([D076]). A
**commit navigator** below the panes holds the commit list, one subject per row, beside the
selected commit's message, whose details (hash, author, dates, parents, refs) sit in a subpanel at
its bottom:

```
┌ files ──────┬ 9a8b7c6:src/a.rs ─────┬──┬ 3f2c1a9:src/a.rs ─────┐
│ M src/a.rs  │  first parent         │gu│  commit               │
│ A src/b.rs  ├ commits ──────────────┴──┴┬ message ─────────────┤
│             │▸fix: wheel scrolls the ke…│ fix: wheel scrolls   │
│             │ add: keys overlay by topic│ the keys overlay     │
│             │                           │──────────────────────│
│             │                           │ commit 3f2c1a9…      │
└─────────────┴───────────────────────────┴──────────────────────┘
 commit 1/240+ · file 1/2 · change 2/5               ⌃Q quit · ⌃P keys
```

The sidebar lists the selected commit's files and the panes show each one against the commit's
first parent, both read-only. Moving through the commit list updates the message at once and the
files and diff once the selection rests; `/` filters the list by subject, author or hash.

### Command line

```
mend [options] [--] [<path>...]
mend --log [<rev-range>] [options] [--] [<path>...]
mend --no-index [options] <old> <new>
```

The options are `--staged` (or `--cached`), `--base <rev>`, `--merge-base`, `--untracked`,
`--log`, `--no-index`, `--keymap vim|meld`, `--config <path>`, `-h`/`--help` and
`-V`/`--version`. mend exits with `0` after a normal quit, `1` on a runtime error and `2` on a usage error; errors found
before the screen opens are printed as one line starting with `mend: `. With nothing to review,
mend prints `mend: no changes` (mentioning untracked files if there are any) and exits with `0`.
It needs a terminal on standard input and output, and below 40×8 it only says
`terminal too small` ([D051]).

## 6. Editing model

The working-tree pane is editable. Editing is driven by a keymap chosen in the configuration:
a **vim** keymap (modal: normal, insert and visual modes) or a **meld** keymap (modeless, GUI
conventions: arrows, Shift-select, Ctrl-Z/Ctrl-Y, Ctrl-C/X/V) ([D003]). A keymap is a table from
key sequences to editor actions; users can override individual bindings.

The editable pane is an [edtui] editor widget, used through a fork whose generic changes are
contributed upstream: layered highlight ranges, an exported `Selection` type, syntax highlighting
that carries its state across lines, redo history cleared by a new edit, a public undo capture, a
revision counter, horizontal scrolling that need not follow the cursor, tab stops with column-based
scrolling, and smartcase search ([D033]). mend sees every key before edtui: sequences bound to
mend's own actions, such as copying a change across panes, are handled by mend, and all other keys
are passed on to edtui unchanged. mend scrolls each pane with edtui's `set_viewport_offset`, moving
that pane's cursor into view as vim does. The meld keymap's Shift-arrow selection, with typing
replacing the selection, is built by mend on edtui's actions. Line wrapping is off in the panes, so
each buffer line takes exactly one screen row.

The left pane is an edtui widget too, read-only: it uses the same keymap with the editing actions
removed, and mend passes it no typed characters or paste events ([D015], [D033]).

Files are written only by an explicit save: `:w` / `:wa` in the vim keymap, Ctrl+S /
Ctrl+Shift+L in the meld keymap. Unsaved edits stay in memory while the user moves between
files, marked `●` in the sidebar and the pane title; quitting with unsaved edits asks whether to
save all, discard or cancel ([D017]). The vim keymap's `:` commands are typed in a minimal
command line drawn in the status line.

Both panes share one clipboard. Copying stores the text in mend's register and sends it to the
system clipboard when there is one and, up to 100 KB, to the terminal through OSC 52, which
reaches the user's own clipboard over SSH. Pasting inside mend reads the system clipboard, or
mend's register without one. A terminal paste is inserted into the focused pane if it is
editable, without changing the clipboard ([D049]). With `clipboard = "terminal"` or `--clipboard
terminal`, mend leaves the system clipboard alone: copies go to the register and through OSC 52,
and paste reads the register ([D073]).

Files keep their form: mend records each file's line-ending style (LF or CRLF), final newline
and UTF-8 byte-order mark when reading it, and writes them back unchanged. An unchanged buffer is
never written. A save writes a temporary file in the same directory, with the original's
permissions, and renames it over the original, so a failed save never leaves a partial file; the
buffer then stays unsaved and the error stays visible. Files that are not valid UTF-8, or that
mix line endings, are shown read-only with a note in the pane title ([D043]).

mend never loses unsaved edits silently. Every 30 seconds, and at once on SIGHUP, SIGTERM or a
crash, it copies each unsaved buffer to `~/.local/state/mend/recovery/` (honouring
`$XDG_STATE_HOME`); the copy is removed once the buffer is saved or discarded. On the next start
in that repository the recovered files are listed first in the sidebar with status `!`, each
comparing the recovered text with the current file, to take across and save or to discard with
`x`. On any exit mend restores the terminal ([D044]).

mend checks a file's modification time when the file is shown and before it is saved. A file
without unsaved edits is reloaded silently; for a file with unsaved edits the status line warns,
and saving asks whether to overwrite, reload or cancel. A refresh command (Ctrl+R / F5, or `:e`)
re-reads the whole review, including the list of changed files ([D018]). A file counts as
changed when its modification time or size differs and its content then does too. A silent
reload keeps the cursor's line and clears that file's undo history. A refresh keeps the selected
file, and an open file that leaves the list stays while it has unsaved edits. mend also refreshes
when the terminal window regains focus, where the terminal reports it ([D058]).

In the meld keymap, editing follows GUI conventions: arrows, Home/End, Shift to select,
Ctrl+A/C/X/V/Z, Ctrl+W to delete the previous word, and moving by word with Alt+Left/Right in the
right pane or Ctrl+Left/Right in both ([D054]).

In the sidebar, arrows or `j`/`k` move, `enter` opens the file, and `r`, `x` and `?` restore,
discard a recovery copy and list the keys. Prompts answer to single letters (`s`/`d`/`c` when
quitting, `o`/`r`/`c` for a file changed on disk), and `enter` alone never loses work. The find
bar opens in the status line, as does the vim command line, which knows `w`, `wa`, `q`, `qa`,
`q!`, `qa!`, `wq`, `x`, `wqa`, `xa`, `e`, `help` and line numbers ([D055]).

In the vim keymap a count before a command repeats it (`3j`, `2dd`, `3]c`); a count inside an
operator is not supported. In the meld keymap undo works a word at a time. Each buffer keeps up
to 100 undo steps and 100 MB of undo history ([D056]).

Indentation follows each file: mend detects whether it is indented with tabs or with spaces, and
how wide a level is, falling back to `indent` and `indent_width` (2). Tab inserts that
indentation, Shift+Tab removes a level, and Backspace in leading spaces deletes back to the
previous indent stop; vim's `>>` and `<<` do the same in normal mode. Tab characters advance to
the next multiple of `tab_width` (4), sideways scrolling counts screen columns, and control
characters show as `^X` ([D057]).

Search works in the focused pane, literally and with smartcase, wrapping at the ends of the
file. In the sidebar, `/` filters the file list by path ([D059]).

### Actions

Every key binding maps to a named action. mend's own actions and their default keys are:

| Action | vim keymap | meld keymap |
|---|---|---|
| `next-change` / `previous-change` | `]c` / `[c` | `alt+down`, `ctrl+d` / `alt+up`, `ctrl+e` |
| `next-file` / `previous-file` | `]f` / `[f` | `alt+shift+down` / `alt+shift+up` |
| `focus-left` / `focus-right` | `ctrl+w h` / `ctrl+w l` | — (`focus-next`/`-previous` reach all) |
| `focus-next` / `focus-previous` | `ctrl+w w` / `ctrl+w shift+w` | `ctrl+o` / `ctrl+shift+o` |
| `take-change` (right pane) | `do` | `alt+shift+right` |
| `put-change` (left pane) | `dp` | `alt+right` |
| `toggle-sidebar` | `-` | `ctrl+b` |
| `restore-file` (sidebar, deleted files) | `r` | `r` |
| `discard-recovery` (sidebar, recovered files) | `x` | `x` |
| `show-keys` | `?` (normal mode, sidebar), `:help` | `ctrl+p`, `?` in the sidebar |
| `filter-files` (sidebar) | `/` | `/` |
| `next-conflict` / `previous-conflict` | `]n` / `[n` | `ctrl+k` / `ctrl+j` |
| `take-both` (conflict block) | `gb` | `ctrl+u` |
| `cycle-conflict-side` | `gs` | `ctrl+t` |
| `save` / `save-all` | `:w` / `:wa` | `ctrl+s` / `ctrl+shift+l` |
| `refresh` | `:e` | `ctrl+r`, `f5` |
| `quit` | `:q`, `:qa` | `ctrl+q` |
| `quit-discard` | `:q!`, `:qa!` | — (`d` in the quit prompt) |
| `find` | `/` | `ctrl+f` |
| `find-next` / `find-previous` | `n` / `N` | `ctrl+g`, `f3` / `ctrl+shift+g`, `shift+f3` |
| `go-to-line` | `:<n>` | `ctrl+i` (kitty protocol only), `ctrl+l` |
| `undo` / `redo` | `u` / `ctrl+r` | `ctrl+z` / `ctrl+shift+z`, fallback `ctrl+y` |

vim bindings apply in normal mode; `:` commands are typed in the command line, where `:wq`, `:x`,
`:wqa` and `:xa` combine `save` or `save-all` with `quit`. Keys for `take-change` and `put-change`
act only in the pane shown; elsewhere they reach the editor ([D046]). `quit` asks before discarding
unsaved edits ([D017]); `quit-discard` does not. The editing actions themselves (motions, insertion,
deletion, selection, clipboard) are edtui's, named after its actions.

## 7. Syntax highlighting

Both panes are highlighted by syntect through edtui, with the grammars and themes of the
`two-face` crate, the set `bat` uses ([D024]). Both sides of a comparison use one grammar,
detected from the right side's file name and first line. Highlighting carries its state from
line to line, so block comments and multi-line strings are coloured correctly; the state at each
line start is cached, and after an edit only the lines from the first changed one down to the
bottom of the view are highlighted again ([D033]).

Diff colours are edtui highlight ranges layered over the syntax colours, so changed lines and
words keep their highlighting ([D033]). A changed line's background spans the whole width of the
pane, as in Meld: mend paints it before edtui draws the text, and edtui's theme sets no
background of its own.

mend adapts to the terminal's colour depth: truecolor, the 256-colour palette, or 16 colours with
the `ansi` syntax theme; `NO_COLOR` or `color = "none"` turns colour off, showing changed lines
in bold and changed words in reverse video. In every mode the separator after a line number marks
changed lines with `~`, `+` or `-`, so changes never depend on colour alone. The default diff
colours avoid a red and green pair ([D053]).

Files with a line longer than 10,000 characters are shown without syntax highlighting, the
word pass is skipped for changes of more than 2,000 words, and files over 20 MB are shown as a
read-only size summary. Files over 1 MB are compared again 100 ms after the last edit instead of
after every edit ([D052]).

## 8. Architecture

mend is written in Rust. The terminal UI uses ratatui on the crossterm backend ([D002]); the
comparison view is a custom ratatui widget. The panes use a fork of edtui, pulled in as a git
dependency until its changes are released upstream ([D033]).

mend talks to git by running the `git` command and parsing its machine-readable output, so
renames, attributes, configuration and path arguments behave exactly as in git ([D034]). The
files under review come from `git diff-index -z --raw --numstat`, which never writes the index
([D064]),
untracked files from `git ls-files`. Each file's content from a revision or the index is read
when the file is first shown, with `git cat-file --filters`, so it is in the same form as the
working-tree file. In a repository without commits the base is the empty tree. git runs with
`--no-optional-locks`, so mend never takes the index lock, never prompts, and is cancelled
after 10 seconds, the file then showing `git timed out`; a pane shows `loading…` while its
content is read.

Changes are computed in process with `imara-diff` and the Histogram algorithm, and recomputed
after edits so that bands and colours follow them. A second pass over the words of each changed
region marks the changed words within lines ([D026]).

mend is a Cargo workspace of two crates ([D027]):

| Crate | Modules | Terminal dependencies |
|---|---|---|
| `mend-core` (library) | `git`, `review`, `compare`, `keymap` | none |
| `mend` (binary) | `cli`, `ui`, `app` | ratatui, crossterm, edtui (fork), syntect |

`git` runs `git` and parses its output; `review` holds the files under review and their saved
state; `compare` holds the diff, the changed words, the sync-point scroll mapping and the band
geometry; `keymap` holds the actions and both keymaps. `cli` parses the command line, `ui` draws
the widgets, and `app` runs the event loop. `mend-core` knows nothing about the terminal, so the
comparison and keymap logic is tested without one.

mend is licensed under MIT ([D040]).

During implementation mend depends on the edtui fork through a path dependency on its local
clone, whose integration branch `mend` collects the reviewed fork changes; no pull request is
opened upstream until mend is implemented and the owner has reviewed the changes ([D062]).

## 9. Configuration

mend reads `$XDG_CONFIG_HOME/mend/config.toml`, by default `~/.config/mend/config.toml`, on every
platform. A missing file means the defaults; an invalid one stops mend at start with an error
naming the file, line and problem. Command-line flags such as `--keymap vim|meld` override the
file for one run ([D028]).

The default keymap is **meld**; `keymap = "vim"` or `--keymap vim` selects vim ([D029]).

At start mend asks the terminal for its background colour and uses `theme_dark` (default Monokai
Extended) or `theme_light` (default Monokai Extended Light); `theme` sets one theme for any
background and skips the detection. Without an answer, the `COLORFGBG` variable decides, and failing
that mend assumes a dark background ([D060]). mend's own diff colours have a dark and a light set,
chosen with the theme ([D030]).

Key bindings are overridden in `[keys.meld]` and `[keys.vim.normal]`, `[keys.vim.insert]`,
`[keys.vim.visual]`. Entries are merged over the built-in tables, and the action `"none"` removes
a binding. Keys are written as `ctrl+s`, `alt+down` or, for a sequence, `ctrl+w l`; actions have
kebab-case names. `underline_color` (`auto`, `on`, `off`) controls coloured underlines; `auto`
uses the terminal's terminfo entry ([D031]).

| Setting | Default |
|---|---|
| `keymap` | `"meld"` |
| `theme_dark` | `"Monokai Extended"` |
| `theme_light` | `"Monokai Extended Light"` |
| `theme` | unset |
| `underline_color` | `"auto"` |
| `gutter_width` | `"auto"` (5 or 3 columns), or 3 to 9 ([D035]) |
| `band_style` | `"smooth"` (sextants and wedges), or `"blocks"` ([D069]) |
| `key_symbols` | `"auto"` (Mac symbols on a Mac), `"mac"` or `"plain"` ([D070]) |
| `color` | `"auto"` (`truecolor`, `256`, `16`, `none`); `NO_COLOR` wins ([D053]) |
| `indent` | `"auto"`, detected per file (`spaces`, `tabs`, [D057]) |
| `indent_width` | `2` |
| `tab_width` | `4` |
| `mouse` | `true` ([D037]) |
| `[keys.meld]`, `[keys.vim.<mode>]` | empty |

The action names are listed in [§6 Actions](#actions).

## 10. Testing

mend is developed test first by AI agents following `AGENTS.md`, story by story from the milestones
of `design/plan/`: tests first (red), implementation (green), review, corrections, and two commits,
the failing tests and then the implementation ([D062]). It is tested in four layers ([D032],
[D072]):

1. **Unit tests** in `mend-core`: diff, changes, changed words, sync-point mapping, band geometry,
   keymaps and configuration.
2. **Integration tests** of the `git` module against throwaway repositories created with the
   real `git`, isolated from the user's git configuration.
3. **Screen tests** in `mend`: screens rendered with ratatui's `TestBackend` and compared with
   text snapshots using `insta`, reviewed with `cargo insta review`.
4. **End-to-end tests** in `mend-e2e`: the real binary in a pseudo-terminal, as a named terminal
   profile would run it, on git repositories made by the scripts in `scripts/fixtures/`, compared
   with snapshots of characters and colours, and drawn as pictures for review on request
   ([D072]). `cargo test --workspace` runs a small smoke set of them, in `iterm2`; the full
   suite runs with `-- --include-ignored`, and once for every story in the pipeline ([D079]).

## Decisions

| ID | Title |
|---|---|
| [D001] | Tool name: mend |
| [D002] | Implementation language and TUI library: Rust with ratatui |
| [D003] | Configurable editing keymap: vim and meld styles |
| [D004] | Editable pane: fork edtui (superseded by D033) |
| [D005] | Comparison base: HEAD by default, selectable by flags |
| [D006] | The index is read-only under `--staged` |
| [D007] | `--base` and `--staged` combine as revision against index |
| [D008] | Untracked files are excluded by default |
| [D009] | Layout: file-list sidebar beside a one-file comparison |
| [D010] | The file list is flat |
| [D011] | File status marks are git's one-letter codes, coloured |
| [D012] | Sidebar visible at start, hidden automatically on narrow terminals |
| [D013] | Empty side of a change: underline plus gutter band |
| [D014] | Status area: pane titles and one bottom status line |
| [D015] | The left pane takes focus, read-only |
| [D016] | Review keys follow vimdiff and Meld conventions (superseded by D036) |
| [D017] | Edits are saved explicitly; unsaved work is confirmed on quit |
| [D018] | Changes on disk are checked at natural moments, plus a refresh key |
| [D019] | Deleted files beside an empty pane (superseded by D041) |
| [D020] | Renames are detected as git does and shown as one entry |
| [D021] | Binary files are listed and shown as a summary |
| [D022] | Path arguments limit the review, as in `git diff` |
| [D023] | `--no-index` compares two files (superseded by D048) |
| [D024] | Syntax highlighting uses syntect, through edtui |
| [D025] | git is accessed through the `git` command (superseded by D034) |
| [D026] | Diffing uses imara-diff with the Histogram algorithm |
| [D027] | A Cargo workspace with a core library and the application |
| [D028] | Configuration is a TOML file under `~/.config/mend` |
| [D029] | The default keymap is meld |
| [D030] | The colour theme follows the terminal's background |
| [D031] | Keymap overrides and the remaining settings |
| [D032] | Testing in three layers, with screen snapshots |
| [D033] | edtui fork scope, revised after prototyping |
| [D034] | git command usage, revised after prototyping |
| [D035] | Gutter width is configurable, adaptive by default |
| [D036] | Review keys revised for laptop keyboards |
| [D037] | Basic mouse support |
| [D038] | Mode changes, symlinks and submodules |
| [D039] | Horizontal scrolling is linked between the panes |
| [D040] | mend is licensed under MIT |
| [D041] | Deleted files can be restored from mend |
| [D042] | Conflict resolution in the two-pane view |
| [D043] | Reading and saving files: line endings, encodings, atomic writes |
| [D044] | Unsaved edits are kept in a recovery folder |
| [D045] | Linked vertical scrolling around the middle row |
| [D046] | Changes, change navigation, taking changes and focus order |
| [D047] | `--merge-base` compares against the merge-base, as in git |
| [D048] | `--no-index` compares two files or two directories, for difftool |
| [D049] | One shared clipboard, copied to the system and through OSC 52 |
| [D050] | Help overlay, quit and help hints, message lifetime |
| [D051] | Command line, exit codes and start-up errors |
| [D052] | Limits for long lines and large files |
| [D053] | Colour depth, `NO_COLOR` and change markers |
| [D054] | Basic editing keys of the meld keymap |
| [D055] | Sidebar, prompt, find and command-line keys |
| [D056] | vim counts, undo steps and undo memory |
| [D057] | Indentation with spaces or tabs, and tab display |
| [D058] | Refresh details and refreshing on focus regained |
| [D059] | Search with smartcase, and filtering the file list |
| [D060] | tmux is supported, with a documented setup |
| [D061] | Start-up state, line numbers, status-line layout, details |
| [D062] | Implementation process: fork workflow, TDD pipeline, commits |
| [D063] | Details settled while writing the implementation stories |
| [D064] | Changed files are listed with `git diff-index`, which never writes the index |
| [D065] | Signals are caught with `signal-hook` |
| [D066] | terminfo is read with the `terminfo` crate |
| [D067] | Dates are shown in local time with the `jiff` crate |
| [D068] | OSC 52 text is base64-encoded with the `base64` crate |
| [D069] | Band style: smooth wedges by default, improved blocks as a fallback |
| [D070] | Keys overlay by topic, in columns, with Mac key symbols |
| [D071] | Keys a MacBook types with fn |
| [D072] | End-to-end tests drive the real binary in a pseudo-terminal |
| [D073] | The clipboard setting: the system's and the terminal's, or the terminal's only |
| [D074] | The owner's manual checklists become end-to-end tests |
| [D075] | The end-to-end suites give the same result on every machine |
| [D076] | History mode: walk the commits of a repository and read each one's diff |
| [D077] | BUILD.md and a build script that clones, checks, refreshes, builds and installs |
| [D078] | Animated GIFs of mend at work, made by the end-to-end harness |
| [D079] | A smoke set of end-to-end tests by default, the full suite on demand |

[D001]: decisions/D001.md
[D002]: decisions/D002.md
[D003]: decisions/D003.md
[D004]: decisions/D004.md
[D005]: decisions/D005.md
[D006]: decisions/D006.md
[D007]: decisions/D007.md
[D008]: decisions/D008.md
[D009]: decisions/D009.md
[D010]: decisions/D010.md
[D011]: decisions/D011.md
[D012]: decisions/D012.md
[D013]: decisions/D013.md
[D014]: decisions/D014.md
[D015]: decisions/D015.md
[D016]: decisions/D016.md
[D017]: decisions/D017.md
[D018]: decisions/D018.md
[D019]: decisions/D019.md
[D020]: decisions/D020.md
[D021]: decisions/D021.md
[D022]: decisions/D022.md
[D023]: decisions/D023.md
[D024]: decisions/D024.md
[D025]: decisions/D025.md
[D026]: decisions/D026.md
[D027]: decisions/D027.md
[D028]: decisions/D028.md
[D029]: decisions/D029.md
[D030]: decisions/D030.md
[D031]: decisions/D031.md
[D032]: decisions/D032.md
[D033]: decisions/D033.md
[D034]: decisions/D034.md
[D035]: decisions/D035.md
[D036]: decisions/D036.md
[D037]: decisions/D037.md
[D038]: decisions/D038.md
[D039]: decisions/D039.md
[D040]: decisions/D040.md
[D041]: decisions/D041.md
[D042]: decisions/D042.md
[D043]: decisions/D043.md
[D044]: decisions/D044.md
[D045]: decisions/D045.md
[D046]: decisions/D046.md
[D047]: decisions/D047.md
[D048]: decisions/D048.md
[D049]: decisions/D049.md
[D050]: decisions/D050.md
[D051]: decisions/D051.md
[D052]: decisions/D052.md
[D053]: decisions/D053.md
[D054]: decisions/D054.md
[D055]: decisions/D055.md
[D056]: decisions/D056.md
[D057]: decisions/D057.md
[D058]: decisions/D058.md
[D059]: decisions/D059.md
[D060]: decisions/D060.md
[D061]: decisions/D061.md
[D062]: decisions/D062.md
[D063]: decisions/D063.md
[D064]: decisions/D064.md
[D065]: decisions/D065.md
[D066]: decisions/D066.md
[D067]: decisions/D067.md
[D068]: decisions/D068.md
[D069]: decisions/D069.md
[D070]: decisions/D070.md
[D071]: decisions/D071.md
[D072]: decisions/D072.md
[D073]: decisions/D073.md
[D074]: decisions/D074.md
[D075]: decisions/D075.md
[D076]: decisions/D076.md
[D077]: decisions/D077.md
[D078]: decisions/D078.md
[D079]: decisions/D079.md
[edtui]: https://github.com/preiter93/edtui
