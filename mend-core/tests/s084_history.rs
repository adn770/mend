//! S084: the commit walk and a commit's files, against the `history` fixture and small
//! repositories of their own (D020, D021, D034, D038, D063, D064, D067, D076).

#[allow(dead_code)]
mod common;

use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{FakeGit, TempDir, TestEnv, TestRepo, git_in, process_exists};
use mend_core::git::{
    COMMIT_PAGE_SIZE, Commit, CommitFile, CommitFiles, CommitPage, CommitWalk, GitError, GitRunner,
    list_commit_files, read_blob,
};

const FIXTURE_NAME: &str = "mend fixture";
const FIXTURE_EMAIL: &str = "fixture@example.invalid";

/// The `history` fixture, made once per test run in the target directory.
fn fixture() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("s084-history");
        let _ = std::fs::remove_dir_all(&dir);
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/fixtures/make.py");
        let out = Command::new("python3")
            .arg(script)
            .arg("history")
            .arg(&dir)
            .output()
            .expect("run make.py");
        assert!(
            out.status.success(),
            "make.py history failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        dir
    })
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf-8").trim().to_string()
}

fn secs(n: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(n)
}

fn p(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
}

fn fixture_runner() -> GitRunner {
    GitRunner::new(fixture())
}

/// Every page of a walk, in order.
fn pages(runner: &GitRunner, range: Option<&str>, paths: &[&str]) -> Vec<CommitPage> {
    let mut walk = CommitWalk::new(range, &p(paths));
    let mut all = Vec::new();
    loop {
        let page = walk.next_page(runner).expect("page");
        let more = page.more;
        all.push(page);
        if !more {
            return all;
        }
    }
}

fn all_commits(runner: &GitRunner, range: Option<&str>, paths: &[&str]) -> Vec<Commit> {
    pages(runner, range, paths)
        .into_iter()
        .flat_map(|page| page.commits)
        .collect()
}

/// The commit of the fixture's first page whose subject is `subject`.
fn fixture_commit(subject: &str) -> Commit {
    let mut walk = CommitWalk::new(None, &[]);
    let page = walk.next_page(&fixture_runner()).expect("first page");
    page.commits
        .into_iter()
        .find(|c| c.subject == subject)
        .unwrap_or_else(|| panic!("no commit '{subject}'"))
}

fn rev(dir: &Path, rev: &str) -> String {
    text(git_in(dir, &["rev-parse", rev]))
}

fn lines(bytes: Vec<u8>) -> Vec<String> {
    String::from_utf8(bytes)
        .expect("utf-8")
        .lines()
        .map(str::to_string)
        .collect()
}

/// `<code> <path>` or `<code> <old> -> <path>` per file, in listed order.
fn show(files: &CommitFiles) -> Vec<String> {
    files
        .files
        .iter()
        .map(|f| match &f.file.old_path {
            Some(old) => format!(
                "{} {} -> {}",
                f.file.status.code(),
                old.display(),
                f.file.path.display()
            ),
            None => format!("{} {}", f.file.status.code(), f.file.path.display()),
        })
        .collect()
}

fn files_of(commit: &Commit, paths: &[&str]) -> CommitFiles {
    list_commit_files(&fixture_runner(), commit, &p(paths)).expect("files")
}

fn file<'a>(files: &'a CommitFiles, path: &str) -> &'a CommitFile {
    files
        .files
        .iter()
        .find(|f| f.file.path == Path::new(path))
        .unwrap_or_else(|| panic!("no file {path} in {:?}", show(files)))
}

/// Makes a commit with `git commit-tree` holding exactly `message`, on top of `HEAD` of `repo`.
fn commit_tree(repo: &TestRepo, message: &[u8], env: &[(&str, &str)]) -> String {
    let tree = text(repo.git(&["rev-parse", "HEAD^{tree}"]));
    let mut child = Command::new("git")
        .current_dir(&repo.root)
        .args(["commit-tree", &tree, "-p", "HEAD"])
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn git");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(message)
        .expect("write message");
    let out = child.wait_with_output().expect("commit-tree");
    assert!(out.status.success(), "commit-tree failed");
    text(out.stdout)
}

