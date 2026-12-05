---
name: agents-directive
description: Write a project's AGENTS.md, the primary directive every implementing agent obeys - strict red/green/refactor TDD with evidence, five pipeline roles and four review angles, red and green commits with a TDD trailer, git safety rules, stop-and-report and how to ask the owner. Use when setting up a project for agent-driven implementation, or when a lesson from the pipeline must become a rule.
---

# The agents directive

`AGENTS.md` at the repository root is the one file every agent reads first and obeys over its own
habits. Start from [`templates/AGENTS.md`](templates/AGENTS.md) and fill in the placeholders
(`<project>`, the commands, the code standards). Copy
[`scripts/bisect-skip-red.sh`](scripts/bisect-skip-red.sh) to the project's `scripts/` and set its
default command to the project's smoke run.

## What the directive must say

1. **The design is the source of truth**: implement exactly the story and the decisions it cites;
   anything unspecified is a question, never a guess. Agents never edit `design/` or `AGENTS.md`,
   except the committer's status cell.
2. **Before a story**: read the directive, the milestone, the story and its decisions; check the
   dependencies are committed and the tree is clean; stay in scope.
3. **Strict TDD**: a test named `acN_...` for every acceptance criterion, red for the predicted
   reason (a run-time failure, never a compile error), expected values checked against the real
   tool, deterministic tests; minimum code to green; refactor green. Tests that can only fail to
   compile go in the green commit. Manual criteria become checklist items.
4. **Roles**: test writer, implementer, reviewer (four angles: story fidelity, test quality,
   correctness and safety, code quality and architecture), fixer, committer; what each may change.
5. **Findings**: blocker, major, minor; all fixed unless out of scope; unfixed minors wait for the
   owner's approval and are listed in the green commit.
6. **Evidence** under `debug/pipeline/S###/`: red, green, reviews, final, checklist, owner notes.
7. **Commits**: red then green, each with the `TDD` trailer; red verified in a temporary worktree
   outside the repository, never by changing the main tree; messages from a file; explicit paths;
   a separate `plan:` commit for the status.
8. **Git safety**: no `git add -A`, no stash, no `--no-verify`, no push, no pull request, no
   rewriting published history.
9. **Stop and report**, with the list of situations.
10. **Asking the owner**: plain text, one question at a time, self-contained, options with
    trade-offs, a recommendation.
11. **Reporting**: role, what was done, evidence files, counts, open questions.

## Adapting it

- Keep the section numbers stable once agents cite them ("AGENTS.md section 6").
- Language specifics go in sections 3 (the failing placeholder), 5 (commands) and 8 (standards).
- A fork section (7) is needed only when the project changes a library through a fork; see the
  `forked-dependency` skill.
- End-to-end rules belong in section 3's "Always" once the project has a harness; see the
  `checklists-to-e2e` skill.

## Turning lessons into rules

When a pipeline run goes wrong in a way a rule would prevent, the owner amends the directive
(agents never do), and the workflow prompts repeat the rule where the role needs it. Rules mend
gained this way:

- a committer once changed main-tree files to build the red commit: red is now built only in a
  temporary worktree, after a `cmp`-checked backup of the work;
- a story's example output was wrong and copied into a test: the test writer now checks expected
  values against the real tool;
- tests that slept a fixed time were flaky: tests now wait for the condition with a deadline;
- a test read the README to check a sentence: documentation-only criteria are manual, unless the
  owner rules a documented table may be checked against the program;
- an agent could hand-write a well-known format to avoid a dependency: that is a stop instead;
- the end-to-end tests made every run slow: a small smoke set runs at red and green, the full
  suite once per story at the end (see `checklists-to-e2e`).

Commit directive changes on their own, with the topic `docs` or `plan`.
