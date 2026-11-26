# mend: design

mend ([D001]) is a terminal side-by-side diff viewer and editor for reviewing changes, modelled on
the workflow of Meld. This document describes mend as designed: its purpose, behaviour and
architecture. The reasoning behind each choice lives in the decision records it cites.

> Sections marked *Open* are not decided yet. They are filled in as decisions are recorded.

## 1. Purpose

mend lets a developer review the uncommitted changes in a git repository from the terminal,
comparing each file side by side with syntax highlighting, and edit the working copy during the
review, for example to reword a comment, without switching to another tool.

The main use is:

```sh
mend .
```

run at the root of, or anywhere inside, a git working tree.

## 2. Goals

- Side-by-side comparison of the original and changed versions of each file.
- Syntax highlighting in both panes.
- In-place editing of the working-copy side during review.
- Navigation across all changed files in a repository, and across the changes within a file.
- Runs entirely in a terminal, including over SSH.

## 3. Non-goals

- **Three-way merging.** mend compares two sides; it is not a merge tool ([D023]).
- **Comparing folders outside git.** `--no-index` compares two files only ([D023]).
- **Editing the index.** mend writes only working-tree files ([D006]).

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

A key hides and shows the sidebar, giving the panes the full width. Selecting a file in the list
opens its comparison; next/previous-file keys move through the list from the comparison too.

The sidebar is a flat list, one row per file, with paths relative to the repository root and
sorted as git lists them. A path too long for the sidebar is shortened in the middle, keeping its
first component and the file name (`src/…/mod.rs`) ([D010]). Each row starts with git's
one-letter status code, coloured by status: `M` modified, `A` added, `D` deleted, `R` renamed,
`?` untracked ([D011]).

The sidebar is visible at start on terminals at least 120 columns wide, and hidden on narrower
ones, where the toggle key shows it over the comparison instead of beside it and selecting a
file hides it again. The same rule applies when the terminal is resized across the threshold; a
manual toggle holds until the next crossing ([D012]).

Each pane shows its file at its natural line count; neither side is padded. A gutter between the
panes draws each change as a connector band joining a line range on the left to the matching
range on the right. The panes scroll together around a sync point: each pane gets its own scroll
offset, computed from the change map so that matching content meets at the sync point. Line
numbers, the gutter and the connector bands belong to mend's UI, not to the editor widget
([D004]).

When a change has lines on only one side, the band narrows to a single row on the empty side:
the row just above the gap, which is underlined in the change's colour across the whole pane. At
the very start of a file the band alone marks the gap ([D013]).

Each pane's top border names what it shows: the left pane its revision and path
(`HEAD:src/a.rs`), the right pane `working tree` or `index`, followed by `●` while there are
unsaved edits. One status line at the bottom shows the vim editing mode when the vim keymap is in
use, the position in the review (`file 3/12 · change 2/5`), and either the latest message or
short key hints ([D014]).

Focus moves among three regions: the sidebar, the left pane and the right pane. The cursor can
enter the left pane to move, search, select and copy, but not to edit ([D015]).

Review keys follow each keymap's tool: vimdiff conventions in the vim keymap, Meld's own
shortcuts in the meld keymap, with mend's own keys only where the tool has none ([D016]):

| Action | vim keymap | meld keymap |
|---|---|---|
| Next / previous change | `]c` / `[c` | Alt+Down / Alt+Up, Ctrl+D / Ctrl+E |
| Next / previous file | `]f` / `[f` | Ctrl+PageDown / Ctrl+PageUp |
| Move focus | `Ctrl-w h` / `Ctrl-w l`, `Ctrl-w w` | Alt+PageDown / Alt+PageUp |
| Take the change from the left | `do` | Alt+Shift+Left |
| Put the change to the right | `dp` | Alt+Right |

mend enables the kitty keyboard protocol where the terminal supports it, so that keys such as
Ctrl+Shift+Z are distinct; every binding that needs it has a fallback.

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

Only working-tree files are ever edited and saved. Under `--staged` both panes are read-only, and
mend never writes to the index ([D006]).

mend lists the files that differ between the two sides. Untracked files are left out unless
`--untracked` is given, in which case they appear with an empty left pane; ignored files never
appear. `--untracked` cannot be combined with `--staged` ([D008]).