/// A commit on `HEAD` holding `message` byte for byte: `git commit-tree` re-encodes a message
/// that is not UTF-8, so the commit object is written with `git hash-object`.
fn raw_commit(repo: &TestRepo, message: &[u8]) -> String {
    let tree = text(repo.git(&["rev-parse", "HEAD^{tree}"]));
    let parent = text(repo.git(&["rev-parse", "HEAD"]));
    let mut object = format!(
        "tree {tree}\nparent {parent}\n\
         author T <t@example.invalid> 1700000000 +0000\n\
         committer T <t@example.invalid> 1700000000 +0000\n\n"
    )
    .into_bytes();
    object.extend_from_slice(message);
    let mut child = Command::new("git")
        .current_dir(&repo.root)
        .args(["hash-object", "-t", "commit", "-w", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn git");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(&object)
        .expect("write commit");
    let out = child.wait_with_output().expect("hash-object");
    assert!(out.status.success(), "hash-object failed");
    text(out.stdout)
}

/// A repository of `count` commits in a line, made with `git fast-import`.
fn linear_repo(count: usize) -> TempDir {
    let tmp = TempDir::new("linear");
    git_in(tmp.path(), &["init", "-q", "-b", "main"]);
    let mut stream = Vec::new();
    for n in 0..count {
        let msg = format!("commit {n}");
        let ident = format!("T <t@example.invalid> {} +0000", 1_700_000_000 + n);
        stream.extend_from_slice(
            format!(
                "commit refs/heads/main\nauthor {ident}\ncommitter {ident}\ndata {}\n{msg}\n",
                msg.len()
            )
            .as_bytes(),
        );
    }
    let mut child = Command::new("git")
        .current_dir(tmp.path())
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("spawn git");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(&stream)
        .expect("write stream");
    assert!(child.wait().expect("fast-import").success());
    tmp
}

// ---- AC1: pages ------------------------------------------------------------------------------

#[test]
fn ac1_page_size_is_500() {
    assert_eq!(COMMIT_PAGE_SIZE, 500);
}

#[test]
fn ac1_first_page_holds_500_commits_and_says_more_remain() {
    let _env = TestEnv::new();
    let page = CommitWalk::new(None, &[])
        .next_page(&fixture_runner())
        .expect("first page");
    assert_eq!(page.commits.len(), 500);
    assert!(page.more);
    assert_eq!(page.commits[0].subject, "Merge branch 'topic'");
}

#[test]
fn ac1_second_page_holds_the_rest_in_gits_default_order() {
    let _env = TestEnv::new();
    let runner = fixture_runner();
    let mut walk = CommitWalk::new(None, &[]);
    let first = walk.next_page(&runner).expect("first");
    let second = walk.next_page(&runner).expect("second");
    let expected = lines(git_in(fixture(), &["rev-list", "HEAD"]));
    assert_eq!(expected.len(), 531);
    assert_eq!(second.commits.len(), 31);
    assert!(!second.more);
    let ids: Vec<&str> = first
        .commits
        .iter()
        .chain(&second.commits)
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(ids, expected);
}

#[test]
fn ac1_a_walk_past_its_end_gives_an_empty_page() {
    let _env = TestEnv::new();
    let runner = fixture_runner();
    let mut walk = CommitWalk::new(Some("topic~2..topic"), &[]);
    let first = walk.next_page(&runner).expect("first");
    assert!(!first.more);
    let again = walk.next_page(&runner).expect("again");
    assert!(again.commits.is_empty());
    assert!(!again.more);
}

#[test]
fn ac1_exactly_500_commits_make_one_page_with_nothing_more() {
    let _env = TestEnv::new();
    let repo = linear_repo(500);
    let runner = GitRunner::new(repo.path());
    let page = CommitWalk::new(None, &[]).next_page(&runner).expect("page");
    assert_eq!(page.commits.len(), 500);
    assert!(!page.more);
}

#[test]
fn ac1_501_commits_make_a_page_of_500_and_a_page_of_one() {
    let _env = TestEnv::new();
    let repo = linear_repo(501);
    let runner = GitRunner::new(repo.path());
    let mut walk = CommitWalk::new(None, &[]);
    let first = walk.next_page(&runner).expect("first");
    assert_eq!(first.commits.len(), 500);
    assert!(first.more);
    let second = walk.next_page(&runner).expect("second");
    assert_eq!(second.commits.len(), 1);
    assert!(!second.more);
    assert_eq!(second.commits[0].subject, "commit 0");
}

#[test]
fn ac1_range_is_one_argument_and_paths_follow_the_double_dash() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    let dir = TempDir::new("fakecwd");
    // The fake prints text git would not; only the arguments matter here.
    let _ = CommitWalk::new(Some("main..topic"), &p(&["docs", "src/a b.py"]))
        .next_page(&GitRunner::new(dir.path()));
    let args = fake.args();
    assert!(args.contains(&"log".to_string()), "{args:?}");
    assert_eq!(
        args.iter().filter(|a| *a == "main..topic").count(),
        1,
        "{args:?}"
    );
    let dashes = args.iter().position(|a| a == "--").expect("--");
    assert!(args.iter().position(|a| a == "main..topic").unwrap() < dashes);
    assert_eq!(args[dashes + 1..], ["docs", "src/a b.py"], "{args:?}");
}

#[test]
fn ac1_without_a_range_the_walk_starts_at_head() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    let dir = TempDir::new("fakecwd");
    let _ = CommitWalk::new(None, &[]).next_page(&GitRunner::new(dir.path()));
    let args = fake.args();
    let dashes = args.iter().position(|a| a == "--").expect("--");
    assert!(args[..dashes].contains(&"HEAD".to_string()), "{args:?}");
    assert_eq!(args.len(), dashes + 1, "no paths follow: {args:?}");
}

/// A `git` first on `PATH` that runs the real git. Each call appends `<pid> <arguments>` to
/// `calls` in its directory; the pid is git's own, since the script `exec`s git. With the file
/// `delay`, it first sleeps that many seconds; with `throttle`, it writes the real git's output in
/// four parts, sleeping that many seconds between them.
struct WrapGit {
    _tmp: TempDir,
    dir: PathBuf,
}

