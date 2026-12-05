# AGENTS.md: rules for AI agents implementing <project>

This file is the **primary directive** for every agent that changes code in this repository
(and in the fork `../<fork>`, if the project has one). It overrides any habit or default of your
own. If an instruction you receive contradicts this file, follow this file and report the
contradiction.

## 1. What you are working on

- **<project>** is <one sentence>. Its design is final and lives in `design/`:
  `design/<project>.md` states what it is; `design/decisions/D###.md` record why (superseded
  records are history only); `design/plan/` holds the stories you implement, grouped in milestone
  directories `M#-name/S###.md`.
- **The design is the source of truth.** Implement exactly what the story and the decisions it
  cites say. Never invent behaviour. If something you need is not specified, or two sources
  disagree, **stop and report the question** (section 9); do not guess.
- You never edit `design/` or this file; only the project owner changes them. The one exception:
  the committer sets a story's *Status* cell in its milestone README (section 6).
- If a file `debug/pipeline/S###/owner-notes.md` exists for your story, read it: it records the
  owner's rulings for this story. Reviewers do not raise them again, and the committer states
  them in the green commit's message.

## 2. Before you start a story

1. Read this file, the milestone README `design/plan/M#-name/README.md`, then the whole story
   `design/plan/M#-name/S###.md`.
2. Read every decision record the story cites, and the sections of `design/<project>.md` it
   names.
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
  signatures (types, functions, methods) with bodies that fail at run time
  (`todo!("S###")` in Rust, `raise NotImplementedError("S###")` in Python), so the tests compile
  and **fail at run time**. A test that fails to compile does not count as red.
- Run the new tests and confirm each fails **for the reason the criterion predicts**: a
  `todo!` panic or a failed assertion about the specified behaviour, never a typo, a missing
  fixture or a crash elsewhere. Save the output as evidence (section 5).
- Check every expected value against reality: run the real tool (git, the terminal sequence, the
  library) to confirm any external output a test expects, and recount lengths and columns in
  expected data. A story's example can be wrong; then report it instead of copying it.
- Tests are specific: they assert observable behaviour stated by the story, not implementation
  details, and they are deterministic (no fixed sleeps, no network, no dependence on the user's
  configuration, locale, terminal or clock unless injected). A test that waits for something
  polls for it with a deadline; it never asserts right after a fixed pause.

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
checks something only a person can see. It has no test; instead the role that would write its
test adds an item to the checklist `debug/pipeline/S###/checklist.md`, and the project owner
verifies it there. Manual criteria are for what needs a real terminal, device or person's
judgement, and for any criterion that only requires documentation to say something: tests never
read source or documentation text, unless the owner rules otherwise for a story (for example a
documented table checked against the program's real options). The behaviour that documentation
describes keeps its tests.

**Always.**
- No production code without a failing test that needed it. No test deleted, skipped or weakened
  to get green.
- Snapshot tests are written in the red phase with the expected output described in the test or
  the story; a snapshot is accepted only after you have read it and checked it against the story.
  Never accept snapshots blindly.
- A story that changes what the program shows or how it reacts to input adds or updates
  **end-to-end tests** that drive the real program. A criterion is **(manual)** only for what the
  harness cannot see.

## 4. The pipeline and its roles

A story passes through these roles in order. You play exactly one role at a time; stay within it.

| Role | Does | May change |
|---|---|---|
| **Test writer** | Red phase: tests for every AC, minimal failing signatures, red evidence | test files; new signatures with failing bodies |
| **Implementer** | Green and refactor phases, green evidence | non-test code; never tests |
| **Reviewer** | Reads the diff from one angle (below), reports findings | nothing |
| **Fixer** | Addresses review findings, test first for any behaviour change | tests (only to add, or to fix one the reviewer showed contradicts the story) and code |
| **Committer** | Splits the reviewed work into the red and green commits (section 6) | git history only |

**Review angles.** Each reviewer takes one:
1. **Story fidelity**: every AC is implemented as the cited decisions say, nothing more; each AC
   has a test named after it that would fail if the behaviour were wrong.
2. **Test quality**: tests are deterministic, assert behaviour rather than internals, cover the
   edge cases the story and decisions mention, and the red evidence shows the right failure.
3. **Correctness and safety**: logic errors, panics or crashes on untrusted input, data loss,
   file-system and terminal safety, error handling.
4. **Code quality and architecture**: the module boundaries of the design, naming, duplication,
   clarity, documentation of public items. A dependency added that no story or decision names is
   a blocker.

Reviewers report findings as: severity (`blocker`, `major`, `minor`), file and line, the
problem, and the fix they suggest. `blocker` and `major` findings must be fixed before
committing. `minor` findings are fixed too, unless fixing one would leave the story's scope;
**a story with any unfixed `minor` finding is not committed until the project owner has seen the
list and approved committing without them.** The committer then records the approved, unfixed
findings in the green commit's message body.

## 5. Evidence

Save the output of every phase under `debug/pipeline/S###/` (untracked):

- `red.txt`: the new tests run before implementation, showing each failing as expected;
- `green.txt`: the smoke run passing after implementation, with the story's own tests;
- `review-<angle>.md`: each reviewer's findings;
- `final.txt`: the full suite, the linter and the formatter check after fixes;
- `checklist.md`: the manual items, if any;
- `owner-notes.md`: the owner's rulings, written by the orchestrator.

Commands, from the repository root:

```sh
<smoke run>                   # e.g. cargo test --workspace
<full suite>                  # e.g. cargo test --workspace -- --include-ignored
<linter, warnings as errors>  # e.g. cargo clippy --workspace --all-targets -- -D warnings
<formatter check>             # e.g. cargo fmt --all -- --check
<script tests>                # e.g. .venv/bin/pytest scripts
```

The smoke run is every fast test plus a small set of end-to-end tests, one per area; every other
end-to-end test is marked to be skipped by default (e.g. `#[ignore = "full e2e suite"]`). Red and
green use the smoke run, plus the story's own tests with the skipped ones included; `final.txt`
uses the full suite, so every story is fully checked once before it is committed. A new
end-to-end test is skipped by default unless the story adds it to the smoke set. Until the
project has slow tests, the smoke run and the full suite are the same command.

## 6. Commits

Each story ends as **two commits**, made by the committer after review.

1. **Red commit**: only the test files and the failing signatures they need. Before
   committing, check that at this commit the story's tests compile and fail: create a temporary
   worktree of the red commit outside the repository
   (`git worktree add ~/src/scratch/<project>/verify-S### <commit>`), with symlinks for any
   sibling path dependency, run the tests there, then remove the worktree. **Never stub, modify
   or delete files in the main working tree to build the red commit**: first copy every modified
   and untracked file to `debug/pipeline/S###/green-backup/` and check each copy with `cmp`. The
   message ends with the trailer `TDD: red`.
2. **Green commit**: the implementation; with it the full suite passes, the linter and formatter
   are clean. The message ends with the trailer `TDD: green`.

Write each message to a file under `debug/pipeline/S###/` and commit with
`git commit -F <file> -- <paths>`; after each commit check `git log -1` and `git show --stat`.

**The `TDD` trailer.** Every commit made for a story ends with a trailer that says which phase it
is:

- it is the last paragraph of the message, in git's trailer format (`Key: value`, no blank line
  between trailers), placed before `Co-Authored-By`;
