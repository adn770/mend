# Decision records

One file per decision, named `D###.md` with a zero-padded number assigned in order (`D001.md`,
`D002.md`, ...). Numbers are never reused, and a record is never deleted: a decision that changes
gets a new record, and the old one is marked `Superseded by D###`.

## Template

```markdown
# D###: <short title>

- **Status:** Proposed | Accepted | Superseded by D###
- **Date:** YYYY-MM-DD

## Context

What question had to be answered, and what constrains the answer.

## Options

1. **Option A**: description, pros, cons.
2. **Option B**: ...

## Decision

The option chosen, in one or two sentences.

## Consequences

What follows from it: what it enables, what it rules out, what must be done.
```

## Index

| ID | Title | Status |
|---|---|---|
| [D001](D001.md) | Tool name: mend | Accepted |
| [D002](D002.md) | Implementation language and TUI library: Rust with ratatui | Accepted |
| [D003](D003.md) | Configurable editing keymap: vim and meld styles | Accepted |
| [D004](D004.md) | Editable pane: fork edtui, generic features upstream | Superseded by D033 |
| [D005](D005.md) | Comparison base: HEAD by default, selectable by flags | Accepted |
| [D006](D006.md) | The index is read-only under `--staged` | Accepted |
| [D007](D007.md) | `--base` and `--staged` combine as revision against index | Accepted |
| [D008](D008.md) | Untracked files are excluded by default | Accepted |
| [D009](D009.md) | Layout: file-list sidebar beside a one-file comparison | Accepted |
| [D010](D010.md) | The file list is flat | Accepted |
| [D011](D011.md) | File status marks are git's one-letter codes, coloured | Accepted |
| [D012](D012.md) | Sidebar visible at start, hidden automatically on narrow terminals | Accepted |
| [D013](D013.md) | Empty side of a change: underline plus gutter band | Accepted, amended by D069 |
| [D014](D014.md) | Status area: pane titles and one bottom status line | Accepted |
| [D015](D015.md) | The left pane takes focus, read-only | Accepted |
| [D016](D016.md) | Review keys follow vimdiff and Meld conventions | Superseded by D036 |
| [D017](D017.md) | Edits are saved explicitly; unsaved work is confirmed on quit | Accepted |
| [D018](D018.md) | Changes on disk are checked at natural moments, plus a refresh key | Accepted |
| [D019](D019.md) | Deleted files show their old content beside an empty pane | Superseded by D041 |
| [D020](D020.md) | Renames are detected as git does and shown as one entry | Accepted |
| [D021](D021.md) | Binary files are listed and shown as a summary | Accepted |
| [D022](D022.md) | Path arguments limit the review, as in `git diff` | Accepted |
| [D023](D023.md) | `--no-index` compares two files outside a git review | Superseded by D048 |
| [D024](D024.md) | Syntax highlighting uses syntect, through edtui | Accepted |
| [D025](D025.md) | git is accessed through the `git` command | Superseded by D034 |
| [D026](D026.md) | Diffing uses imara-diff with the Histogram algorithm | Accepted |
| [D027](D027.md) | A Cargo workspace with a core library and the application | Accepted |
| [D028](D028.md) | Configuration is a TOML file under `~/.config/mend` | Accepted |
| [D029](D029.md) | The default keymap is meld | Accepted |
| [D030](D030.md) | The colour theme follows the terminal's background | Accepted |
| [D031](D031.md) | Keymap overrides and the remaining settings | Accepted, amended by D066 |
| [D032](D032.md) | Testing in three layers, with screen snapshots | Accepted, amended by D072 |
| [D033](D033.md) | edtui fork scope, revised after prototyping | Accepted |
| [D034](D034.md) | git command usage, revised after prototyping | Accepted, amended by D064 |
| [D035](D035.md) | Gutter width is configurable, adaptive by default | Accepted, amended by D069 |
| [D036](D036.md) | Review keys revised for laptop keyboards | Accepted |
| [D037](D037.md) | Basic mouse support | Accepted |
| [D038](D038.md) | Mode changes, symlinks and submodules | Accepted |
| [D039](D039.md) | Horizontal scrolling is linked between the panes | Accepted |
| [D040](D040.md) | mend is licensed under MIT | Accepted |
| [D041](D041.md) | Deleted files can be restored from mend | Accepted |
| [D042](D042.md) | Conflict resolution in the two-pane view | Accepted |
| [D043](D043.md) | Reading and saving files: line endings, encodings, atomic writes | Accepted |
| [D044](D044.md) | Unsaved edits are kept in a recovery folder | Accepted, amended by D065, D067 |
| [D045](D045.md) | Linked vertical scrolling around the middle row | Accepted |
| [D046](D046.md) | Changes, change navigation, taking changes and focus order | Accepted |
| [D047](D047.md) | `--merge-base` compares against the merge-base, as in git | Accepted |
| [D048](D048.md) | `--no-index` compares two files or two directories, for difftool | Accepted |
| [D049](D049.md) | One shared clipboard, copied to the system and through OSC 52 | Accepted, amended by D068, D073 |
| [D050](D050.md) | Help overlay, quit and help hints, message lifetime | Accepted, amended by D070 |
| [D051](D051.md) | Command line, exit codes and start-up errors | Accepted |
| [D052](D052.md) | Limits for long lines and large files | Accepted |
| [D053](D053.md) | Colour depth, `NO_COLOR` and change markers | Accepted |
| [D054](D054.md) | Basic editing keys of the meld keymap | Accepted |
| [D055](D055.md) | Sidebar, prompt, find and command-line keys | Accepted |
| [D056](D056.md) | vim counts, undo steps and undo memory | Accepted |
| [D057](D057.md) | Indentation with spaces or tabs, and tab display | Accepted |
| [D058](D058.md) | Refresh details and refreshing on focus regained | Accepted |
| [D059](D059.md) | Search with smartcase, and filtering the file list | Accepted |
| [D060](D060.md) | tmux is supported, with a documented setup | Accepted |
| [D061](D061.md) | Start-up state, line numbers, status-line layout, details | Accepted |
| [D062](D062.md) | Implementation process: fork workflow, TDD pipeline, commits | Accepted |
| [D063](D063.md) | Details settled while writing the implementation stories | Accepted, amended by D069, D070 |
| [D064](D064.md) | Changed files are listed with `git diff-index`, which never writes the index | Accepted |
| [D065](D065.md) | Signals are caught with `signal-hook` | Accepted |
| [D066](D066.md) | terminfo is read with the `terminfo` crate | Accepted |
| [D067](D067.md) | Dates are shown in local time with the `jiff` crate | Accepted |
| [D068](D068.md) | OSC 52 text is base64-encoded with the `base64` crate | Accepted |
| [D069](D069.md) | Band style: smooth wedges by default, improved blocks as a fallback | Accepted |
| [D070](D070.md) | Keys overlay by topic, in columns, with Mac key symbols | Accepted, amended by D071 |
| [D071](D071.md) | Keys a MacBook types with fn | Accepted |
| [D072](D072.md) | End-to-end tests drive the real binary in a pseudo-terminal | Accepted, amended by D074, D075, D079 |
| [D073](D073.md) | The clipboard setting: the system's and the terminal's, or the terminal's only | Accepted |
| [D074](D074.md) | The owner's manual checklists become end-to-end tests | Accepted |
| [D075](D075.md) | The end-to-end suites give the same result on every machine | Accepted |
| [D076](D076.md) | History mode: walk the commits of a repository and read each one's diff | Accepted |
| [D077](D077.md) | BUILD.md and a build script that clones, checks, refreshes, builds and installs | Accepted |
| [D078](D078.md) | Animated GIFs of mend at work, made by the end-to-end harness | Accepted |
| [D079](D079.md) | A smoke set of end-to-end tests by default, the full suite on demand | Accepted |