impl WrapGit {
    fn install(env: &mut TestEnv) -> WrapGit {
        let path = std::env::var_os("PATH").expect("PATH");
        let real = std::env::split_paths(&path)
            .map(|dir| dir.join("git"))
            .find(|git| git.is_file())
            .expect("git on PATH");
        let tmp = TempDir::new("wrapgit");
        let dir = tmp.path().to_path_buf();
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).expect("create bin");
        let script = format!(
            r#"#!/bin/sh
d="$MEND_WRAP_DIR"
echo "$$ $*" >> "$d/calls"
if [ -e "$d/delay" ]; then /bin/sleep "$(/bin/cat "$d/delay")"; fi
if [ -e "$d/throttle" ]; then
  pause="$(/bin/cat "$d/throttle")"
  out="$d/out.$$"
  "{real}" "$@" > "$out"; status=$?
  size=$(/usr/bin/wc -c < "$out"); part=$((size / 4 + 1))
  for n in 0 1 2 3; do
    /usr/bin/tail -c +$((n * part + 1)) "$out" | /usr/bin/head -c $part
    [ $n -lt 3 ] && /bin/sleep "$pause"
  done
  exit $status
fi
exec "{real}" "$@"
"#,
            real = real.display()
        );
        let git = bin.join("git");
        std::fs::write(&git, script).expect("write wrapper");
        std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let mut paths = vec![bin];
        paths.extend(std::env::split_paths(&path));
        env.set("PATH", std::env::join_paths(paths).expect("join PATH"));
        env.set("MEND_WRAP_DIR", &dir);
        WrapGit { _tmp: tmp, dir }
    }

    /// Sets the mode file `name` to `seconds`.
    fn set(&self, name: &str, seconds: &str) {
        std::fs::write(self.dir.join(name), seconds).expect("write mode");
    }

    /// The `git log` calls made so far, as `(pid, arguments)`.
    fn log_calls(&self) -> Vec<(String, String)> {
        std::fs::read_to_string(self.dir.join("calls"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once(' '))
            .filter(|(_, args)| args.split(' ').any(|a| a == "log"))
            .map(|(pid, args)| (pid.to_string(), args.to_string()))
            .collect()
    }
}

#[test]
fn ac1_two_pages_start_git_once() {
    let mut env = TestEnv::new();
    let fixture = fixture();
    let wrap = WrapGit::install(&mut env);
    let runner = GitRunner::new(fixture);
    let mut walk = CommitWalk::new(None, &[]);
    assert_eq!(walk.next_page(&runner).expect("first").commits.len(), 500);
    let second = walk.next_page(&runner).expect("second");
    assert_eq!(second.commits.len(), 31);
    let calls = wrap.log_calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(!calls[0].1.contains("--skip"), "{calls:?}");
    assert!(!calls[0].1.contains("--max-count"), "{calls:?}");
}

#[test]
fn ac1_git_ends_when_the_walk_reaches_its_end() {
    let mut env = TestEnv::new();
    let fixture = fixture();
    let wrap = WrapGit::install(&mut env);
    let runner = GitRunner::new(fixture);
    let mut walk = CommitWalk::new(None, &[]);
    walk.next_page(&runner).expect("first");
    assert!(!walk.next_page(&runner).expect("second").more);
    let calls = wrap.log_calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        !process_exists(&calls[0].0),
        "git {} still runs",
        calls[0].0
    );
}

#[test]
fn ac1_dropping_a_walk_part_way_leaves_no_git_running() {
    let mut env = TestEnv::new();
    let fixture = fixture();
    let wrap = WrapGit::install(&mut env);
    let mut walk = CommitWalk::new(None, &[]);
    assert!(
        walk.next_page(&GitRunner::new(fixture))
            .expect("first")
            .more
    );
    let calls = wrap.log_calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    let pid = &calls[0].0;
    assert!(
        process_exists(pid),
        "the walk's git {pid} is gone before the drop"
    );
    drop(walk);
    assert!(!process_exists(pid), "git {pid} still runs after the drop");
}

#[test]
fn ac1_a_page_times_out_when_git_sends_nothing() {
    let mut env = TestEnv::new();
    let fixture = fixture();
    let wrap = WrapGit::install(&mut env);
    wrap.set("delay", "3");
    let runner = GitRunner::new(fixture).with_timeout(Duration::from_millis(300));
    let result = CommitWalk::new(None, &[]).next_page(&runner);
    assert!(matches!(result, Err(GitError::TimedOut)), "{result:?}");
}

#[test]
fn ac1_time_between_pages_does_not_count() {
    let mut env = TestEnv::new();
    let fixture = fixture();
    let _wrap = WrapGit::install(&mut env);
    let runner = GitRunner::new(fixture).with_timeout(Duration::from_secs(2));
    let mut walk = CommitWalk::new(None, &[]);
    assert!(walk.next_page(&runner).expect("first").more);
    std::thread::sleep(Duration::from_millis(3000));
    let second = walk.next_page(&runner).expect("second");
    assert_eq!(second.commits.len(), 31);
}

#[test]
fn ac1_a_page_that_keeps_receiving_output_does_not_time_out() {
    let mut env = TestEnv::new();
    let repo = linear_repo(100);
    let wrap = WrapGit::install(&mut env);
    // Three pauses of 0.6 s: no silence comes near the 1.5 s timeout, the page takes longer.
    wrap.set("throttle", "0.6");
    let runner = GitRunner::new(repo.path()).with_timeout(Duration::from_millis(1500));
    let page = CommitWalk::new(None, &[]).next_page(&runner).expect("page");
    assert_eq!(page.commits.len(), 100);
    assert!(!page.more);
}

