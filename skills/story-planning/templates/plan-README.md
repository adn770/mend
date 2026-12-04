# Implementation plan

The stories that implement <project>, grouped into milestones. Each milestone is a directory
`M#-name/` with a README stating its goal and exit criteria, and one file per story `S###.md`;
each milestone ends with something the owner can try. Each story is a unit of work for the
implementation pipeline: tests first (red), implementation (green), review, corrections, and two
commits. Agents follow [`AGENTS.md`](../../AGENTS.md).

## Story template

```markdown
# S###: <title>

> **Read [`AGENTS.md`](../../../AGENTS.md) first.** It is the primary directive for this story.

- **Repository:** <project> | <fork> (`../<fork>`, branch `<feature>`)
- **Crate / module:** e.g. `<project>-core::compare`
- **Depends on:** S###, S###
- **Decisions:** D###, D###
- **Design sections:** `design/<project>.md` §n

## Goal

One paragraph: what this story delivers and why.

## Acceptance criteria

1. **AC1** (D###): a testable statement.
2. **AC2** (D###, owner Q###): …
3. **AC3** **(manual)** (D###): what only a person can check, and where.

## Scenarios

Given/When/Then illustrations of the criteria, for human readers. The criteria above are the
contract; a scenario never adds behaviour of its own.

- **Given** …, **when** …, **then** … (AC1)
- **Given** …, **when** …, **then** … (AC2)

## Out of scope

- What this story does not do, and which story does it.

## Notes

Hints that help without prescribing the implementation: existing prototypes, pitfalls found
during design, relevant APIs.
```

## Milestones

Done in order; a story may start once the stories it depends on are committed. Status lives in
each milestone's README: `to do`, `doing`, `done` (committed).

| Milestone | Goal | Stories |
|---|---|---|
| [M0-foundations](M0-foundations/README.md) | Foundations | S001 |
