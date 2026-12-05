---
name: checklists-to-e2e
description: Keep a story's manual acceptance criteria as owner checklists, build an end-to-end harness that drives the real program (pseudo-terminal, emulator, deterministic fixtures, profiles, styled snapshots), then turn every checklist item the harness can see into an automated test and keep one tracked record of what stays manual. Use when a project's manual checks pile up, when adding an end-to-end layer, or when deciding whether a criterion is manual.
---

# From manual checklists to end-to-end tests

Unit tests prove the parts; the owner's checklists prove the whole program in real use. Most of
a checklist can be automated once a harness drives the real program the way a user's terminal
(or browser, or device) does. What cannot be seen by a harness stays manual, recorded in one
place.

## Manual criteria and checklists

- A story marks a criterion **(manual)** when only a person can check it (see `story-planning`).
- The test writer adds each manual criterion to `debug/pipeline/S###/checklist.md` as an
  unticked item, precise enough to check without reading the code:
  `- [ ] AC8: the README's history paragraph gains one sentence on ...`.
- The orchestrator lists open checklist items when it reports a story; the owner ticks them.

## The harness

Design it with the owner (`design-interview`): it is a decision record of its own. What mend's
harness settled, as a starting point for a terminal program:

- **A separate test crate or package** in the workspace, whose suites run with the rest of the
  tests, so every story checks them.
- **A smoke set and the full suite**, once the end-to-end tests slow the cycle (mend's took over a
  minute): one test per area under one profile runs by default, in a few seconds, and every
  other end-to-end test is marked to be skipped unless asked for (`#[ignore]` and
  `--include-ignored` in Rust). The pipeline runs the smoke set at red and green with the
  story's own tests, and the full suite once at the end; a bisect runs the smoke set and is
  given the full command for a bug only the full suite shows. A test that re-runs its own
  binary to run one sibling test must pass the flag that includes skipped tests.
- **The real binary** in a pseudo-terminal, its output parsed by a real terminal emulator
  library into a grid of cells with styles. The binary is the one the build just made; the
  harness refuses a stale one and says how to rebuild it.
- **Deterministic fixtures** made by small scripts (standard library only): real repositories or
  data sets with fixed authors, dates, bytes and file times, isolated from the user's
  configuration, so that two runs give identical results. The same command lets the owner make
  the fixture by hand for a manual check.
- **A driving API named after the scenarios**: start, press, type, paste, mouse, resize, signal,
  wait for a condition, read the screen, read the clipboard.
- **Waiting, never sleeping**: a test waits for a condition on the screen together with a quiet
  output, with a deadline; on a timeout it fails showing the screen.
- **Profiles** for the environments that matter: each sets the environment variables, the answers
  to the terminal's queries and the keyboard protocol of one real terminal (iTerm2, Apple's
  Terminal, tmux, SSH to Linux, a 16-colour terminal, no colour).
- **Isolation**: every run gets its own home, configuration, state and temporary folders and a
  fixed time zone.
- **Styled snapshots**: text plus a grid of style letters and a legend, so colours and attributes
  are reviewed as text; accepted only after reading them.
- **Pictures for people** (optional): the snapshots drawn into images in a gallery page, for the
  owner's eye.
- **Middle layers for real**: run tmux for real between the harness and the program; simulate
  what cannot run in a test (SSH as an environment, a hang-up as a signal).

## Converting a checklist

1. Gather every manual item of the finished stories into one tracked record
   (`design/plan/M#-checklists/manual-checks.md`), each with its source story and criterion. See
   [`templates/manual-checks.md`](templates/manual-checks.md).
2. Plan a milestone whose stories automate the items by area (keys, colours, tmux, a full review
   in each setup), each story's criteria citing the items it covers.
3. As each story lands, move its items from the manual table to the automated table, naming the
   tests that cover them.
4. What stays manual is what no harness can see: what documentation says, how a picture looks to
   a person, the owner's own keyboard and terminal settings. The owner ticks those once, and again
   only when a later story changes what they check.
5. Later stories that add manual criteria add rows to the same record.
