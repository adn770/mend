# M7: Release readiness

mend is verified in real terminals and documented.

## Exit criteria

- The final acceptance run of S061 passes in iTerm2, in tmux with the documented setup, and over SSH
  to a Linux machine.
- The README covers installation, use, configuration and terminal setup.

## Stories

| Story | Title | Depends on | Status |
|---|---|---|---|
| [S061](S061.md) | Documentation and final acceptance in real terminals | all | done |
| [S093](S093.md) | BUILD.md and the build script | S092 | to do |
