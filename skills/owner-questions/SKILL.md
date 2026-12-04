---
name: owner-questions
description: Ask the project owner every design or approval question one at a time in plain text, self-contained, with options and a recommended choice, number each question (Q###) in a questions log with its answer, and carry the answer into owner notes, decision records and stories. Use whenever an agent or the orchestrator meets something the design does not settle, an unfixed review finding needs approval, or a decision must change.
---

# Asking the owner

The owner decides; agents and the orchestrator propose. Every question that changes what gets
built, or approves leaving something unfixed, goes to the owner and is recorded.

## How to ask

- **Plain text** in the message, never an interactive question or interview tool.
- **One question at a time.** Wait for the answer; ask the follow-up it opens as the next single
  question. Never batch, even when several are pending: keep the rest for later.
- **Number it**: `**Q123: <the question>?**`, continuing the project's sequence.
- **Self-contained**: the owner may read only this message. Say what was found (with a file and
  line when it helps), why it needs a decision, and what each answer would mean.
- **Options**: two to four, lettered `a)`, `b)`, ..., each with its trade-off in a sentence or
  two. Put your recommendation first, marked **(recommended)**, and say why.
- **Short answers work**: the owner replies `a`, or `b, and also ...`. Treat an added clause as
  part of the ruling.

```markdown
**Q309: what should a failed page do?**
- **a) (recommended)** Show the error once and mark the list as cut short: ...
- **b)** Retry by itself the next time the selection nears the end: ...
- **c)** Keep today's behaviour and only document it.
```

## What goes to the owner, and what does not

To the owner:
- anything the design or story leaves open, or two sources that disagree;
- a change to a decision, a story's criteria, or the scope;
- committing with unfixed `minor` review findings;
- anything outward: pushing, opening a pull request, publishing, deleting;
- choosing what to work on next.

Not to the owner (the orchestrator decides, and records it as its own ruling):
- **test upkeep** that follows mechanically from a decision: an old test that no longer compiles
  after a field is added, a snapshot or overlay test that must list a new entry the story
  requires, a flaky wait in a test. Record it as
  `Test upkeep (orchestrator, not an owner ruling): ...` in the story's owner notes.

## Recording the answer

The same answer goes to every place that needs it, at once:

1. **The questions log** (`~/src/plans/<project>-questions-<date>.md`, outside the repository):
   `## Q### (YYYY-MM-DD, S###)`, the question in a line or two, `Answer: (a) ...` with any clause
   the owner added. See [`templates/questions-log.md`](templates/questions-log.md).
2. **The story's owner notes** `debug/pipeline/S###/owner-notes.md`: the ruling in the words an
   agent needs, plus any "TO DO" it implies (for example the tests a fixer must add). Agents read
   it; reviewers do not raise it again; the committer cites it in the green commit. See
   [`templates/owner-notes.md`](templates/owner-notes.md).
3. **The design**, when the answer adds or changes behaviour: amend the decision record in place
   citing `(owner, Q###)`, or write a new one; amend the story's criteria to match. Commit these
   as a `plan:` commit before the pipeline resumes, since agents never edit `design/`.
4. **The orchestrator's memory**, when it holds project state: the next question number.

## Before asking, look

Read the code, probe the tool, reproduce the bug. A question that says "I reproduced it with git
2.56: `diff-index --numstat` prints `-\t-` for a touched binary" gets a better answer than one that
guesses. A question you can settle from the design, the code or a clear convention is not a
question: settle it and say so in one line.
