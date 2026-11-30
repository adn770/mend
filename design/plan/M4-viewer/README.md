# M4: Read-only viewer

`mend .` runs in a real terminal and shows a review read-only: sidebar, two highlighted panes with
bands, status line, linked scrolling and quitting.

## Exit criteria

- Screen snapshot tests cover every widget and the layouts of the stories.
- In iTerm2 the owner can run `mend .` on a real repository, move between files and changes, scroll
  both panes together and quit.

Closed by the owner on 2026-11-30 after a first exit check, which brought two fixes: the gutter
bands drawn one row high, and the cursor and focused pane not shown (Q212). Moving between changes
(S050) and sideways scrolling, which needs the cursor movement of S047, are checked with M5; the
owner checks the rest again in depth later.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S036](S036.md) | Command-line parsing, validation, exit codes and start-up messages | S032 | done |
| [S037](S037.md) | Colours: depth detection, palettes, themes, underline support | S032 | done |
| [S038](S038.md) | Sidebar | S021, S037 | done |
| [S063](S063.md) | edtui fork: converting syntax colours with a caller's function | S009 | done |
| [S039](S039.md) | Pane: editor view, line numbers, markers, diff colours, underline | S008, S009, S017, S023, S024, S025, S026, S037, S063 | done |
| [S040](S040.md) | Gutter bands | S029, S037 | done |
| [S041](S041.md) | Status line, find bar, command line and prompts | S035, S037 | done |
| [S042](S042.md) | Summary views and messages | S037 | done |
| [S043](S043.md) | Keys overlay | S033, S037 | done |
| [S044](S044.md) | Screen layout and the narrow-terminal rule | S038, S039, S040, S041 | done |
| [S045](S045.md) | Terminal session: capabilities, set-up, restore on exit, signals and panics | S037 | done |
| [S046](S046.md) | Event loop, start-up state, focus, sidebar navigation, quitting | S013, S014, S024, S036, S042, S044, S045 | done |
| [S049](S049.md) | Linked vertical and horizontal scrolling | S007, S008, S027, S046 | done |