// ---- AC2: what each commit gives -------------------------------------------------------------

#[test]
fn ac2_ids_parents_short_ids_and_subjects_match_git_log() {
    let _env = TestEnv::new();
    let expected = lines(git_in(
        fixture(),
        &["log", "--format=%H|%h|%P|%s", "--no-decorate"],
    ));
    let commits = all_commits(&fixture_runner(), None, &[]);
    assert_eq!(commits.len(), expected.len());
    for (commit, line) in commits.iter().zip(&expected) {
        let mut parts = line.splitn(4, '|');
        let (id, short, parents, subject) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        assert_eq!(commit.id, id);
        assert_eq!(commit.short_id, short);
        assert_eq!(
            commit.parents,
            parents.split_whitespace().collect::<Vec<_>>()
        );
        assert_eq!(commit.subject, subject);
    }
}

#[test]
fn ac2_root_commit_has_no_parents() {
    let _env = TestEnv::new();
    let commits = all_commits(&fixture_runner(), None, &[]);
    let root = commits.last().expect("commits");
    assert_eq!(
        root.id,
        text(git_in(fixture(), &["rev-list", "--max-parents=0", "HEAD"]))
    );
    assert!(root.parents.is_empty());
    assert_eq!(root.subject, "add the readme and the application");
    // The fixture stores the root message without a trailing newline (fast-import `data`).
    assert_eq!(root.message, "add the readme and the application");
    assert_eq!(root.author_name, FIXTURE_NAME);
    assert_eq!(root.author_email, FIXTURE_EMAIL);
    // 2026-01-01T10:00:00Z
    assert_eq!(root.author_date, secs(1_767_261_600));
    assert_eq!(root.committer_date, secs(1_767_261_600));
}

#[test]
fn ac2_merge_commit_has_both_parents_in_order() {
    let _env = TestEnv::new();
    let merge = fixture_commit("Merge branch 'topic'");
    assert_eq!(
        merge.parents,
        [rev(fixture(), "main^1"), rev(fixture(), "main^2")]
    );
    assert_eq!(merge.parents[1], rev(fixture(), "topic"));
    assert_eq!(merge.id, rev(fixture(), "main"));
}

#[test]
fn ac2_author_who_is_not_the_committer() {
    let _env = TestEnv::new();
    let commit = fixture_commit("describe the fixture in the readme");
    assert_eq!(commit.author_name, "Ada Author");
    assert_eq!(commit.author_email, "ada@example.invalid");
    assert_eq!(commit.author_date, secs(1_769_153_400));
    assert_eq!(commit.committer_name, FIXTURE_NAME);
    assert_eq!(commit.committer_email, FIXTURE_EMAIL);
    assert_eq!(commit.committer_date, secs(1_769_155_200));
}

#[test]
fn ac2_long_message_comes_byte_for_byte() {
    let _env = TestEnv::new();
    let commits = all_commits(&fixture_runner(), None, &[]);
    let long = commits
        .iter()
        .find(|c| c.subject.starts_with("rework how the application greets"))
        .expect("long commit");
    assert!(long.subject.chars().count() > 100);
    assert!(!long.subject.contains('\n'));
    let raw = git_in(fixture(), &["cat-file", "commit", &long.id]);
    let at = raw
        .windows(2)
        .position(|w| w == b"\n\n")
        .expect("header end");
    assert_eq!(long.message.as_bytes(), &raw[at + 2..]);
    assert!(long.message.starts_with(&format!("{}\n\n", long.subject)));
    assert_eq!(
        long.message.split("\n\n").count(),
        4,
        "subject and 3 paragraphs"
    );
    assert!(long.message.lines().any(|l| l.chars().count() > 200));
}

#[test]
fn ac2_blank_lines_tabs_and_control_bytes_are_kept() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("message");
    let message =
        "the subject\n\n\tindented\twith tabs\n\n\n  spaces \x1e record \x1f unit  \nlast line\n\n";
    let id = commit_tree(&repo, message.as_bytes(), &[]);
    let commits = all_commits(&repo.runner(), Some(&id), &[]);
    let commit = &commits[0];
    assert_eq!(commit.id, id);
    assert_eq!(commit.subject, "the subject");
    assert_eq!(commit.message, message);
}

#[test]
fn ac2_a_line_of_any_length_is_kept() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("longline");
    let message = format!("short\n\n{}\n", "x".repeat(200_000));
    let id = commit_tree(&repo, message.as_bytes(), &[]);
    let commits = all_commits(&repo.runner(), Some(&id), &[]);
    assert_eq!(commits[0].message, message);
}

#[test]
fn ac2_bytes_that_are_not_utf8_become_replacement_characters() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("latin1");
    let id = raw_commit(&repo, b"caf\xe9 subject\n\nbody \xff\xfe end\n");
    let commit = all_commits(&repo.runner(), Some(&id), &[]).remove(0);
    assert_eq!(commit.subject, "caf\u{fffd} subject");
    assert_eq!(
        commit.message,
        "caf\u{fffd} subject\n\nbody \u{fffd}\u{fffd} end\n"
    );
}

