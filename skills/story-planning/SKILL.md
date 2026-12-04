---
name: story-planning
description: Cut a finished design into milestones and stories that agents can implement one at a time - each story with testable acceptance criteria citing decision records, Given/When/Then scenarios for human readers, dependencies, scope and status - then settle every open question with the owner before work starts. Use after the design interview, when a new feature or fix needs a story, or when the user asks to plan work.
---

# Story planning

The plan lives in `design/plan/`:

- `README.md`: the story template and the table of milestones;
- `M#-name/README.md`: one milestone, its goal, exit criteria and story table with status;
- `M#-name/S###.md`: one story, the unit of work of the pipeline (`story-pipeline` skill).

Templates: [`templates/plan-README.md`](templates/plan-README.md),
[`templates/milestone-README.md`](templates/milestone-README.md),
[`templates/story.md`](templates/story.md).

## Milestones

- Each milestone ends with **something the owner can try**: a foundation that builds, a read-only
  viewer, editing, a release. Number them in order (`M0-foundations`, `M1-...`).
- Exit criteria are checkable: "every story committed", "the suites pass on the Mac and on Linux",
  "the owner tries X in Y".
- A milestone added later (enhancements, fixes, a new mode) gets the next number; a lone fix may
  join an existing "enhancements" milestone instead.

## Stories

Number stories in order across the whole project (`S001`, `S002`, ...); never reuse a number.
A story is small enough for one pipeline run: one behaviour or one module, usually 3 to 10
acceptance criteria.

**Header.** Repository (and branch, for a fork story), crate or module, *Depends on*, the
decisions it implements, the design sections it touches. The first line sends agents to
`AGENTS.md`.

**Goal.** One paragraph: what it delivers and why, naming the decisions.

**Acceptance criteria: the contract.** Numbered `AC1`, `AC2`, ..., each one testable statement
citing the decision (or the owner's question) it comes from:

- State observable behaviour with exact values: the text shown, the exit code, the order, the
  limit. A test writer must be able to write the assertion from the criterion alone.
- One behaviour per criterion; edge cases get their own criterion when the decision names them.
- Mark a criterion **(manual)** when only a person can check it: a real terminal's settings, a
  real keyboard, how something looks, or documentation that only has to say something
  (`**AC4** **(manual)** (D071): ...`). Manual criteria become checklist items, not tests.
- A criterion about tests themselves (a fixture, a harness, a check that the suite passes on a
  second system) is fine when the story is about test infrastructure.

**Scenarios: for humans.** Given/When/Then illustrations of the criteria, so a reader sees the
behaviour in use. They never add behaviour: the criteria are the contract, and each scenario names
the criterion it illustrates.

```markdown
- **Given** a review with two changed files, **when** the user presses `ctrl+down` on the
  last change of the first file, **then** the second file opens on its first change (AC3)
```

**Out of scope.** What this story does not do, and which story does it, so that agents stay
inside the story and reviewers do not ask for more.

**Notes.** Hints that help without prescribing the implementation: prior prototypes, pitfalls
found while designing, APIs worth knowing.

## Dependencies and order

- *Depends on* lists the stories that must be committed first. The pipeline refuses to start a
  story whose dependency is not committed.
- Put a story in the milestone where it is first needed, even if its number is later (mend's S063,
  a fork change found while building the viewer, joined the viewer milestone); say why in the
  milestone README.

## Status

The milestone README's table has a *Status* column: `to do`, `doing`, `done`. The committer sets
`done` in a separate `plan:` commit after a story's green commit; it is the only edit an agent
makes under `design/`.

## The open-questions round

Before the first story runs, read every story as its test writer would and list what it leaves
open: an unstated text, an unclear edge case, two sources that disagree. Settle them with the
owner one question at a time (`owner-questions` skill). Record the answers in the decisions (or
one collecting record of details settled per story), amend the stories to cite them, and keep a
checklist of reviewed stories in the questions log. Only then start the pipeline.

## Stories added later

New work after the plan (a bug found in use, an item deferred during a milestone) follows the
same path: ask the owner the design question first, amend or add the decision record, write the
story with criteria citing that answer, add it to a milestone table, commit the plan (`plan: ...`)
on its own, then run the pipeline.
