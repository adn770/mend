# Design

This directory holds the permanent design of mend.

- [`mend.md`](mend.md) is **the design document**. It describes the system as built: what mend
  is, how it behaves and why. It reads as a finished design, not as a log of how we got there.
  Where a choice deserves its reasoning, the document cites a decision record, e.g. [D001].
- [`decisions/`](decisions/README.md) holds the **decision records**, one `D###.md` file per
  decision. Each one records the question, the options weighed, the choice and its reasons.

## How the two relate

- We take a decision first, as a new `D###.md`, then update `mend.md` to state the result.
- `mend.md` states *what*; a decision record states *why this and not that*.
- When a later decision replaces an earlier one, the old record is marked superseded and links
  forward. `mend.md` only ever reflects the decisions currently in force.

[D001]: decisions/D001.md