#[test]
fn ac2_names_and_emails_with_non_ascii_text() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("names");
    let id = commit_tree(
        &repo,
        b"msg\n",
        &[
            ("GIT_AUTHOR_NAME", "Zo\u{eb} \u{c5}kesson"),
            ("GIT_AUTHOR_EMAIL", "zoe@example.invalid"),
            ("GIT_COMMITTER_NAME", "Ren\u{e9}"),
            ("GIT_COMMITTER_EMAIL", "rene@example.invalid"),
        ],
    );
    let commit = all_commits(&repo.runner(), Some(&id), &[]).remove(0);
    assert_eq!(commit.author_name, "Zo\u{eb} \u{c5}kesson");
    assert_eq!(commit.committer_name, "Ren\u{e9}");
    assert_eq!(commit.committer_email, "rene@example.invalid");
}

#[test]
fn ac2_short_id_follows_core_abbrev() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("abbrev");
    repo.git(&["config", "core.abbrev", "12"]);
    let commit = all_commits(&repo.runner(), None, &[]).remove(0);
    assert_eq!(commit.short_id.len(), 12);
    assert!(commit.id.starts_with(&commit.short_id));
}

// ---- AC3: names ------------------------------------------------------------------------------

#[test]
fn ac3_head_branch_and_annotated_tag_without_prefixes() {
    let _env = TestEnv::new();
    let merge = fixture_commit("Merge branch 'topic'");
    assert_eq!(merge.names, ["main", "v1.0"]);
}

#[test]
fn ac3_the_topic_branch_and_the_lightweight_tag() {
    let _env = TestEnv::new();
    let topic = fixture_commit("document the topic");
    assert_eq!(topic.names, ["topic"]);
    let commits = all_commits(&fixture_runner(), None, &[]);
    assert_eq!(commits.last().expect("root").names, ["v0.1"]);
}

#[test]
fn ac3_a_commit_with_no_ref_has_no_names() {
    let _env = TestEnv::new();
    assert!(fixture_commit("greet the topic").names.is_empty());
}

#[test]
fn ac3_branches_come_before_tags_and_head_is_not_a_name() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("refs");
    // Git itself prints the tags between the branches.
    for tag in ["zz", "lw"] {
        repo.git(&["tag", tag]);
    }
    repo.git(&["tag", "-a", "aa", "-m", "annotated"]);
    for branch in ["zeta", "alpha", "feature/x"] {
        repo.git(&["branch", branch]);
    }
    repo.git(&["checkout", "-q", "--detach"]);
    let names = all_commits(&repo.runner(), None, &[]).remove(0).names;
    assert_eq!(names.len(), 7, "{names:?}");
    assert!(!names.iter().any(|n| n == "HEAD"), "{names:?}");
    let (branches, tags) = names.split_at(4);
    let mut branches = branches.to_vec();
    branches.sort();
    assert_eq!(branches, ["alpha", "feature/x", "main", "zeta"]);
    let mut tags = tags.to_vec();
    tags.sort();
    assert_eq!(tags, ["aa", "lw", "zz"]);
}

#[test]
fn ac3_remote_tracking_branches_are_branches_named_as_git_log_names_them() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("remote");
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&["tag", "v1"]);
    let names = all_commits(&repo.runner(), None, &[]).remove(0).names;
    assert_eq!(names.len(), 3, "{names:?}");
    let mut branches = names[..2].to_vec();
    branches.sort();
    assert_eq!(branches, ["main", "origin/main"]);
    assert_eq!(names[2], "v1");
}

#[test]
fn ac3_names_do_not_depend_on_log_exclude_decoration() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("exclude");
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&["tag", "v1"]);
    for pattern in ["refs/heads/", "refs/tags/", "refs/remotes/"] {
        repo.git(&["config", "--add", "log.excludeDecoration", pattern]);
    }
    let names = all_commits(&repo.runner(), None, &[]).remove(0).names;
    assert_eq!(names.len(), 3, "{names:?}");
    let mut branches = names[..2].to_vec();
    branches.sort();
    assert_eq!(branches, ["main", "origin/main"]);
    assert_eq!(names[2], "v1");
}

// ---- AC4: dates ------------------------------------------------------------------------------

/// The seconds since the epoch git gives for `format` (`%at` or `%ct`) of `rev` in `dir`.
fn git_seconds(dir: &Path, format: &str, rev: &str) -> u64 {
    let arg = format!("--format={format}");
    text(git_in(dir, &["log", "-1", &arg, rev]))
        .parse()
        .expect("seconds")
}

#[test]
fn ac4_dates_are_the_commits_instants_exact_to_the_second() {
    let _env = TestEnv::new();
    let commit = fixture_commit("describe the fixture in the readme");
    // Written 2026-01-23T07:30:00Z, committed 2026-01-23T08:00:00Z.
    assert_eq!(commit.author_date, secs(1_769_153_400));
    assert_eq!(commit.committer_date, secs(1_769_155_200));
    assert_eq!(
        commit.author_date,
        secs(git_seconds(fixture(), "%at", &commit.id))
    );
    assert_eq!(
        commit.committer_date,
        secs(git_seconds(fixture(), "%ct", &commit.id))
    );
}

