# Skills: a design-first, story-driven way of building software with AI agents

These skills hold the method mend was built with: a design written before any code, decided one
question at a time with the project owner; a plan of milestones and stories; and a pipeline of
agents that take each story through strict test-driven development, review and two commits,
while every open question goes back to the owner.

They are a library: nothing loads them by itself. To use them in a project, copy the skills you
want into the project's `.claude/skills/` (or into `~/.claude/skills/` for every project), and the
workflow scripts into a folder you pass to the Workflow tool as `scriptPath`, then set the
project's paths in the first lines of each script.

```sh
mkdir -p <project>/.claude/skills <project>/.claude/workflows
for s in design-interview story-planning agents-directive owner-questions story-pipeline \
         forked-dependency checklists-to-e2e; do
    cp -R skills/$s <project>/.claude/skills/
done
cp skills/workflows/*.js <project>/.claude/workflows/
```

## The skills, in the order a project uses them

| Skill | Use it to |
|---|---|
| [`design-interview`](design-interview/SKILL.md) | Turn an idea into a design document and decision records, one question at a time |
| [`story-planning`](story-planning/SKILL.md) | Cut the design into milestones and stories with acceptance criteria and scenarios |
| [`agents-directive`](agents-directive/SKILL.md) | Write the project's `AGENTS.md`: TDD, roles, evidence, commits, stop and report |
| [`owner-questions`](owner-questions/SKILL.md) | Ask the owner, record each answer, and carry it into the design |
| [`story-pipeline`](story-pipeline/SKILL.md) | Run a story through red, green, review, fix and commit, as the orchestrator |
| [`forked-dependency`](forked-dependency/SKILL.md) | Change a library you depend on through a fork, one reviewable branch per change |
| [`checklists-to-e2e`](checklists-to-e2e/SKILL.md) | Keep manual checklists, then turn what a harness can see into end-to-end tests |

The workflow scripts in [`workflows/`](workflows/) run the pipeline:

- `story.js`: one story from red to commit;
- `story-from-review.js`: a story already green, from review (or only its commit).

## The shape of a project built this way

```
AGENTS.md                       the primary directive for every agent
design/
  <project>.md                  what the system is: purpose, behaviour, architecture
  decisions/README.md           decision template and index
  decisions/D###.md             why: one record per decision, never deleted
  plan/README.md                story template and milestone table
  plan/M#-name/README.md        a milestone: goal, exit criteria, story table with status
  plan/M#-name/S###.md          a story: goal, acceptance criteria, scenarios, scope
debug/pipeline/S###/            evidence of each story (untracked)
scripts/bisect-skip-red.sh      git bisect skips red commits
```

Outside the repository, a questions log (`~/src/plans/<project>-questions-<date>.md`) numbers every
question put to the owner (`Q###`) with its answer.

## Principles that run through all of them

- **The design is the source of truth.** Agents implement exactly what a story and the decisions
  it cites say; anything unspecified becomes a question, never a guess.
- **The owner decides; agents propose.** Every question goes to the owner in plain text, one at a
  time, self-contained, with options and a recommendation. Answers are recorded and cited.
- **Strict TDD with evidence.** A failing test for every acceptance criterion before any code;
  saved red, green and final runs; a red commit and a green commit per story.
- **Separate roles.** Test writer, implementer, four reviewers, fixer, committer: each does one
  thing and may change only what its role allows.
- **Nothing outward without the owner.** No push, no pull request, no edit of the design by an
  agent; unfixed review findings wait for the owner's approval.
- **Small, explicit git.** Explicit paths, no stash, fixes folded into their origin commit with
  `fixup!` while unpublished, history never rewritten once published.

## Settings these skills assume

They keep mend's own conventions; change them per project where they differ.

| Setting | Value used in mend |
|---|---|
| Commit message | GNOME style: `topic: summary` (at most 70 characters), a paragraph at 80 columns |
| Phase trailer | `TDD: red` / `TDD: green`, then `Co-Authored-By: <model> <noreply@anthropic.com>` |
| Evidence | `debug/pipeline/S###/` in the repository, untracked |
| Questions log | `~/src/plans/<project>-questions-<date>.md`, outside the repository |
| Scratch | `~/src/scratch/<project>/` for temporary worktrees and experiments |
| Models | test writer, reviewers and committer on sonnet; implementer and fixer on the main model |
| Outward actions | never push, never open a pull request, unless the owner asks in so many words |