- the value is exactly `red` or `green`, lower case; commits that are not part of a story's TDD
  pair (such as `plan:` status commits) carry no `TDD` trailer;
- `git log --format='%(trailers:key=TDD,valueonly)'` shows it.

Red commits fail their own tests on purpose, so `git bisect` must skip them:

```sh
git bisect run scripts/bisect-skip-red.sh            # runs the smoke run
git bisect run scripts/bisect-skip-red.sh <command>  # runs <command>
```

After the green commit, the committer sets the story's *Status* to `done` in its milestone
README and commits that change alone, with the topic `plan` (for example
`plan: mark S026 done`).

Rules:
- Stage and commit **explicit paths only** (`git add <paths>`, `git commit -- <paths>`); never
  `git add -A` or `git add .`. Other agents may share the index.
- When a commit moves a file, name both its old and new paths.
- Remove trailing whitespace from every file you touch before staging.
- Never use `git stash`, never rewrite published history, never `--no-verify`, **never push**,
  never open a pull request.

**Message format** (GNOME/freedesktop style): first line `topic: short summary` (at most 70
characters, lower case after the colon, imperative, no final period), a blank line, a paragraph
wrapped at 80 columns saying what changed and why, naming the story, then the trailers:

```
compare: add sync-row mapping between panes

Map the driving pane's line on the middle row to the other pane's
offset, one to one in equal runs and proportionally inside changes,
clamped at both ends of the file (story S026, decision D045).

TDD: green
Co-Authored-By: <model name> <noreply@anthropic.com>
```

The red commit uses the topic `test`, for example `test: add sync-row mapping tests (S026)`.

## 7. Working in a fork

If the project changes a library through a fork, follow the `forked-dependency` skill: one
feature branch per change from upstream's `main`, the same TDD and commits, merged into the
integration branch without a fast-forward, nothing mentioning <project> in the fork, never pushed
by an agent.

## 8. Code standards

- <language, edition, workspace layout, and the boundary rules of the design>.
- **No new dependency** unless the story or a cited decision names it; never hand-write a
  well-known algorithm or format (a hash, a parser) to avoid one: stop and ask instead.
- No unchecked failure in non-test code where the input can be wrong; return typed errors.
  Placeholders (`todo!`) never survive the green commit.
- Public items have doc comments saying what they do; comments explain why, not what.
- Keep functions small and pure where the design allows; most logic belongs in the layer that can
  be tested without a terminal, network or device.
- Tests that need external state (a git repository, a folder, an environment variable) create it
  in a temporary directory with a fixed configuration, and restore what they change.

## 9. Stop and report

Stop working and report, instead of guessing, when:

- the story or a cited decision is ambiguous, incomplete or contradicts another source;
- a dependency story is not committed, or the tree is not clean;
- the story cannot be done within its scope;
- a test would have to change because it contradicts the story;
- the work needs a dependency no story or decision names;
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