#[test]
fn ac4_the_instant_does_not_depend_on_the_offset_a_commit_was_written_in() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("offset");
    let id = commit_tree(
        &repo,
        b"msg\n",
        &[
            ("GIT_AUTHOR_DATE", "2026-12-03T14:02:00+0530"),
            ("GIT_COMMITTER_DATE", "2026-12-03T14:02:00-0800"),
        ],
    );
    let commit = all_commits(&repo.runner(), Some(&id), &[]).remove(0);
    // 2026-12-03T08:32:00Z and 2026-12-03T22:02:00Z.
    assert_eq!(commit.author_date, secs(1_796_286_720));
    assert_eq!(commit.committer_date, secs(1_796_335_320));
    assert_eq!(
        commit.author_date,
        secs(git_seconds(&repo.root, "%at", &id))
    );
    assert_eq!(
        commit.committer_date,
        secs(git_seconds(&repo.root, "%ct", &id))
    );
}

// ---- AC5: errors and empty walks -------------------------------------------------------------

#[test]
fn ac5_a_range_git_rejects_gives_gits_own_message() {
    let _env = TestEnv::new();
    let err = CommitWalk::new(Some("nosuchbranch..main"), &[])
        .next_page(&fixture_runner())
        .expect_err("rejected");
    let GitError::Failed { stderr, .. } = &err else {
        panic!("not a git failure: {err:?}");
    };
    let stderr = String::from_utf8_lossy(stderr);
    assert!(stderr.contains("nosuchbranch"), "{stderr}");
    assert!(stderr.starts_with("fatal:"), "{stderr}");
    assert_eq!(err.to_string(), stderr.trim_end_matches('\n'));
}

#[test]
fn ac5_a_range_that_looks_like_an_option_is_a_rejected_range() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("option");
    let target = repo.root.join("written-by-git");
    let range = format!("--output={}", target.display());
    let result = CommitWalk::new(Some(&range), &[]).next_page(&repo.runner());
    assert!(matches!(result, Err(GitError::Failed { .. })), "{result:?}");
    assert!(!target.exists());
}

#[test]
fn ac5_a_walk_with_no_commit_gives_an_empty_first_page() {
    let _env = TestEnv::new();
    let runner = fixture_runner();
    for (range, paths) in [(Some("main..main"), &[][..]), (None, &["no/such/path"][..])] {
        let page = CommitWalk::new(range, &p(paths))
            .next_page(&runner)
            .expect("page");
        assert!(page.commits.is_empty(), "{range:?} {paths:?}");
        assert!(!page.more);
    }
}

#[test]
fn ac5_a_walk_from_an_unborn_head_gives_an_empty_first_page() {
    let _env = TestEnv::new();
    let tmp = TempDir::new("unborn");
    git_in(tmp.path(), &["init", "-q", "-b", "main"]);
    let page = CommitWalk::new(None, &[])
        .next_page(&GitRunner::new(tmp.path()))
        .expect("page");
    assert!(page.commits.is_empty());
    assert!(!page.more);
}

// ---- AC6: a commit's files -------------------------------------------------------------------

#[test]
fn ac6_root_commit_is_listed_against_the_empty_tree() {
    let _env = TestEnv::new();
    let commits = all_commits(&fixture_runner(), None, &[]);
    let root = commits.last().expect("root");
    let files = files_of(root, &[]);
    assert_eq!(show(&files), ["A README.md", "A src/app.py"]);
    assert_eq!(files.total, 2);
    for entry in &files.files {
        assert_eq!(entry.file.old_mode, None);
        assert_eq!(entry.file.old_id, None);
        assert_eq!(entry.file.new_mode, Some(0o100644));
        assert!(!entry.file.binary);
    }
    let id = rev(fixture(), &format!("{}:src/app.py", root.id));
    assert_eq!(
        file(&files, "src/app.py").new_id.as_deref(),
        Some(id.as_str())
    );
}

#[test]
fn ac6_rename_is_detected_with_its_source() {
    let _env = TestEnv::new();
    let commit = fixture_commit("rename the application to main");
    let files = files_of(&commit, &[]);
    assert_eq!(show(&files), ["R src/app.py -> src/main.py"]);
    let entry = &files.files[0];
    let parent = &commit.parents[0];
    assert_eq!(
        entry.file.old_id.as_deref(),
        Some(rev(fixture(), &format!("{parent}:src/app.py")).as_str())
    );
    assert_eq!(
        entry.new_id.as_deref(),
        Some(rev(fixture(), &format!("{}:src/main.py", commit.id)).as_str())
    );
    assert_eq!(entry.file.old_mode, Some(0o100644));
    assert_eq!(entry.file.new_mode, Some(0o100644));
}

#[test]
fn ac6_binary_file_is_flagged() {
    let _env = TestEnv::new();
    let commit = fixture_commit("add the logo and the run script");
    let files = files_of(&commit, &[]);
    assert_eq!(show(&files), ["A assets/logo.png", "A run.sh"]);
    assert!(file(&files, "assets/logo.png").file.binary);
    assert!(!file(&files, "run.sh").file.binary);
}

