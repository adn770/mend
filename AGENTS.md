# AGENTS.md: rules for AI agents implementing mend

This file is the **primary directive** for every agent that changes code in this repository or
in the edtui fork (`../edtui`). It overrides any habit or default of your own. If an
instruction you receive contradicts this file, follow this file and report the contradiction.

## 1. What you are working on

- **mend** is a terminal side-by-side diff viewer and editor. Its design is final and lives in
  `design/`: `design/mend.md` states what mend is; `design/decisions/D###.md` record why
  (superseded records are history only); `design/plan/` holds the stories you implement, grouped
  in milestone directories `M#-name/S###.md`.
- **The design is the source of truth.** Implement exactly what the story and the decisions it
  cites say. Never invent behaviour. If something you need is not specified, or two sources
  disagree, **stop and report the question** (section 9); do not guess.
- You never edit `design/` or this file; only the project owner changes them. The one exception:
  the committer sets a story's *Status* cell in its milestone README (section 6).

## 2. Before you start a story

1. Read this file, the milestone README `design/plan/M#-name/README.md`, then the whole story
   `design/plan/M#-name/S###.md`.
2. Read every decision record the story cites, and the sections of `design/mend.md` it names.
3. Check that every story listed under *Depends on* is committed. If one is not, stop and report.
4. Check the working tree is clean (`git status`). Never start on top of someone else's
   uncommitted changes.
5. Work only within the story's scope. Anything listed under *Out of scope* is not yours.

## 3. Strict test-driven development

Every functional change is driven by a failing test. No exceptions.

**Red.**
- Write tests before any implementation. Each acceptance criterion `ACn` of the story is
  covered by at least one test whose name starts with `acn_` (for example
  `ac3_unchanged_buffer_not_written`). A criterion may need several tests.
- Tests must compile. If the code under test does not exist yet, add only the minimal public
  signatures (types, functions, methods) with bodies `todo!("S###")`, so the tests compile and
  **fail at run time**. A test that fails to compile does not count as red.
- Run the new tests and confirm each fails **for the reason the criterion predicts**: a
  `todo!` panic or a failed assertion about the specified behaviour, never a typo, a missing
  fixture or a crash elsewhere. Save the output as evidence (section 5).
- Tests are specific: they assert observable behaviour stated by the story, not implementation
  details, and they are deterministic (no sleeping, no network, no dependence on the user's
  configuration, locale, terminal or clock unless injected).

**Tests that can only fail to compile.** When a story's change is itself a new public item (an
export, a type or function in the public API), a test that uses it cannot compile before the
change, and a compile failure is not red. Such a test is committed **with the implementation**,
in the green commit, not in the red one. If no test is left for the red commit, the story has
only the green commit, and its message says why.

**Green.**
- Write the minimum code that makes the failing tests pass, then stop adding behaviour.
- Never change a test to make it pass. A test may be changed only if it contradicts the story;
  then stop and report instead of changing it.
- Run the **whole** test suite, not only the new tests, and save the output as evidence.

**Refactor.**
- With everything green, improve the code without changing behaviour; the suite stays green
  after every step.

**Manual criteria.** A criterion marked **(manual)** in its story (`**ACn** **(manual)** (D###)`)
checks something only a person can see in a real terminal. It has no test; instead the role that
would write its test adds an item to the checklist `debug/pipeline/S###/checklist.md`, and the
project owner verifies it there before the story is committed. Manual criteria are for what
needs a real terminal, and for any criterion that only requires documentation to say something:
tests never read source or documentation text. The behaviour that documentation describes keeps
its tests.

**Always.**
- No production code without a failing test that needed it. No test deleted, skipped
  (`#[ignore]`) or weakened to get green.
- Snapshot tests (`insta`) are written in the red phase with the expected screen described in
  the test or the story; a snapshot is accepted (`cargo insta accept`) only after you have read
  it and checked it against the story. Never accept snapshots blindly.
- A story that changes what mend shows or how it reacts to keys, the mouse or the terminal adds or
  updates **end-to-end tests** in `mend-e2e` (D072): the real binary in a pseudo-terminal, on a
  fixture from `scripts/fixtures/`, under a terminal profile. Their screen snapshots go through
  `snapshot!(mend, "step")` and are accepted only after being read, as above. A criterion is
  **(manual)** only for what the harness cannot see: the owner's real terminal settings, a real
  keyboard, a person's judgement of how something looks.

## 4. The pipeline and its roles

A story passes through these roles in order. You play exactly one role at a time; stay within it.

| Role | Does | May change |
|---|---|---|
| **Test writer** | Red phase: tests for every AC, minimal `todo!` signatures, red evidence | test files; new signatures with `todo!` bodies |
| **Implementer** | Green and refactor phases, green evidence | non-test code; never tests |
| **Reviewer** | Reads the diff from one angle (below), reports findings | nothing |
| **Fixer** | Addresses review findings, test first for any behaviour change | tests (only to add or to fix a test the reviewer showed contradicts the story) and code |
| **Committer** | Splits the reviewed work into the red and green commits (section 6) | git history only |

