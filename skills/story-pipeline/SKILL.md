---
name: story-pipeline
description: Orchestrate one story at a time through the agent pipeline - test writer (red), implementer (green), four parallel reviewers, fixer, committer - using the workflow scripts, while keeping owner notes, ruling on test upkeep, bringing every open question and unfixed minor finding to the owner, resuming stopped runs, folding fixes into their origin commit, and reporting. Use when the user says "go", "run S0xx", "continue the pipeline", or asks to implement planned stories.
---

# Running the story pipeline

You are the **orchestrator**: the main session that talks with the owner. Agents do the work in
their roles (see the project's `AGENTS.md`); you start them, read their results, take questions
to the owner, record rulings and keep the plan current. You never write production code or tests
yourself, except the test upkeep below, and you are the only one who edits `design/`.

The scripts are in this library's [`workflows/`](../workflows/):

| Script | Runs | Arguments |
|---|---|---|
| `story.js` | red, green, review, fix, commit | `story`, `file`, `greenNote?`, `acceptRed?` |
| `story-from-review.js` | review, fix, commit (or only commit) | `story`, `file`, `commitOnly?` |

Each script holds the project's root and paths in its first lines: set them once per project.
Pass the arguments as a JSON object to the Workflow tool with `scriptPath`.

## One story

1. **Check** the story's dependencies are committed and the tree is clean.
2. **Write `debug/pipeline/S###/owner-notes.md`** with the owner's rulings that led to the story
   (the questions that shaped it), if any.
3. **Start** `story.js` with `{story: "S093", file: "design/plan/M7-release/S093.md"}`. It runs in
   the background; say in one or two lines what was started and what it will do, then wait for
   the notification. Never predict its result.
4. **Read the result** when it arrives. It ends at one of these stages:

| Stage | Meaning | What you do |
|---|---|---|
| `red` with `stop` | the test writer found a question | ask the owner, or rule on test upkeep; record; resume |
| `green` with `stop` | the implementer cannot go on | read why; ask or rule; resume with `greenNote` |
| `fix` with `stop` | the fixer cannot go on | ask or rule; resume |
| `awaiting-owner-approval` | unfixed minor findings | ask the owner, one finding per question |
| `done` | committed | check the commits; verify; report |

5. **Resuming**: call the Workflow tool with the same `scriptPath`, the same arguments and
   `resumeFromRunId`. Finished agents are served from cache up to the first one whose prompt
   changed. To rerun green with a ruling, add `greenNote` (red stays cached). When the red stage
   stopped on something you have settled, pass `acceptRed: true`. When review, fix or commit must
   run again after a ruling, start `story-from-review.js` (it reads the owner notes); after an
   approval of unfixed minors, pass `commitOnly: true` so it only commits.
6. **After `done`**: `git log --oneline -4`, `git status --short`, `git worktree list`. Run the
   whole suite once more if the committer did not. Clean up what agents could not (a leftover
   verify worktree), or give the owner the command if you are not allowed to.
7. **Report** to the owner: what is committed (ids), what it changed in plain words, the test
   counts, what the review changed, what waits for them (manual checklist items), and the next
   decision as one question with a recommendation.

## Questions during a run

Use the `owner-questions` skill: one at a time, numbered, recorded in the log and in the story's
owner notes. Then:

- if the answer changes behaviour, amend the decision record and the story and commit them
  (`plan: ...`) **before** resuming, so agents read the new text;
- for an approved unfixed finding, write it to the owner notes so the committer cites it;
- for a ruling that needs code, write a `TO DO (fixer, test first): ...` line with the tests it
  implies, then run `story-from-review.js` without `commitOnly`.

**Test upkeep** is yours to rule, not the owner's, when it follows mechanically from the story: a
test helper that builds a struct with every field (a new field breaks it), an overlay or snapshot
test that must list what the story adds, a test that asserted right after a pause instead of
waiting. Make the one-line change yourself (or rule that the fixer makes it), record it as
`Test upkeep (orchestrator, not an owner ruling)`, and resume. If the change would weaken what a
test checks, it is a question for the owner.

## Fixes to committed work

- **Before the work is published** (not pushed): fold a fix into the commit that introduced the
  problem: commit it as `fixup! <subject of that commit>` and run
  `GIT_SEQUENCE_EDITOR=true git rebase -i --autosquash <base>`. Keep the red/green split intact.
- **Long after**, or once published: do not rewrite. Ask the owner, then write a new story with
  its own decision amendment; the bug and its fix stay visible in history.

## Environment pitfalls met in mend

- A build tool may not rebuild when only test-only files change; a check that compares a binary's
  age with its sources then fails. Relink deliberately (touch the entry file, then build).
- Two fixtures that each take a process-wide lock in one test deadlock; make such locks reentrant
  per thread.
- A cached-bytecode or build folder left by another run can fail a test that checks "nothing was
  written": snapshot before, compare after.
- In zsh a variable holding a list does not split into words: loop with `bash` or use arrays.
- A safety classifier may refuse broad deletes (`rm -rf`, `git clean`, `checkout -f`): undo your
  own changes precisely (`git apply -R`), and hand the owner the command for the rest.

## Closing a milestone

When the last story of a milestone is committed: run the whole suite, list the manual checks
waiting for the owner, record the milestone done in your memory with its question range, then list
what was deferred during the milestone and ask the owner which to take next.

## Never

- push, open a pull request, or publish, unless the owner asks in so many words; then check what
  would go out (no private paths or data, the right branches) and push only what was named;
- start the next story while a question to the owner is open on the current one;
- treat a task notification as the owner's approval.