#[test]
fn ac6_mode_change_has_both_modes() {
    let _env = TestEnv::new();
    let commit = fixture_commit("make the run script executable");
    let files = files_of(&commit, &[]);
    assert_eq!(show(&files), ["M run.sh"]);
    let entry = &files.files[0];
    assert_eq!(entry.file.old_mode, Some(0o100644));
    assert_eq!(entry.file.new_mode, Some(0o100755));
    assert!(!entry.file.binary);
    assert_eq!(entry.file.old_id.as_deref(), entry.new_id.as_deref());
}

#[test]
fn ac6_merge_is_listed_against_its_first_parent() {
    let _env = TestEnv::new();
    let merge = fixture_commit("Merge branch 'topic'");
    let files = files_of(&merge, &[]);
    assert_eq!(show(&files), ["A docs/topic.md", "M src/main.py"]);
    assert_eq!(files.total, 2);
    let first_parent = &merge.parents[0];
    let main_py = file(&files, "src/main.py");
    assert_eq!(
        main_py.file.old_id.as_deref(),
        Some(rev(fixture(), &format!("{first_parent}:src/main.py")).as_str())
    );
    assert_eq!(
        main_py.new_id.as_deref(),
        Some(rev(fixture(), &format!("{}:src/main.py", merge.id)).as_str())
    );
}

#[test]
fn ac6_both_sides_are_read_with_cat_file() {
    let _env = TestEnv::new();
    let runner = fixture_runner();
    let commit = fixture_commit("greet the reader and say so in the guide");
    let files = files_of(&commit, &[]);
    assert_eq!(show(&files), ["M docs/guide.md", "M src/main.py"]);
    for entry in &files.files {
        let path = entry.file.path.to_str().expect("utf-8");
        let old = read_blob(
            &runner,
            &entry.file.path,
            entry.file.old_id.as_deref().unwrap(),
        )
        .expect("left");
        let new =
            read_blob(&runner, &entry.file.path, entry.new_id.as_deref().unwrap()).expect("right");
        assert_eq!(
            old,
            git_in(
                fixture(),
                &["show", &format!("{}:{path}", commit.parents[0])]
            )
        );
        assert_eq!(
            new,
            git_in(fixture(), &["show", &format!("{}:{path}", commit.id)])
        );
        assert_ne!(old, new);
    }
}

#[test]
fn ac6_a_commit_that_changes_nothing_has_no_files() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("empty");
    repo.git(&["commit", "-q", "--allow-empty", "-m", "nothing"]);
    let commit = all_commits(&repo.runner(), None, &[]).remove(0);
    let files = list_commit_files(&repo.runner(), &commit, &[]).expect("files");
    assert!(files.files.is_empty());
    assert_eq!(files.total, 0);
}

#[test]
fn ac6_deleted_file_has_no_right_side() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("deleted");
    repo.git(&["rm", "-q", "README"]);
    repo.git(&["commit", "-q", "-m", "remove the readme"]);
    let commit = all_commits(&repo.runner(), None, &[]).remove(0);
    let files = list_commit_files(&repo.runner(), &commit, &[]).expect("files");
    assert_eq!(show(&files), ["D README"]);
    let entry = &files.files[0];
    assert_eq!(entry.new_id, None);
    assert_eq!(entry.file.new_mode, None);
    assert_eq!(entry.file.old_mode, Some(0o100644));
    assert!(entry.file.old_id.is_some());
}

#[test]
fn ac6_rename_detection_follows_diff_renames() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("norename");
    repo.git(&["config", "diff.renames", "false"]);
    repo.git(&["mv", "README", "README.md"]);
    repo.git(&["commit", "-q", "-m", "rename the readme"]);
    let commit = all_commits(&repo.runner(), None, &[]).remove(0);
    let files = list_commit_files(&repo.runner(), &commit, &[]).expect("files");
    assert_eq!(show(&files), ["D README", "A README.md"]);
}

#[test]
fn ac6_symlink_type_change_and_submodule_keep_their_modes() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("special");
    repo.write("target.txt", b"t\n");
    repo.commit_all("add a target");
    symlink("target.txt", repo.root.join("link")).expect("symlink");
    repo.commit_all("add a link");
    let added = all_commits(&repo.runner(), None, &[]).remove(0);
    let files = list_commit_files(&repo.runner(), &added, &[]).expect("files");
    assert_eq!(show(&files), ["A link"]);
    assert_eq!(files.files[0].file.new_mode, Some(0o120000));
    assert_eq!(
        files.files[0].new_id.as_deref(),
        Some(rev(&repo.root, "HEAD:link").as_str())
    );

    // A regular file that becomes a symlink.
    std::fs::remove_file(repo.root.join("target.txt")).expect("remove");
    symlink("link", repo.root.join("target.txt")).expect("symlink");
    repo.commit_all("make the target a link");
    let changed = all_commits(&repo.runner(), None, &[]).remove(0);
    let files = list_commit_files(&repo.runner(), &changed, &[]).expect("files");
    assert_eq!(show(&files), ["T target.txt"]);
    assert_eq!(files.files[0].file.old_mode, Some(0o100644));
    assert_eq!(files.files[0].file.new_mode, Some(0o120000));

    // A submodule entry, a gitlink.
    let head = rev(&repo.root, "HEAD");
    repo.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("160000,{head},sub"),
    ]);
    repo.git(&["commit", "-q", "-m", "add a submodule"]);
    let sub = all_commits(&repo.runner(), None, &[]).remove(0);
    let files = list_commit_files(&repo.runner(), &sub, &[]).expect("files");
    assert_eq!(show(&files), ["A sub"]);
    assert_eq!(files.files[0].file.new_mode, Some(0o160000));
    assert_eq!(files.files[0].new_id.as_deref(), Some(head.as_str()));
}

