export const meta = {
  name: 'story',
  description: 'Run one story through the AGENTS.md pipeline: red, green, review, fix, commit',
  phases: [
    { title: 'Red', detail: 'test writer: tests for every AC, todo! signatures, red evidence' },
    { title: 'Green', detail: 'implementer: minimum code, smoke run green' },
    { title: 'Review', detail: 'four reviewers, one angle each' },
    { title: 'Fix', detail: 'fixer addresses findings test-first' },
    { title: 'Commit', detail: 'red commit, green commit, status' },
  ],
}

// Project settings: edit these for a new project (story-pipeline skill). The prompts below keep
// mend's values: its AGENTS.md sections, its D027 architecture rule (mend-core has no terminal
// dependency), the edtui fork, cargo clippy and fmt, and the co-author trailer.
const ROOT = '~/src/mend'                 // the repository
const FORK = '~/src/edtui'                // a sibling fork the project builds against, if any
const SCRATCH = '~/src/scratch/mend'      // temporary worktrees, outside the repository
const TRAILER = 'Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>'

const S = args.story            // e.g. "S001"
const FILE = args.file          // story file path
const COMMON = `If the work needs a crate that no story or decision names, stop and return the question (status stop): never hand-write a well-known algorithm or format (a hash, a parser) to avoid a dependency. If ${ROOT}/debug/pipeline/${S}/owner-notes.md exists, read it: it records the owner's rulings for this story, which reviewers do not re-raise and the committer states in the green commit message. You are working on the mend project at ${ROOT}. Read ${ROOT}/AGENTS.md first: it is your primary directive and overrides any habit of yours. Then read the milestone README of the story and the story file ${FILE}, and every decision record it cites (design/decisions/D###.md; D063 holds settled details per story). Evidence goes to ${ROOT}/debug/pipeline/${S}/ (create it). Never push, never open pull requests, never use git stash, never edit design/ or AGENTS.md. Every commit message ends with exactly this co-author trailer, whichever model you are: ${TRAILER}`

const STATUS = {
  type: 'object',
  properties: {
    status: { type: 'string', enum: ['ok', 'stop'] },
    summary: { type: 'string' },
    question: { type: 'string' },
    tests: { type: 'string' },
  },
  required: ['status', 'summary'],
}
const FINDINGS = {
  type: 'object',
  properties: {
    findings: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          severity: { type: 'string', enum: ['blocker', 'major', 'minor'] },
          location: { type: 'string' },
          problem: { type: 'string' },
          fix: { type: 'string' },
        },
        required: ['severity', 'location', 'problem', 'fix'],
      },
    },
    question: { type: 'string' },
  },
  required: ['findings'],
}
const FIXED = {
  type: 'object',
  properties: {
    status: { type: 'string', enum: ['ok', 'stop'] },
    summary: { type: 'string' },
    unfixed_minor: { type: 'array', items: { type: 'string' } },
    question: { type: 'string' },
  },
  required: ['status', 'summary', 'unfixed_minor'],
}

phase('Red')
const red = await agent(`${COMMON}

Your role: TEST WRITER for story ${S} (AGENTS.md sections 3 and 4). Before you finish, check every expected value against reality: run the real tool (git, the terminal sequence, the library) to confirm any external output a test expects, and recount lengths and columns in expected data; a story's example text can be wrong, and then you report it instead of copying it. Write tests for every acceptance criterion (names starting acN_), add only minimal public signatures with todo!("${S}") bodies so tests compile, mark every new end-to-end test to be skipped by default unless the story adds it to the smoke set (AGENTS.md section 5), run the new tests with skipped ones included and confirm each fails for the reason its criterion predicts. Criteria marked (manual) get a checklist item in debug/pipeline/${S}/checklist.md instead of a test. Save the run output to debug/pipeline/${S}/red.txt. Do not write any implementation. Do not commit. If the story requires infrastructure that cannot exist yet in red form (for example a workspace that does not exist), create only the minimum scaffolding the tests need to compile and say so in the summary. If you must stop (AGENTS.md section 9), return status "stop" with the question.`,
  { label: `${S} test writer`, phase: 'Red', schema: STATUS, model: 'sonnet' })
if (!red || (red.status === 'stop' && !args.acceptRed)) return { story: S, stage: 'red', result: red }

phase('Green')
const green = await agent(`${COMMON}

Your role: IMPLEMENTER for story ${S} (AGENTS.md sections 3 and 4). The test writer's summary: ${red.summary}
Make the failing tests pass with the minimum code, then refactor with everything green. Never change a test (if one contradicts the story, stop). Run the smoke run and the story's own tests with skipped ones included (AGENTS.md section 5), and save the output to debug/pipeline/${S}/green.txt; also run clippy and fmt as AGENTS.md section 5 says. Do not commit. If you must stop, return status "stop" with the question.${args.greenNote ? `

The owner has ruled since an earlier attempt, which left its work in the tree (keep and finish it): ${args.greenNote}` : ''}`,
  { label: `${S} implementer`, phase: 'Green', schema: STATUS })
