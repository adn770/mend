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
| [D004](D004.md) | Editable pane: fork edtui and contribute generic features upstream | Accepted |
| [D005](D005.md) | Comparison base: HEAD by default, selectable by flags | Accepted |
| [D006](D006.md) | The index is read-only under `--staged` | Accepted |
| [D007](D007.md) | `--base` and `--staged` combine as revision against index | Accepted |
| [D008](D008.md) | Untracked files are excluded by default | Accepted |
| [D009](D009.md) | Layout: file-list sidebar beside a one-file comparison | Accepted |
| [D010](D010.md) | The file list is flat | Accepted |
| [D011](D011.md) | File status marks are git's one-letter codes, coloured | Accepted |
| [D012](D012.md) | Sidebar visible at start, hidden automatically on narrow terminals | Accepted |
| [D013](D013.md) | Empty side of a change: underline plus gutter band | Accepted |
| [D014](D014.md) | Status area: pane titles and one bottom status line | Accepted |
| [D015](D015.md) | The left pane takes focus, read-only | Accepted |
| [D016](D016.md) | Review keys follow vimdiff and Meld conventions | Accepted |
| [D017](D017.md) | Edits are saved explicitly; unsaved work is confirmed on quit | Accepted |
| [D018](D018.md) | Changes on disk are checked at natural moments, plus a refresh key | Accepted |
| [D019](D019.md) | Deleted files show their old content beside an empty read-only pane | Accepted |
| [D020](D020.md) | Renames are detected as git does and shown as one entry | Accepted |
| [D021](D021.md) | Binary files are listed and shown as a summary | Accepted |
| [D022](D022.md) | Path arguments limit the review, as in `git diff` | Accepted |
| [D023](D023.md) | `--no-index` compares two files outside a git review | Accepted |
| [D024](D024.md) | Syntax highlighting uses syntect, through edtui | Accepted |
| [D025](D025.md) | git is accessed through the `git` command | Accepted |
| [D026](D026.md) | Diffing uses imara-diff with the Histogram algorithm | Accepted |
| [D027](D027.md) | A Cargo workspace with a core library and the application | Accepted |
| [D028](D028.md) | Configuration is a TOML file under `~/.config/mend` | Accepted |
| [D029](D029.md) | The default keymap is meld | Accepted |
| [D030](D030.md) | The colour theme follows the terminal's background | Accepted |
| [D031](D031.md) | Keymap overrides and the remaining settings | Accepted |
| [D032](D032.md) | Testing in three layers, with screen snapshots | Accepted |
