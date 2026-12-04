---
name: design-interview
description: Build a project's design before any code - a design document of what the system is and numbered decision records of why - by interviewing the owner one question at a time, each with options and a recommendation. Use when starting a new project or a large new feature, when the user says "let's design X", or when a later question changes the design and needs a decision record or an amendment.
---

# Design interview

A project starts with a design the owner has decided, not with code. The design has two parts:

- **The design document** `design/<project>.md`: what the system is and does, as designed. It
  cites decision records for every choice and never argues; the reasoning lives in the records.
- **Decision records** `design/decisions/D###.md`: one per question that had more than one
  reasonable answer. Why this answer, what the alternatives were, what follows from it.

Templates: [`templates/design-doc.md`](templates/design-doc.md),
[`templates/decision.md`](templates/decision.md),
[`templates/decisions-README.md`](templates/decisions-README.md).

## The interview

1. **Read first.** Learn what exists: the owner's description, prior art they name (mend was
   "Meld in a terminal"), existing code or forks, the platforms. Try things out in a scratch folder
   (`~/src/scratch/<project>/`) when a question depends on how a tool really behaves: probe it,
   do not assume.
2. **List the open questions** for yourself, in the order the answers depend on each other:
   purpose and scope, then user interface, data sources, editing or write model, architecture,
   configuration, testing. Do not show the list as a batch.
3. **Ask one question at a time** (see the `owner-questions` skill): context in a few sentences,
   two to four options with their trade-offs, your recommendation marked `(recommended)` and first.
   Wait for the answer. An answer often opens a follow-up: ask it next, alone.
4. **Write the record as soon as the answer comes**, numbered in order (`D001`, `D002`, ...),
   status `Accepted`, today's date. Name the owner's question (`owner, Q012`) where the decision
   took it, so the reasoning can be traced.
5. **Update the design document** in the same step: the section that the decision shapes now says
   what the system does, citing `[D###]`, with the link list at the end of the document.
6. **Keep the index** in `design/decisions/README.md` (ID, title, status) and the decisions table
   at the end of the design document in step with the records.
7. **Commit design work separately** from code, with the topic `design` or `plan`, explicit paths
   only.

## What deserves a record

- A choice between real alternatives (a library, a file format, a key binding scheme, a
  behaviour on an edge case, a test strategy).
- A constraint discovered by probing (a tool that writes when it should not, a terminal that
  does not send a key): record what was found and what the design does about it.
- Not: wording, the obvious, what the language or platform already fixes.

## Changing a decision later

Records are never deleted and numbers never reused.

- **A detail added or corrected** without changing the decision's direction: amend the record in
  place, in the paragraph it belongs to, citing the question (`(owner, Q297)`), and amend the
  stories that cite it. mend amended its history-mode record this way several times.
- **A different decision**: write a new record with `Amends: [D###]` or `Supersedes: [D###]`;
  mark the old one `Superseded by D###` or `Accepted, amended by D###` in its status and the
  index.
- **Many small details settled while writing stories**: one collecting record ("Details settled
  while writing the implementation stories"), one section per story, which the stories cite
  (mend's D063).

## The design document

- Present tense, as designed: "mend shows one file at a time", never "we will" or "we chose".
- Sections that fit the project, typically: Purpose, Goals, Non-goals, User interface, Data or
  sources, the core model (editing, processing), Architecture, Configuration, Testing,
  Decisions (the index table).
- Lines at most 100 columns, sentences broken at natural points.

## Done when

- Every section of the design document is written and every choice in it cites a record.
- No question is left open; anything deliberately deferred is listed under the record's
  Consequences ("left for later").
- The owner has read the document and agrees it describes what they want.

Then plan the work with the `story-planning` skill.
