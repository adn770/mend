# M4: Read-only viewer

`mend .` runs in a real terminal and shows a review read-only: sidebar, two highlighted panes with
bands, status line, linked scrolling and quitting.

## Exit criteria

- Screen snapshot tests cover every widget and the layouts of the stories.
- In iTerm2 the owner can run `mend .` on a real repository, move between files and changes, scroll
  both panes together and quit.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S036](S036.md) | Command-line parsing, validation, exit codes and start-up messages | S032 | done |
| [S037](S037.md) | Colours: depth detection, palettes, themes, underline support | S032 | done |
| [S038](S038.md) | Sidebar | S021, S037 | done |
| [S063](S063.md) | edtui fork: converting syntax colours with a caller's function | S009 | todo |
| [S039](S039.md) | Pane: editor view, line numbers, markers, diff colours, underline | S008, S009, S017, S023, S024, S025, S026, S037, S063 | todo |
| [S040](S040.md) | Gutter bands | S029, S037 | todo |
| [S041](S041.md) | Status line, find bar, command line and prompts | S035, S037 | todo |
| [S042](S042.md) | Summary views and messages | S037 | todo |
| [S043](S043.md) | Keys overlay | S033, S037 | todo |
| [S044](S044.md) | Screen layout and the narrow-terminal rule | S038, S039, S040, S041 | todo |
| [S045](S045.md) | Terminal session: capabilities, set-up, restore on exit, signals and panics | S037 | todo |
| [S046](S046.md) | Event loop, start-up state, focus, sidebar navigation, quitting | S013, S014, S024, S036, S042, S044, S045 | todo |
| [S049](S049.md) | Linked vertical and horizontal scrolling | S007, S008, S027, S046 | todo |
