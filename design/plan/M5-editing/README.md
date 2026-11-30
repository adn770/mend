# M5: Editing

The right pane can be edited in both keymaps: typing, selection, indentation, taking changes, saving
safely, copying and recovering unsaved edits.

## Exit criteria

- Tests cover editing, undo steps, saving and recovery as the stories specify.
- In iTerm2 the owner can reword a comment, take a change back, save and quit with both keymaps.

Checked and closed by the owner on 2026-11-30: everything in M5 works in iTerm2.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S047](S047.md) | Editing: key forwarding, read-only panes, meld selection, undo steps | S005, S006, S034, S046 | done |
| [S048](S048.md) | Indentation editing | S023, S047 | done |
| [S050](S050.md) | Change navigation and taking changes | S028, S047, S049 | done |
| [S051](S051.md) | Saving, disk checks and their prompts | S018, S019, S047 | done |
| [S052](S052.md) | Recovery copies: writing, offering, discarding | S020, S051 | done |
| [S054](S054.md) | Clipboard | S047 | done |
| [S064](S064.md) | edtui fork: display columns of a line, for callers | S008 | done |
| [S065](S065.md) | Linked scrolling counts screen columns | S049, S064 | done |