if (!green || green.status === 'stop') return { story: S, stage: 'green', red, result: green }

phase('Review')
const ANGLES = [
  ['fidelity', 'Story fidelity: every AC is implemented as the cited decisions say, nothing more; each AC has a test named after it that would fail if the behaviour were wrong.'],
  ['tests', 'Test quality: tests are deterministic, assert behaviour rather than internals, cover the edge cases the story and decisions mention, and the red evidence (debug/pipeline/' + S + '/red.txt) shows the right failure.'],
  ['safety', 'Correctness and safety: logic errors, panics (unwrap/expect/indexing on untrusted input), data loss, file-system and terminal safety, error handling.'],
  ['quality', 'Code quality and architecture: module boundaries of D027 (mend-core has no terminal dependency), naming, duplication, clarity, documentation of public items. Any crate added to a Cargo.toml that no story or decision names is a blocker: report it so the owner decides.'],
]
const reviews = await parallel(ANGLES.map(([key, angle]) => () => agent(`${COMMON}

Your role: REVIEWER for story ${S}, angle: ${angle}
Review the uncommitted changes (git -C ${ROOT} status and diff; for edtui-fork stories also the fork's working tree named in the story) against the story. Change nothing. Save your findings to debug/pipeline/${S}/review-${key}.md and return them with severity blocker, major or minor. Report only real problems for your angle.`,
  { label: `${S} review ${key}`, phase: 'Review', schema: FINDINGS, model: 'sonnet' })))
const findings = reviews.filter(Boolean).flatMap(r => r.findings)
log(`${S}: ${findings.length} findings (${findings.filter(f => f.severity !== 'minor').length} blocker/major)`)

let fix = { status: 'ok', summary: 'no findings', unfixed_minor: [] }
if (findings.length) {
  phase('Fix')
  fix = await agent(`${COMMON}

Your role: FIXER for story ${S} (AGENTS.md section 4). Review findings:
${JSON.stringify(findings, null, 1)}
Fix every blocker and major finding, and every minor one unless fixing it would leave the story's scope. Any behaviour change starts with a failing test. Then run the full suite (AGENTS.md section 5), clippy and fmt and save the output to debug/pipeline/${S}/final.txt. Return the minor findings you did not fix (with why) in unfixed_minor. A red phase that can only fail to compile because the story adds a new public item is not an unfixed finding: AGENTS.md section 3 settles it (the tests go into a single green commit whose message says why); do not list it. Likewise a finding that needs no change (informational, or allowed by AGENTS.md) is not unfixed: do not list it. A criterion satisfied only by documentation text is manual (AGENTS.md section 3): never test it by reading source or doc text; if such a test exists, list it so the owner can make the criterion manual. Do not commit. If you must stop, return status "stop" with the question.`,
    { label: `${S} fixer`, phase: 'Fix', schema: FIXED })
  if (!fix || fix.status === 'stop') return { story: S, stage: 'fix', findings, result: fix }
}
if (fix.unfixed_minor && fix.unfixed_minor.length) {
  return { story: S, stage: 'awaiting-owner-approval', findings, fix }
}

phase('Commit')
const commit = await agent(`${COMMON}

Your role: COMMITTER for story ${S} (AGENTS.md section 6, and section 7 for edtui-fork stories). Write each commit message to a file under debug/pipeline/${S}/ and commit with 'git commit -F <file> -- <paths>'; never put the message on the command line. After each commit, check 'git log -1' and 'git show --stat' before the next step, and make the plan commit only after the green commit exists. Count the subject: at most 70 characters. All review findings are fixed. SAFETY: never modify, stub or delete a file in the main working tree to build the red commit, and never run a script over it. Before anything else, copy every modified and untracked file (git status --porcelain --untracked-files=all, excluding debug/) to debug/pipeline/${S}/green-backup/ and verify each copy with cmp; stop if any copy differs. Build the red tree only in a separate temporary git worktree at ${SCRATCH}/verify-${S} with a symlink ${SCRATCH}/edtui to ${FORK}, as AGENTS.md section 6 says (stub there, compile there; never under debug/, where cargo takes the edtui link for a workspace member), and commit it from that worktree onto the current branch's HEAD or by staging blobs, never by changing the main tree's files. Use bash for loops over file lists, not zsh word-splitting. Make the red commit (tests and todo! signatures only; verify in that worktree that the story's tests compile and fail there), then the green commit (everything else; full suite as final.txt shows, clippy, fmt clean), each with the message format and TDD trailer of AGENTS.md, then the separate plan commit setting the story's Status to done in its milestone README. Make sure debug/pipeline/${S}/final.txt exists (run the checks if it does not). For fork stories, merge into the fork's mend branch as section 7 says. Return the commit ids and a short summary.`,
  { label: `${S} committer`, phase: 'Commit', schema: STATUS, model: 'sonnet' })
return { story: S, stage: 'done', findings, fix, commit }