A deleted file opens with its old content in the left pane and an empty, read-only right pane;
mend never recreates a deleted file ([D019]).

Renames are detected as `git diff` detects them, following the user's git configuration. A
renamed file is one entry, `R old/path → new/path`, comparing the old file with the new one;
the new file is editable as usual ([D020]).

Binary files, as git defines them (`.gitattributes` included), are listed like any other file;
opening one shows a read-only summary of its sizes instead of the two panes ([D021]).

Path arguments limit the review as `git diff`'s paths do: relative to the current directory,
files or folders, repeatable. With no path mend reviews the whole repository; `mend .` inside
`src/` reviews only `src/`. The repository is the one containing the current directory; a path
outside it, or running outside a git repository, is an error ([D022]).

`mend --no-index <old> <new>` compares two files, inside or outside a repository, with the same
view and no sidebar: `<old>` read-only on the left, `<new>` editable on the right. This lets mend
serve as a `git difftool`. It cannot be combined with the comparison flags, and folders are not
supported ([D023]).

## 6. Editing model

The working-copy pane is editable. Editing is driven by a keymap chosen in the configuration:
a **vim** keymap (modal: normal, insert and visual modes) or a **meld** keymap (modeless, GUI
conventions: arrows, Shift-select, Ctrl-Z/Ctrl-Y, Ctrl-C/X/V) ([D003]). A keymap is a table from
key sequences to editor actions; users can override individual bindings.

The editable pane is an [edtui] editor widget, used through a fork that adds three generic
features, each contributed upstream: custom actions returned to mend, external control of the
scroll position, and highlight ranges layered over the syntax colours ([D004]). Custom actions
carry mend's own commands, such as copying a change across panes; scroll control lets mend set
each pane's offset around the sync point; layered highlights let the diff colours sit on top of
the syntax colours. Line wrapping is off in the editable pane, so each buffer line takes exactly
one screen row.

The left pane is an edtui widget too, read-only: it uses the same keymap with the editing actions
removed, and receives no paste events ([D015]).

Files are written only by an explicit save: `:w` / `:wa` in the vim keymap, Ctrl+S /
Ctrl+Shift+L in the meld keymap. Unsaved edits stay in memory while the user moves between
files, marked `●` in the sidebar and the pane title; quitting with unsaved edits asks whether to
save all, discard or cancel ([D017]). The vim keymap's `:` commands are typed in a minimal
command line drawn in the status line.

mend checks a file's modification time when the file is shown and before it is saved. A file
without unsaved edits is reloaded silently; for a file with unsaved edits the status line warns,
and saving asks whether to overwrite, reload or cancel. A refresh command (Ctrl+R / F5, or `:e`)
re-reads the whole review, including the list of changed files ([D018]).

### Actions

Every key binding maps to a named action. mend's own actions and their default keys are:

| Action | vim keymap | meld keymap |
|---|---|---|
| `next-change` / `previous-change` | `]c` / `[c` | `alt+down`, `ctrl+d` / `alt+up`, `ctrl+e` |
| `next-file` / `previous-file` | `]f` / `[f` | `ctrl+pagedown` / `ctrl+pageup` |
| `focus-left` / `focus-right` | `ctrl+w h` / `ctrl+w l` | — |
| `focus-next` / `focus-previous` | `ctrl+w w` / `ctrl+w shift+w` | `alt+pagedown` / `alt+pageup` |
| `take-change` | `do` | `alt+shift+left` |
| `put-change` | `dp` | `alt+right` |
| `toggle-sidebar` | `f9` | `f9` |
| `save` / `save-all` | `:w` / `:wa` | `ctrl+s` / `ctrl+shift+l` |
| `refresh` | `:e` | `ctrl+r`, `f5` |
| `quit` | `:q`, `:qa` | `ctrl+q` |
| `quit-discard` | `:q!`, `:qa!` | — |
| `find` | `/` | `ctrl+f` |
| `find-next` / `find-previous` | `n` / `N` | `ctrl+g`, `f3` / `ctrl+shift+g`, `shift+f3` |
| `go-to-line` | `:<n>` | `ctrl+i`, fallback `ctrl+l` |
| `undo` / `redo` | `u` / `ctrl+r` | `ctrl+z` / `ctrl+shift+z`, fallback `ctrl+y` |

