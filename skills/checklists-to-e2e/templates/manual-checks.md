# Manual checks: what is automated and what the owner checks

Every item of the owner checklists of S###, S### and S### is listed once. An **automated** item
names the end-to-end tests that cover it. A **manual** item is what the harness cannot see; the
owner ticks it once, and again only when a later story changes what it checks.

## Manual: for the owner

| Source | Item | Done |
|---|---|---|
| S### AC# | <what to check, and where> | [ ] |

## Automated

| Source | Item | Tests |
|---|---|---|
| S### AC# | <what is checked> | `tests/s###_ac#_<name>.<ext>` |