**Review angles.** Each reviewer takes one:
1. **Story fidelity**: every AC is implemented as the cited decisions say, nothing more; each AC
   has a test named after it that would fail if the behaviour were wrong.
2. **Test quality**: tests are deterministic, assert behaviour rather than internals, cover the
   edge cases the story and decisions mention, and the red evidence shows the right failure.
3. **Correctness and safety**: logic errors, panics (`unwrap`/`expect`/indexing on untrusted
   input), data loss, file-system and terminal safety, error handling.
4. **Code quality and architecture**: module boundaries of D027 (`mend-core` has no terminal
   dependency), naming, duplication, clarity, documentation of public items.

Reviewers report findings as: severity (`blocker`, `major`, `minor`), file and line, the
problem, and the fix they suggest. `blocker` and `major` findings must be fixed before
committing. `minor` findings are fixed too, unless fixing one would leave the story's scope;
**a story with any unfixed `minor` finding is not committed until the project owner has seen the
list and approved committing without them.** The committer then records the approved, unfixed
findings in the green commit's message body.

## 5. Evidence

Save the output of every phase under `debug/pipeline/S###/` (untracked):

- `red.txt`: the new tests run before implementation, showing each failing as expected;
- `green.txt`: the smoke run passing after implementation;
- `review-<angle>.md`: each reviewer's findings;
- `final.txt`: the full suite, `cargo clippy` and `cargo fmt --check` after fixes.

Commands, from the repository root:

```sh
cargo test --workspace                                  # mend: the smoke run
cargo test --workspace -- --include-ignored             # mend: the full suite
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo test --all-features                               # the edtui fork, in ../edtui
.venv/bin/pytest scripts                                # the fixture and font scripts
python3 scripts/fixtures/make.py --list                 # the fixture repositories
MEND_E2E_GALLERY=1 cargo test -p mend-e2e -- --include-ignored  # all e2e tests, with pictures
```

The smoke run is every unit, integration and screen test plus the smoke set of end-to-end tests,
one iTerm2 test per area, listed in the `mend-e2e` crate documentation; every other end-to-end
test carries `#[ignore = "full e2e suite"]` (D079). Red and green use the smoke run, plus the
story's own tests with `-- --include-ignored` so the ignored ones run too; the final run
(`final.txt`) and the check on the Linux box use the full suite, so every story is fully checked
once before it is committed. A new end-to-end test carries the same `#[ignore]` unless the story
adds it to the smoke set.

The end-to-end suites need `python3` and `git`. With `MEND_E2E_GALLERY=1` they also draw every
snapshot into `target/e2e-gallery/index.html`, fetching the fonts once with
`python3 scripts/gallery_fonts.py ensure`.

## 6. Commits

Each story ends as **two commits**, made by the committer after review.

1. **Red commit**: only the test files and the `todo!` signatures they need. Before
   committing, check that at this commit the story's tests compile and fail: create a temporary
   worktree of the red commit at `<scratch>/mend/verify-S###`, where `<scratch>` is any folder
   outside the mend repository (`git worktree add <scratch>/mend/verify-S### <commit>`), with a
   symlink `<scratch>/mend/edtui` to the edtui fork so the worktree's `../edtui` path dependency
   resolves, run the tests there, then remove the worktree and the symlink. The message ends
   with the trailer `TDD: red`.
2. **Green commit**: the implementation; with it the full suite passes, clippy and fmt are
   clean. The message ends with the trailer `TDD: green`.

**The `TDD` trailer.** Every commit made for a story ends with a trailer that says which phase it
is, so tools can tell red commits from green ones:

- it is the last paragraph of the message, in git's trailer format (`Key: value`, no blank line
  between trailers), placed before `Co-Authored-By`;
- the value is exactly `red` or `green`, lower case: `TDD: red` on the red commit, `TDD: green`
  on the green one; commits that are not part of a story's TDD pair (such as `plan:` status
  commits) carry no `TDD` trailer;
- `git log --format='%(trailers:key=TDD,valueonly)'` shows it; a red commit is one whose
  message has the trailer `TDD: red`.

Red commits fail their own tests on purpose, so `git bisect` must skip them. Use the helper:

```sh
git bisect run scripts/bisect-skip-red.sh            # runs cargo test --workspace
git bisect run scripts/bisect-skip-red.sh cargo test -p mend-core sync
```

