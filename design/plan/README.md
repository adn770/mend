# Implementation plan

The stories that implement mend, grouped into milestones. Each milestone is a directory `M#-name/`
with a README stating its goal and exit criteria, and one file per story `S###.md`; each milestone
ends with something the owner can try. Each story is a unit of work for the implementation pipeline
of [D062]: tests first (red), implementation (green), review, corrections, and two commits. Agents
follow [`AGENTS.md`](../../AGENTS.md).

## Story template

```markdown
# S###: <title>

> **Read [`AGENTS.md`](../../../AGENTS.md) first.** It is the primary directive for this story.

- **Repository:** mend | edtui fork (`../edtui`, branch `<feature>`)
- **Crate / module:** e.g. `mend-core::compare`
- **Depends on:** S###, S###
- **Decisions:** D###, D###
- **Design sections:** `design/mend.md` §n

## Goal

One paragraph: what this story delivers and why.

## Acceptance criteria

1. **AC1** (D###): a testable statement.
2. **AC2** (D###): …

## Scenarios

Given/When/Then illustrations of the criteria, for human readers. The criteria above are the
contract; a scenario never adds behaviour of its own.

- **Given** …, **when** …, **then** … (AC1)

## Out of scope

- What this story does not do, and which story does it.

## Notes

Hints that help without prescribing the implementation: existing prototypes, pitfalls found
during design, relevant APIs.
```

## Milestones

Done in order; a story may start once the stories it depends on are committed. Status lives in
each milestone's README: `todo`, `doing`, `done` (committed).

| Milestone | Goal | Stories |
|---|---|---|
| [M0-foundations](M0-foundations/README.md) | Foundations | S001 |
| [M1-edtui-fork](M1-edtui-fork/README.md) | edtui fork | S002–S010 (9) |
| [M2-core-git-files](M2-core-git-files/README.md) | Core: git and files | S011–S024 (14) |
| [M3-core-compare-keys](M3-core-compare-keys/README.md) | Core: comparison, keys and configuration | S025–S035 (11) |
| [M4-viewer](M4-viewer/README.md) | Read-only viewer | S036–S046, S049, S063 (13) |
| [M5-editing](M5-editing/README.md) | Editing | S047, S048, S050–S052, S054, S064, S065 (8) |
| [M6-review-workflow](M6-review-workflow/README.md) | Review workflow | S053, S055–S060 (7) |
| [M7-release](M7-release/README.md) | Release readiness | S061 |
| [M8-enhancements](M8-enhancements/README.md) | Enhancements deferred from the release | S062, S066–S068 (4) |
| [M9-e2e](M9-e2e/README.md) | End-to-end tests | S069–S075 (7) |
| [M10-checklists](M10-checklists/README.md) | The owner's checklists as end-to-end tests | S076–S082 (7) |
| [M11-history](M11-history/README.md) | History mode | S083–S089 (7) |
| [M12-showcase](M12-showcase/README.md) | Animated GIFs in the README | S095–S096 (2) |

S049 (linked scrolling) belongs to M4 so that the viewer scrolls both panes from the start. S063, an
edtui fork change found while building the pane, belongs to M4 because S039 needs it. S064 (an
edtui fork change) and S065 make S049's shared-column check count screen columns; they belong to
M5 so that M4 can close.

[D062]: ../decisions/D062.md