vim bindings apply in normal mode; `:` commands are typed in the command line. `quit` asks before
discarding unsaved edits ([D017]); `quit-discard` does not. The editing actions themselves
(motions, insertion, deletion, selection, clipboard) are edtui's, named after its actions.

## 7. Syntax highlighting

Both panes are highlighted by syntect through edtui, with the grammars and themes of the
`two-face` crate, the set `bat` uses ([D024]). Both sides of a comparison use one grammar,
detected from the right side's file name and first line. Diff colours are edtui highlight ranges
layered over the syntax colours, so changed lines keep their highlighting ([D004]).

*Open:* whether a changed line's background can extend past the end of its text to the pane
edge, as in Meld; to be checked in the first prototype.

## 8. Architecture

mend is written in Rust. The terminal UI uses ratatui on the crossterm backend ([D002]); the
comparison view is a custom ratatui widget. The editable pane uses a fork of edtui, pulled in
as a git dependency until its features are released upstream ([D004]).

mend talks to git by running the `git` command and parsing its machine-readable output, so
renames, attributes, configuration and path arguments behave exactly as in git ([D025]). Content
from a revision or the index is read with the repository's filters applied, in the same form as
the working-tree file.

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

## 9. Configuration

mend reads `$XDG_CONFIG_HOME/mend/config.toml`, by default `~/.config/mend/config.toml`, on every
platform. A missing file means the defaults; an invalid one stops mend at start with an error
naming the file, line and problem. Command-line flags such as `--keymap vim|meld` override the
file for one run ([D028]).

The default keymap is **meld**; `keymap = "vim"` or `--keymap vim` selects vim ([D029]).

At start mend asks the terminal for its background colour and uses `theme_dark` (default
Monokai Extended) or `theme_light` (default Monokai Extended Light); `theme` sets one theme for
any background and skips the detection. Without an answer mend assumes a dark background. mend's
own diff colours have a dark and a light set, chosen with the theme ([D030]).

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
| `[keys.meld]`, `[keys.vim.<mode>]` | empty |

The action names are listed in [§6 Actions](#actions).

## 10. Testing

mend is developed test first, and tested in three layers ([D032]):

1. **Unit tests** in `mend-core`: diff, changes, changed words, sync-point mapping, band geometry,
   keymaps and configuration.
2. **Integration tests** of the `git` module against throwaway repositories created with the
   real `git`, isolated from the user's git configuration.
3. **Screen tests** in `mend`: screens rendered with ratatui's `TestBackend` and compared with
   text snapshots using `insta`, reviewed with `cargo insta review`.

## Decisions

| ID | Title |
|---|---|
| [D001] | Tool name: mend |
| [D002] | Implementation language and TUI library: Rust with ratatui |
| [D003] | Configurable editing keymap: vim and meld styles |
| [D004] | Editable pane: fork edtui and contribute generic features upstream |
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
| [D016] | Review keys follow vimdiff and Meld conventions |
| [D017] | Edits are saved explicitly; unsaved work is confirmed on quit |
| [D018] | Changes on disk are checked at natural moments, plus a refresh key |
| [D019] | Deleted files show their old content beside an empty read-only pane |
| [D020] | Renames are detected as git does and shown as one entry |
| [D021] | Binary files are listed and shown as a summary |
| [D022] | Path arguments limit the review, as in `git diff` |
| [D023] | `--no-index` compares two files outside a git review |
| [D024] | Syntax highlighting uses syntect, through edtui |
| [D025] | git is accessed through the `git` command |
| [D026] | Diffing uses imara-diff with the Histogram algorithm |
| [D027] | A Cargo workspace with a core library and the application |
| [D028] | Configuration is a TOML file under `~/.config/mend` |
| [D029] | The default keymap is meld |
| [D030] | The colour theme follows the terminal's background |
| [D031] | Keymap overrides and the remaining settings |
| [D032] | Testing in three layers, with screen snapshots |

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
[edtui]: https://github.com/preiter93/edtui
