# Decision records

One file per decision, named `D###.md` with a zero-padded number assigned in order (`D001.md`,
`D002.md`, ...). Numbers are never reused, and a record is never deleted: a decision that changes
gets a new record, and the old one is marked `Superseded by D###`. A detail added later is amended
in place, citing the owner's question that settled it.

## Template

See the `design-interview` skill's `templates/decision.md`.

## Index

| ID | Title | Status |
|---|---|---|
| [D001](D001.md) | <title> | Accepted |
