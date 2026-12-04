---
name: forked-dependency
description: Change a third-party library the project depends on through a fork cloned beside it, with one generic feature branch per change made from upstream's main, the same TDD stories and red/green commits, merged without fast-forward into an integration branch the project builds against, and no pull request until the owner has reviewed each branch. Use when a story needs a change in a dependency, or when preparing a fork's branches for upstream contribution.
---

# Changing a dependency through a fork

When the project needs something a library does not offer, change the library in a fork rather
than working around it, and keep every change ready to become its own upstream pull request.

## Layout

- The fork is cloned **beside** the project (`~/src/<project>` and `~/src/<fork>`), and the
  project uses it through a path dependency (`<fork> = { path = "../<fork>" }` in Cargo, or the
  language's equivalent).
- The fork has an **integration branch** named after the project (mend used `mend`), checked out
  while the project builds. It is upstream's `main` plus every feature branch, merged.
- Each change is a **feature branch** with a flat, generic name: `undo-limits`,
  `layered-highlights`, never `<project>/...` (git cannot hold `mend/x` beside a branch `mend`).

## A fork story

1. The story's header names the fork and the branch: `Repository: <fork> (../<fork>, branch
   <feature>)`.
2. Create the branch from upstream's `main`: `git -C ../<fork> switch -c <feature> main`. A
   change that needs another fork change branches from that change's branch (a stacked change),
   never from the integration branch.
3. TDD, roles, evidence and the red and green commits are the same as in the project; the
   evidence goes to the project's `debug/pipeline/S###/`. Commit messages follow the fork's own
   convention (for example `test(view): ...`, `feat(view): ...`) with the same trailers.
4. The red commit's verify worktree goes outside both repositories, since a build tool may take a
   crate inside the project's folder for a workspace member.
5. After the green commit, merge without committing:
   `git -C ../<fork> switch <integration> && git -C ../<fork> merge --no-ff --no-commit <feature>`,
   build and run the fork's suite, formatter and linter on the merged tree, and adapt in the merge
   commit itself if anything no longer builds (its message says what was adapted). Then commit the
   merge, leaving the integration branch checked out.
6. The linter passes when the story adds no new warning: compare before and after, and leave
   warnings in older upstream code alone so each branch stays focused.

## Changes are generic

Nothing project-specific goes into the fork: names, behaviour and documentation must make sense
for any program using the library. Follow the library's style and edition, keep public additions
small and documented, and keep all its tests passing.

## Publishing and contributing

- Agents never push the fork and never open pull requests.
- When the owner asks, push the integration branch (so others can build the project) and the
  feature branches (so the owner can review them and later open pull requests). Check first that
  each branch starts from upstream's `main` (or its parent change) and that every commit is the
  owner's.
- Keep local-only branches local: spikes, experiments, anything that is not a change.
- The owner reviews each branch, takes ownership of it, and opens the upstream pull request
  themselves.

## When upstream moves

Rebase a feature branch on the new upstream `main` only while it is unpublished; once pushed,
merge `main` into it or ask the owner. Rebuild the integration branch by merging the updated
branches, with the fork's suite run on the result.