#[test]
fn ac6_paths_are_relative_to_the_root_from_a_subdirectory() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("relative");
    repo.git(&["config", "diff.relative", "true"]);
    repo.write("docs/a.txt", b"a\n");
    repo.write("other.txt", b"o\n");
    repo.commit_all("add files");
    let runner = GitRunner::new(repo.root.join("docs"));
    let commit = all_commits(&runner, None, &[]).remove(0);
    let files = list_commit_files(&runner, &commit, &[]).expect("files");
    assert_eq!(show(&files), ["A docs/a.txt", "A other.txt"]);
}

#[test]
fn ac6_an_executable_bit_in_the_working_tree_is_irrelevant() {
    // The listing reads two trees, never the working tree.
    let _env = TestEnv::new();
    let repo = TestRepo::new("worktree");
    repo.write("x.sh", b"#!/bin/sh\n");
    repo.commit_all("add x");
    std::fs::set_permissions(
        repo.root.join("x.sh"),
        std::fs::Permissions::from_mode(0o755),
    )
    .expect("chmod");
    std::fs::write(repo.root.join("README"), b"edited\n").expect("edit");
    let commit = all_commits(&repo.runner(), None, &[]).remove(0);
    let files = list_commit_files(&repo.runner(), &commit, &[]).expect("files");
    assert_eq!(show(&files), ["A x.sh"]);
    assert_eq!(files.files[0].file.new_mode, Some(0o100644));
}

// ---- AC7: paths ------------------------------------------------------------------------------

#[test]
fn ac7_paths_keep_only_the_matching_files_and_count_them_all() {
    let _env = TestEnv::new();
    let commit = fixture_commit("greet the reader and say so in the guide");
    let files = files_of(&commit, &["docs"]);
    assert_eq!(show(&files), ["M docs/guide.md"]);
    assert_eq!(files.total, 2);
}

#[test]
fn ac7_a_commit_with_no_matching_file_lists_none_but_counts_its_files() {
    let _env = TestEnv::new();
    let commit = fixture_commit("rename the application to main");
    let files = files_of(&commit, &["docs"]);
    assert!(files.files.is_empty());
    assert_eq!(files.total, 1);
}

#[test]
fn ac7_without_paths_the_total_is_the_number_of_files() {
    let _env = TestEnv::new();
    let commit = fixture_commit("add the documentation");
    let files = files_of(&commit, &[]);
    assert_eq!(show(&files), ["A docs/guide.md", "A docs/index.md"]);
    assert_eq!(files.total, 2);
    let limited = files_of(&commit, &["docs"]);
    assert_eq!(limited, files);
}

#[test]
fn ac7_paths_match_as_diff_tree_matches_them() {
    // Limiting to the new path alone hides the rename's source, so git reports an addition.
    let _env = TestEnv::new();
    let commit = fixture_commit("rename the application to main");
    let files = files_of(&commit, &["src/main.py"]);
    assert_eq!(show(&files), ["A src/main.py"]);
    assert_eq!(files.total, 1);
}

// ---- AC8: the fixture's cases, through the walk ----------------------------------------------

#[test]
fn ac8_a_range_walks_only_its_commits() {
    let _env = TestEnv::new();
    let commits = all_commits(&fixture_runner(), Some("topic~2..topic"), &[]);
    let subjects: Vec<&str> = commits.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["document the topic", "greet the topic"]);
    let ids = lines(git_in(fixture(), &["rev-list", "topic~2..topic"]));
    assert_eq!(
        commits.iter().map(|c| c.id.clone()).collect::<Vec<_>>(),
        ids
    );
}

#[test]
fn ac8_paths_limit_the_walk() {
    let _env = TestEnv::new();
    let commits = all_commits(&fixture_runner(), None, &["docs"]);
    let expected = lines(git_in(fixture(), &["log", "--format=%H", "--", "docs"]));
    assert_eq!(expected.len(), 3);
    assert_eq!(
        commits.iter().map(|c| c.id.clone()).collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn ac8_a_range_with_paths() {
    let _env = TestEnv::new();
    let commits = all_commits(&fixture_runner(), Some("v0.1..main"), &["docs"]);
    let expected = lines(git_in(
        fixture(),
        &["log", "--format=%H", "v0.1..main", "--", "docs"],
    ));
    assert_eq!(
        commits.iter().map(|c| c.id.clone()).collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn ac8_the_walk_reads_the_repository_of_the_runner() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("other");
    let commits = all_commits(&repo.runner(), None, &[]);
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0].subject, "initial");
    assert_eq!(commits[0].author_name, "Test Author");
}

#[test]
fn ac8_commit_pages_and_files_types_are_plain_data() {
    // The walk gives owned data that can be kept and compared.
    let _env = TestEnv::new();
    let page: CommitPage = CommitWalk::new(Some("topic~1..topic"), &[])
        .next_page(&fixture_runner())
        .expect("page");
    assert_eq!(page.clone(), page);
}