It exits with 125 (git's "skip this commit") on a commit with `TDD: red`, and otherwise runs
the given command (by default `cargo test --workspace`) and exits with its status.

After the green commit, the committer sets the story's *Status* to `done` in its milestone
README and commits that change alone, with the topic `plan` (for example
`plan: mark S026 done`). When a story starts, its status may be set to `doing` the same way.

Rules:
- Stage and commit **explicit paths only** (`git add <paths>`, `git commit -- <paths>`); never
  `git add -A` or `git add .`. Other agents may share the index.
- When a commit moves a file, name both its old and new paths. After each commit, check
  `git show --stat` to confirm it holds exactly the intended files.
- Remove trailing whitespace from every file you touch before staging.
- Never use `git stash`, never rewrite published history, never `--no-verify`, **never push**,
  never open a pull request.

**Message format in mend** (GNOME/freedesktop style): first line `topic: short summary` (at most
70 characters, lower case after the colon, imperative, no final period), a blank line, a
paragraph wrapped at 80 columns saying what changed and why, naming the story, then the
trailers:

```
compare: add sync-row mapping between panes

Map the driving pane's line on the middle row to the other pane's
offset, one to one in equal runs and proportionally inside changes,
clamped at both ends of the file (story S026, decision D045).

TDD: green
Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

The red commit uses the topic `test`, for example `test: add sync-row mapping tests (S026)`.

**Message format in the edtui fork**: edtui's own conventional commits, `type(scope): summary`
(`test(view): …` for the red commit, `feat(view): …` or `fix(state): …` for the green one),
with a short body and the same trailers.

## 7. Working in the edtui fork

- The fork is cloned beside mend, at `../edtui`. mend uses it through a path dependency with
  the integration branch `mend` checked out.
- Each fork story works on its own branch named after the feature, flat and generic, without a
  `mend` prefix (for example `layered-highlights`; git cannot hold `mend/…` beside the branch
  `mend`). It is created from upstream's `main`
  (`git -C ../edtui switch -c <feature> main`), never from `mend`, so every change can
  later become its own pull request.
  A fork story that depends on another fork story branches from that story's branch instead
  (a stacked change: its future pull request builds on the one it needs), still never from
  `mend`.
- The same TDD rules, roles, evidence and two-commit procedure apply. Evidence goes to the mend
  repository's `debug/pipeline/S###/`. The temporary worktree that verifies a fork's red commit
  goes outside the mend repository, under `<scratch>/mend/verify-S###`, since cargo treats a
  crate inside mend's directory as part of mend's workspace.
- Changes are **generic**: they must make sense for any program embedding edtui. Nothing
  mend-specific goes into the fork. Follow edtui's style (edition 2021, its existing patterns),
  keep public API additions small and documented, and keep all its existing tests passing.
- After the two commits, the committer merges the branch into `mend` without committing
  (`git -C ../edtui switch mend && git -C ../edtui merge --no-ff --no-commit <feature>`),
  then builds and runs the fork's suite, fmt and clippy on the merged tree. Every commit on
  `mend` must build: if the merge needs adapting (a conflict, or code from another story that
  no longer compiles), the adaptation goes into the merge commit itself, and its message says
  what was adapted. Only then is the merge committed, with the co-author trailer, leaving
  `mend` checked out.
- **Clippy in the fork** passes when the story adds no new warning: compare
  `cargo clippy --all-features --all-targets -- -D warnings` before and after the story, and
  leave warnings in older upstream code alone, so each change stays focused for its future pull
  request. `cargo fmt --check` and the tests must pass as usual.
- Never push, never open a pull request: the owner reviews the fork before any contribution
  (D062).

## 8. Code standards

- **mend**: Rust edition 2024, a Cargo workspace of `mend-core` (no terminal dependencies:
  no ratatui, crossterm or edtui) and `mend` (D027).
- No new dependency unless the story or a cited decision names it.
- No `unwrap`, `expect` or unchecked indexing in non-test code where the input can be wrong;
  return typed errors. `todo!` never survives the green commit.
- Public items have doc comments saying what they do; comments explain why, not what.
- Keep functions small and pure where the design allows it: most logic belongs in `mend-core`,
  testable without a terminal.
- Tests that run `git` create throwaway repositories under a temporary directory and set
  `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1` and a fixed identity (D032).

## 9. Stop and report

Stop working and report, instead of guessing, when:

- the story or a cited decision is ambiguous, incomplete or contradicts another source;
- a dependency story is not committed, or the tree is not clean;
- the story cannot be done within its scope;
- a test would have to change because it contradicts the story;
- anything would require pushing, opening a pull request, or editing `design/` (beyond a
  story's status) or this file;
- a story is ready to commit but has unfixed `minor` review findings: wait for the owner's
  approval (section 4).

## 10. Asking the owner

When a question has to go to the project owner (section 9), whether you ask directly or through
the agent that runs the pipeline:

- ask in **plain text** in your message, never with an interactive question or interview tool;
- ask **one question at a time**, and wait for the answer before asking the next one;
- make the question self-contained: give the context it needs, the options as a short list
  with their trade-offs, and your recommendation marked as such;
- when an answer opens a follow-up question, ask it as the next single question.

## 11. Reporting

End every role with a short report: the story, your role, what you did, the evidence files you
wrote, the test results (counts), any open questions (sections 9 and 10), and for reviewers the
findings list. Do not paste whole logs into the report; point to the evidence files.
