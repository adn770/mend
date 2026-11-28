//! S015: unmerged files: stages, in-progress operation, labels (D022, D034, D038, D042, D061,
//! D063). Every expected id, short id and branch name comes from git itself.

#[allow(dead_code)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{TestEnv, TestRepo, git_in};
use mend_core::git::{
    ConflictSide, GitRunner, Operation, UnmergedFile, conflict_labels, detect_operation,
    list_changes, list_unmerged, parse_unmerged, read_conflict_version,
};

const ZERO: &str = "0000000000000000000000000000000000000000";
const H1: &str = "1111111111111111111111111111111111111111";
const H2: &str = "2222222222222222222222222222222222222222";
const H3: &str = "3333333333333333333333333333333333333333";

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf-8").trim().to_string()
}

/// Runs git in `dir` and returns the output whatever the exit status: a conflicting merge exits
/// non-zero on purpose.
fn git_try(dir: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("spawn git")
}

/// Runs a command that must stop on a conflict.
fn git_conflicts(dir: &Path, args: &[&str]) {
    let out = git_try(dir, args);
    assert!(!out.status.success(), "git {args:?} did not conflict");
}

fn rev(repo: &TestRepo, rev: &str) -> String {
    text(repo.git(&["rev-parse", rev]))
}

fn short(dir: &Path, rev: &str) -> String {
    text(git_in(dir, &["rev-parse", "--short", rev]))
}

fn git_dir_has(repo: &TestRepo, name: &str) -> bool {
    let p = text(repo.git(&["rev-parse", "--git-path", name]));
    let p = PathBuf::from(p);
    let p = if p.is_absolute() {
        p
    } else {
        repo.root.join(p)
    };
    p.exists()
}

/// `main` and `other` both change `f.txt` from `base`; the current branch is `main`.
fn diverge(repo: &TestRepo, base: &[u8], ours: &[u8], theirs: &[u8]) {
    repo.write("f.txt", base);
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("f.txt", theirs);
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("f.txt", ours);
    repo.commit_all("ours");
}

fn plain_diverge(repo: &TestRepo) {
    diverge(repo, b"a\nb\nc\n", b"a\nO\nc\n", b"a\nT\nc\n");
}

/// A merge of `other` into `main` stopped on a conflict in `f.txt`.
fn merge_conflict() -> TestRepo {
    let repo = TestRepo::new("merge");
    plain_diverge(&repo);
    git_conflicts(&repo.root, &["merge", "other"]);
    repo
}

/// A rebase of `other` onto `main` stopped on `f.txt`; the current branch is `other`.
fn rebase_conflict() -> TestRepo {
    let repo = TestRepo::new("rebase");
    plain_diverge(&repo);
    repo.git(&["checkout", "-q", "other"]);
    git_conflicts(&repo.root, &["rebase", "main"]);
    repo
}

fn cherry_pick_conflict() -> TestRepo {
    let repo = TestRepo::new("pick");
    plain_diverge(&repo);
    git_conflicts(&repo.root, &["cherry-pick", "other"]);
    repo
}

/// Reverting the middle commit of three changes to the same line conflicts.
fn revert_conflict() -> TestRepo {
    let repo = TestRepo::new("revert");
    for (n, content) in ["one\n", "two\n", "three\n"].iter().enumerate() {
        repo.write("f.txt", content.as_bytes());
        repo.commit_all(&format!("c{n}"));
    }
    git_conflicts(&repo.root, &["revert", "--no-edit", "HEAD~1"]);
    repo
}

/// `f.txt` conflicts, then is reached again by `git stash pop`, with no operation in progress.
fn stash_pop_conflict() -> TestRepo {
    let repo = TestRepo::new("stash");
    repo.write("f.txt", b"a\nb\nc\n");
    repo.commit_all("base");
    repo.write("f.txt", b"a\nS\nc\n");
    repo.git(&["stash", "push", "-q"]);
    repo.write("f.txt", b"a\nQ\nc\n");
    repo.commit_all("q");
    git_conflicts(&repo.root, &["stash", "pop"]);
    repo
}

fn one(files: Vec<UnmergedFile>) -> UnmergedFile {
    assert_eq!(files.len(), 1, "{files:?}");
    files.into_iter().next().expect("one")
}

fn nul(parts: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in parts {
        out.extend_from_slice(p.as_bytes());
        out.push(0);
    }
    out
}

fn ids(file: &UnmergedFile) -> (Option<&str>, Option<&str>, Option<&str>) {
    (
        file.ancestor.as_ref().map(|v| v.id.as_str()),
        file.ours.as_ref().map(|v| v.id.as_str()),
        file.theirs.as_ref().map(|v| v.id.as_str()),
    )
}

// AC1

#[test]
fn ac1_parses_a_u_line() {
    let line = format!("u UU N... 100644 100644 100644 100644 {H1} {H2} {H3} f.txt");
    let file = one(parse_unmerged(&nul(&[&line])).expect("parse"));
    assert_eq!(file.path, PathBuf::from("f.txt"));
    assert_eq!(file.xy, "UU");
    assert_eq!(ids(&file), (Some(H1), Some(H2), Some(H3)));
    assert_eq!(file.ancestor.as_ref().map(|v| v.mode), Some(0o100644));
    assert!(!file.is_submodule());
}

#[test]
fn ac1_path_with_spaces_is_kept_whole() {
    let line = format!("u UU N... 100644 100644 100644 100644 {H1} {H2} {H3} a dir/my file.txt");
    let file = one(parse_unmerged(&nul(&[&line])).expect("parse"));
    assert_eq!(file.path, PathBuf::from("a dir/my file.txt"));
}

/// Under `-z` git prints paths raw: no quoting, no escaped newline, no octal escapes.
const ODD_PATH: &str = "odd dir/line\nbreak \"quoted\" caf\u{e9}.txt";

#[test]
fn ac1_path_with_newline_quote_and_non_ascii_is_read_raw() {
    let line = format!("u UU N... 100644 100644 100644 100644 {H1} {H2} {H3} {ODD_PATH}");
    let next = format!("u UU N... 100644 100644 100644 100644 {H1} {H2} {H3} next.txt");
    let files = parse_unmerged(&nul(&[&line, &next])).expect("parse");
    assert_eq!(
        paths_of(&files),
        vec![PathBuf::from(ODD_PATH), PathBuf::from("next.txt")]
    );
}

#[test]
fn ac1_real_conflict_on_a_path_with_newline_quote_and_non_ascii() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("oddpath");
    repo.write(ODD_PATH, b"base\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write(ODD_PATH, b"theirs\n");
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    repo.write(ODD_PATH, b"ours\n");
    repo.commit_all("ours");
    git_conflicts(&repo.root, &["merge", "other"]);
    let r = repo.runner();
    let file = one(list_unmerged(&r, &[]).expect("list"));
    assert_eq!(file.path, PathBuf::from(ODD_PATH));
    assert_eq!(file.xy, "UU");
    assert_eq!(
        read_conflict_version(&r, &file, ConflictSide::Theirs).expect("read"),
        b"theirs\n"
    );
}

#[test]
fn ac1_merge_conflict_gives_path_xy_and_stage_ids() {
    let _env = TestEnv::new();
    let repo = merge_conflict();
    let file = one(list_unmerged(&repo.runner(), &[]).expect("list"));
    assert_eq!(file.path, PathBuf::from("f.txt"));
    assert_eq!(file.xy, "UU");
    let (s1, s2, s3) = (
        rev(&repo, ":1:f.txt"),
        rev(&repo, ":2:f.txt"),
        rev(&repo, ":3:f.txt"),
    );
    assert_eq!(ids(&file), (Some(&*s1), Some(&*s2), Some(&*s3)));
    assert_eq!(s2, rev(&repo, "main:f.txt"));
    assert_eq!(s3, rev(&repo, "other:f.txt"));
    assert_eq!(file.ours.as_ref().map(|v| v.mode), Some(0o100644));
}

// AC2

#[test]
fn ac2_other_lines_are_skipped_around_u_lines() {
    let u1 = format!("u UU N... 100644 100644 100644 100644 {H1} {H2} {H3} first.txt");
    let u2 = format!("u UU N... 100644 100644 100644 100644 {H3} {H2} {H1} last.txt");
    let ordinary = format!("1 .M N... 100644 100644 100644 {H1} {H1} changed.txt");
    let renamed = format!("2 R. N... 100644 100644 100644 {H1} {H1} R100 new name.txt");
    let status = nul(&[
        "# branch.oid abc",
        &ordinary,
        &u1,
        &renamed,
        "old name.txt",
        &u2,
        "? untracked.txt",
    ]);
    let files = parse_unmerged(&status).expect("parse");
    let paths: Vec<_> = files.iter().map(|f| f.path.clone()).collect();
    assert_eq!(
        paths,
        vec![PathBuf::from("first.txt"), PathBuf::from("last.txt")]
    );
    assert_eq!(ids(&files[1]), (Some(H3), Some(H2), Some(H1)));
}

#[test]
fn ac2_rename_whose_old_path_looks_like_a_u_line_is_not_read_as_one() {
    let renamed = format!("2 R. N... 100644 100644 100644 {H1} {H1} R100 new.txt");
    let fake = format!("u UU N... 100644 100644 100644 100644 {H1} {H2} {H3} fake.txt");
    let files = parse_unmerged(&nul(&[&renamed, &fake])).expect("parse");
    assert!(files.is_empty(), "{files:?}");
}

#[test]
fn ac2_real_status_with_rename_untracked_and_modified_returns_only_the_conflict() {
    let _env = TestEnv::new();
    let repo = merge_conflict();
    repo.git(&["mv", "README", "README2"]);
    repo.write("untracked.txt", b"u\n");
    let status = repo.git(&["status", "--porcelain=v2", "-z"]);
    let lines: Vec<&[u8]> = status.split(|b| *b == 0).collect();
    assert!(
        lines.iter().any(|l| l.starts_with(b"2 ")),
        "fixture has a rename"
    );
    assert!(
        lines.iter().any(|l| l.starts_with(b"? ")),
        "fixture has an untracked file"
    );
    let file = one(list_unmerged(&repo.runner(), &[]).expect("list"));
    assert_eq!(file.path, PathBuf::from("f.txt"));
}

// AC3

#[test]
fn ac3_parse_marks_zero_mode_versions_absent() {
    let add_add = format!("u AA N... 000000 100644 100644 100644 {ZERO} {H2} {H3} n.txt");
    let ours_deleted = format!("u DU N... 100644 000000 100644 100644 {H1} {ZERO} {H3} a.txt");
    let theirs_deleted = format!("u UD N... 100644 100644 000000 100644 {H1} {H2} {ZERO} b.txt");
    let files = parse_unmerged(&nul(&[&add_add, &ours_deleted, &theirs_deleted])).expect("parse");
    assert_eq!(files.len(), 3);
    assert_eq!(ids(&files[0]), (None, Some(H2), Some(H3)));
    assert_eq!(ids(&files[1]), (Some(H1), None, Some(H3)));
    assert_eq!(ids(&files[2]), (Some(H1), Some(H2), None));
    assert_eq!(files[0].xy, "AA");
    assert_eq!(files[1].xy, "DU");
    assert_eq!(files[2].xy, "UD");
}

#[test]
fn ac3_versions_are_in_cycle_order_without_absent_ones() {
    let add_add = format!("u AA N... 000000 100644 100644 100644 {ZERO} {H2} {H3} n.txt");
    let ours_deleted = format!("u DU N... 100644 000000 100644 100644 {H1} {ZERO} {H3} a.txt");
    let theirs_deleted = format!("u UD N... 100644 100644 000000 100644 {H1} {H2} {ZERO} b.txt");
    let all = format!("u UU N... 100644 100644 100644 100644 {H1} {H2} {H3} c.txt");
    let files =
        parse_unmerged(&nul(&[&add_add, &ours_deleted, &theirs_deleted, &all])).expect("parse");
    use ConflictSide::{Ancestor, Ours, Theirs};
    assert_eq!(files[0].versions(), vec![Ours, Theirs]);
    assert_eq!(files[1].versions(), vec![Theirs, Ancestor]);
    assert_eq!(files[2].versions(), vec![Ours, Ancestor]);
    assert_eq!(files[3].versions(), vec![Ours, Theirs, Ancestor]);
}

#[test]
fn ac3_real_add_add_conflict_has_no_ancestor() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("addadd");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("n.txt", b"theirs\n");
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("n.txt", b"ours\n");
    repo.commit_all("ours");
    git_conflicts(&repo.root, &["merge", "other"]);
    let file = one(list_unmerged(&repo.runner(), &[]).expect("list"));
    assert_eq!(file.xy, "AA");
    assert!(file.ancestor.is_none());
    assert_eq!(
        file.ours.as_ref().map(|v| v.id.clone()),
        Some(rev(&repo, ":2:n.txt"))
    );
    assert_eq!(
        file.versions(),
        vec![ConflictSide::Ours, ConflictSide::Theirs]
    );
}

/// `del.txt` is modified on `main` and deleted on `other`; `gone.txt` the other way round.
fn delete_modify_conflict() -> TestRepo {
    let repo = TestRepo::new("delmod");
    repo.write("del.txt", b"x\n");
    repo.write("gone.txt", b"y\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.git(&["rm", "-q", "del.txt"]);
    repo.write("gone.txt", b"z\n");
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("del.txt", b"xx\n");
    repo.git(&["rm", "-q", "gone.txt"]);
    repo.commit_all("ours");
    git_conflicts(&repo.root, &["merge", "other"]);
    repo
}

#[test]
fn ac3_real_delete_modify_conflicts_lack_the_deleting_side() {
    let _env = TestEnv::new();
    let repo = delete_modify_conflict();
    let files = list_unmerged(&repo.runner(), &[]).expect("list");
    assert_eq!(files.len(), 2, "{files:?}");
    let by = |name: &str| {
        files
            .iter()
            .find(|f| f.path == Path::new(name))
            .expect(name)
    };
    let del = by("del.txt");
    assert_eq!(del.xy, "UD");
    assert!(del.theirs.is_none() && del.ours.is_some() && del.ancestor.is_some());
    assert_eq!(
        del.versions(),
        vec![ConflictSide::Ours, ConflictSide::Ancestor]
    );
    let gone = by("gone.txt");
    assert_eq!(gone.xy, "DU");
    assert!(gone.ours.is_none() && gone.theirs.is_some() && gone.ancestor.is_some());
    assert_eq!(
        gone.versions(),
        vec![ConflictSide::Theirs, ConflictSide::Ancestor]
    );
}

#[test]
fn ac4_a_deleted_side_reads_empty() {
    let _env = TestEnv::new();
    let repo = delete_modify_conflict();
    let r = repo.runner();
    let files = list_unmerged(&r, &[]).expect("list");
    let by = |name: &str| {
        files
            .iter()
            .find(|f| f.path == Path::new(name))
            .expect(name)
    };
    let read = |file, side| read_conflict_version(&r, file, side).expect("read");
    let del = by("del.txt");
    assert_eq!(read(del, ConflictSide::Theirs), b"");
    assert_eq!(read(del, ConflictSide::Ours), b"xx\n");
    let gone = by("gone.txt");
    assert_eq!(read(gone, ConflictSide::Ours), b"");
    assert_eq!(read(gone, ConflictSide::Theirs), b"z\n");
}

// AC4

#[test]
fn ac4_versions_read_in_working_tree_form() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("crlf");
    repo.write(".gitattributes", b"f.txt text eol=crlf\n");
    plain_diverge(&repo);
    git_conflicts(&repo.root, &["merge", "other"]);
    let r = repo.runner();
    let file = one(list_unmerged(&r, &[]).expect("list"));
    let read = |side| read_conflict_version(&r, &file, side).expect("read");
    assert_eq!(read(ConflictSide::Ours), b"a\r\nO\r\nc\r\n");
    assert_eq!(read(ConflictSide::Theirs), b"a\r\nT\r\nc\r\n");
    assert_eq!(read(ConflictSide::Ancestor), b"a\r\nb\r\nc\r\n");
}

#[test]
fn ac4_absent_version_reads_empty() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("absent");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("n.txt", b"theirs\n");
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("n.txt", b"ours\n");
    repo.commit_all("ours");
    git_conflicts(&repo.root, &["merge", "other"]);
    let r = repo.runner();
    let file = one(list_unmerged(&r, &[]).expect("list"));
    assert_eq!(
        read_conflict_version(&r, &file, ConflictSide::Ancestor).expect("read"),
        b""
    );
    assert_eq!(
        read_conflict_version(&r, &file, ConflictSide::Ours).expect("read"),
        b"ours\n"
    );
}

// AC5

#[test]
fn ac5_detects_each_operation() {
    let _env = TestEnv::new();
    let cases = [
        (merge_conflict(), "MERGE_HEAD", Operation::Merge),
        (rebase_conflict(), "REBASE_HEAD", Operation::Rebase),
        (
            cherry_pick_conflict(),
            "CHERRY_PICK_HEAD",
            Operation::CherryPick,
        ),
        (revert_conflict(), "REVERT_HEAD", Operation::Revert),
    ];
    for (repo, state_file, expected) in cases {
        assert!(git_dir_has(&repo, state_file), "fixture has {state_file}");
        assert_eq!(
            detect_operation(&repo.runner()).expect("detect"),
            Some(expected),
            "{state_file}"
        );
    }
}

#[test]
fn ac5_detects_a_rebase_with_the_apply_backend() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("apply");
    plain_diverge(&repo);
    repo.git(&["checkout", "-q", "other"]);
    git_conflicts(&repo.root, &["rebase", "--apply", "main"]);
    assert!(git_dir_has(&repo, "rebase-apply"));
    assert_eq!(
        detect_operation(&repo.runner()).expect("detect"),
        Some(Operation::Rebase)
    );
}

#[test]
fn ac5_no_operation_in_a_clean_repository() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("clean");
    assert_eq!(detect_operation(&repo.runner()).expect("detect"), None);
}

/// A linked worktree `wt` of `repo` on branch `wt-branch`, started at `other`.
fn linked_worktree(repo: &TestRepo) -> PathBuf {
    let wt = repo.root.parent().expect("parent").join("wt");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "wt-branch",
        wt.to_str().expect("utf-8"),
        "other",
    ]);
    assert!(
        wt.join(".git").is_file(),
        "a linked worktree has a .git file"
    );
    wt
}

#[test]
fn ac5_detects_operations_inside_a_linked_worktree() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("wt");
    plain_diverge(&repo);
    let wt = linked_worktree(&repo);
    let r = GitRunner::new(&wt);

    git_conflicts(&wt, &["rebase", "main"]);
    assert!(!wt.join(".git").join("rebase-merge").exists());
    assert_eq!(
        detect_operation(&r).expect("detect"),
        Some(Operation::Rebase)
    );
    assert_eq!(
        one(list_unmerged(&r, &[]).expect("list")).path,
        PathBuf::from("f.txt")
    );
    git_in(&wt, &["rebase", "--abort"]);
    assert_eq!(detect_operation(&r).expect("detect"), None);

    git_conflicts(&wt, &["merge", "main"]);
    assert_eq!(
        detect_operation(&r).expect("detect"),
        Some(Operation::Merge)
    );
    git_in(&wt, &["merge", "--abort"]);

    git_conflicts(&wt, &["cherry-pick", "main"]);
    assert_eq!(
        detect_operation(&r).expect("detect"),
        Some(Operation::CherryPick)
    );
}

#[test]
fn ac5_detects_a_revert_inside_a_linked_worktree() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("wt-revert");
    plain_diverge(&repo);
    let wt = linked_worktree(&repo);
    let r = GitRunner::new(&wt);
    for (n, content) in ["one\n", "two\n", "three\n"].iter().enumerate() {
        fs::write(wt.join("f.txt"), content).expect("write");
        git_in(&wt, &["commit", "-q", "-a", "-m", &format!("w{n}")]);
    }
    git_conflicts(&wt, &["revert", "--no-edit", "HEAD~1"]);
    assert!(!repo.root.join(".git").join("REVERT_HEAD").exists());
    assert_eq!(
        detect_operation(&r).expect("detect"),
        Some(Operation::Revert)
    );
    let id = short(&wt, "REVERT_HEAD");
    let labels = conflict_labels(&r).expect("labels");
    assert_eq!(
        labels.theirs,
        format!("theirs: reverted (REVERT_HEAD {id})")
    );
}

// AC6

#[test]
fn ac6_merge_labels() {
    let _env = TestEnv::new();
    let repo = merge_conflict();
    let labels = conflict_labels(&repo.runner()).expect("labels");
    assert_eq!(labels.ours, "ours (HEAD)");
    assert_eq!(labels.theirs, "theirs (MERGE_HEAD other)");
}

#[test]
fn ac6_rebase_labels() {
    let mut env = TestEnv::new();
    env.set("GIT_CONFIG_COUNT", "1");
    env.set("GIT_CONFIG_KEY_0", "core.abbrev");
    env.set("GIT_CONFIG_VALUE_0", "12");
    let repo = rebase_conflict();
    let id = short(&repo.root, "REBASE_HEAD");
    assert_eq!(id.len(), 12, "git's own abbreviation here is 12 characters");
    let labels = conflict_labels(&repo.runner()).expect("labels");
    assert_eq!(labels.ours, "ours: upstream (HEAD)");
    assert_eq!(
        labels.theirs,
        format!("theirs: your commit (REBASE_HEAD {id})")
    );
}

#[test]
fn ac6_rebase_labels_with_the_apply_backend() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("apply-labels");
    plain_diverge(&repo);
    repo.git(&["checkout", "-q", "other"]);
    git_conflicts(&repo.root, &["rebase", "--apply", "main"]);
    assert!(git_dir_has(&repo, "rebase-apply"));
    let id = short(&repo.root, "REBASE_HEAD");
    let labels = conflict_labels(&repo.runner()).expect("labels");
    assert_eq!(labels.ours, "ours: upstream (HEAD)");
    assert_eq!(
        labels.theirs,
        format!("theirs: your commit (REBASE_HEAD {id})")
    );
    assert_eq!(labels.ancestor, "ancestor");
}

#[test]
fn ac6_cherry_pick_labels() {
    let mut env = TestEnv::new();
    env.set("GIT_CONFIG_COUNT", "1");
    env.set("GIT_CONFIG_KEY_0", "core.abbrev");
    env.set("GIT_CONFIG_VALUE_0", "12");
    let repo = cherry_pick_conflict();
    let id = short(&repo.root, "CHERRY_PICK_HEAD");
    let labels = conflict_labels(&repo.runner()).expect("labels");
    assert_eq!(labels.ours, "ours (HEAD)");
    assert_eq!(
        labels.theirs,
        format!("theirs: picked (CHERRY_PICK_HEAD {id})")
    );
}

#[test]
fn ac6_revert_labels() {
    let mut env = TestEnv::new();
    env.set("GIT_CONFIG_COUNT", "1");
    env.set("GIT_CONFIG_KEY_0", "core.abbrev");
    env.set("GIT_CONFIG_VALUE_0", "12");
    let repo = revert_conflict();
    let id = short(&repo.root, "REVERT_HEAD");
    let labels = conflict_labels(&repo.runner()).expect("labels");
    assert_eq!(labels.ours, "ours (HEAD)");
    assert_eq!(
        labels.theirs,
        format!("theirs: reverted (REVERT_HEAD {id})")
    );
}

#[test]
fn ac6_the_ancestor_label_says_ancestor_never_base() {
    let _env = TestEnv::new();
    for repo in [
        merge_conflict(),
        rebase_conflict(),
        cherry_pick_conflict(),
        revert_conflict(),
        stash_pop_conflict(),
    ] {
        let labels = conflict_labels(&repo.runner()).expect("labels");
        assert!(labels.ancestor.contains("ancestor"), "{}", labels.ancestor);
        assert!(
            !labels.ancestor.to_lowercase().contains("base"),
            "{}",
            labels.ancestor
        );
    }
}

// AC7

#[test]
fn ac7_rebase_ours_is_upstream_and_theirs_is_the_users_commit() {
    let _env = TestEnv::new();
    let repo = rebase_conflict();
    let r = repo.runner();
    let labels = conflict_labels(&r).expect("labels");
    assert!(labels.ours.starts_with("ours: upstream"), "{}", labels.ours);
    assert!(
        labels
            .theirs
            .starts_with("theirs: your commit (REBASE_HEAD "),
        "{}",
        labels.theirs
    );
    // The stage numbers are those of a merge: stage 2 is the upstream branch's file, stage 3
    // is the user's own commit.
    let file = one(list_unmerged(&r, &[]).expect("list"));
    assert_eq!(
        file.ours.as_ref().map(|v| v.id.clone()),
        Some(rev(&repo, "main:f.txt"))
    );
    assert_eq!(
        read_conflict_version(&r, &file, ConflictSide::Theirs).expect("read"),
        b"a\nT\nc\n"
    );
    assert_eq!(
        read_conflict_version(&r, &file, ConflictSide::Ours).expect("read"),
        b"a\nO\nc\n"
    );
}

// AC8

/// Conflicts in `top.txt`, `sub/a.txt` and `other/b.txt`.
fn three_conflicts() -> TestRepo {
    let repo = TestRepo::new("paths");
    for p in ["top.txt", "sub/a.txt", "other/b.txt"] {
        repo.write(p, b"base\n");
    }
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    for p in ["top.txt", "sub/a.txt", "other/b.txt"] {
        repo.write(p, b"theirs\n");
    }
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    for p in ["top.txt", "sub/a.txt", "other/b.txt"] {
        repo.write(p, b"ours\n");
    }
    repo.commit_all("ours");
    git_conflicts(&repo.root, &["merge", "other"]);
    repo
}

fn paths_of(files: &[UnmergedFile]) -> Vec<PathBuf> {
    files.iter().map(|f| f.path.clone()).collect()
}

#[test]
fn ac8_paths_limit_the_unmerged_files() {
    let _env = TestEnv::new();
    let repo = three_conflicts();
    let r = repo.runner();
    let all = list_unmerged(&r, &[]).expect("list");
    assert_eq!(
        paths_of(&all),
        vec![
            PathBuf::from("other/b.txt"),
            PathBuf::from("sub/a.txt"),
            PathBuf::from("top.txt")
        ]
    );
    let sub = list_unmerged(&r, &[PathBuf::from("sub")]).expect("list");
    assert_eq!(paths_of(&sub), vec![PathBuf::from("sub/a.txt")]);
    let two = list_unmerged(&r, &[PathBuf::from("top.txt"), PathBuf::from("other")]).expect("list");
    assert_eq!(
        paths_of(&two),
        vec![PathBuf::from("other/b.txt"), PathBuf::from("top.txt")]
    );
}

#[test]
fn ac8_paths_are_relative_to_the_current_directory_and_results_to_the_root() {
    let _env = TestEnv::new();
    let repo = three_conflicts();
    let r = GitRunner::new(repo.root.join("sub"));
    let files = list_unmerged(&r, &[PathBuf::from(".")]).expect("list");
    assert_eq!(paths_of(&files), vec![PathBuf::from("sub/a.txt")]);
}

#[test]
fn ac8_no_conflict_gives_an_empty_result() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("none");
    assert!(list_unmerged(&repo.runner(), &[]).expect("list").is_empty());
    let repo = three_conflicts();
    let none = list_unmerged(&repo.runner(), &[PathBuf::from("nothing-here")]).expect("list");
    assert!(none.is_empty());
}

// AC9

/// `list_unmerged` takes no comparison, so `--staged` and `--base` cannot reach it by
/// construction; this checks that listing the review under each comparison leaves the lookup's
/// result unchanged.
#[test]
fn ac9_same_entries_whatever_the_comparison() {
    let _env = TestEnv::new();
    let repo = merge_conflict();
    let r = repo.runner();
    let before = list_unmerged(&r, &[]).expect("list");
    // `git diff HEAD` lists the conflicted file as an ordinary modification (D042).
    let review = list_changes(&r, "HEAD", false, &[]).expect("changes");
    assert!(review.entries.iter().any(|e| e.path == Path::new("f.txt")));
    list_changes(&r, "HEAD", true, &[]).expect("staged changes");
    let first = text(repo.git(&["rev-parse", "HEAD~1"]));
    list_changes(&r, &first, false, &[]).expect("changes against a base");
    assert_eq!(list_unmerged(&r, &[]).expect("list"), before);
    assert_eq!(one(before).path, PathBuf::from("f.txt"));
}

// AC10

#[test]
fn ac10_merge_label_uses_name_rev() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("namerev");
    plain_diverge(&repo);
    repo.git(&["tag", "v1", "other"]);
    repo.git(&["branch", "-q", "-D", "other"]);
    git_conflicts(&repo.root, &["merge", "v1"]);
    let name = text(repo.git(&["name-rev", "--name-only", "MERGE_HEAD"]));
    assert_ne!(name, "undefined", "fixture: git finds a name");
    let labels = conflict_labels(&repo.runner()).expect("labels");
    assert_eq!(labels.theirs, format!("theirs (MERGE_HEAD {name})"));
}

#[test]
fn ac10_without_a_name_the_label_shows_gits_own_short_id() {
    let mut env = TestEnv::new();
    env.set("GIT_CONFIG_COUNT", "1");
    env.set("GIT_CONFIG_KEY_0", "core.abbrev");
    env.set("GIT_CONFIG_VALUE_0", "12");
    let repo = TestRepo::new("noname");
    plain_diverge(&repo);
    let sha = rev(&repo, "other");
    repo.git(&["branch", "-q", "-D", "other"]);
    git_conflicts(&repo.root, &["merge", &sha]);
    let name = text(repo.git(&["name-rev", "--name-only", "MERGE_HEAD"]));
    assert_eq!(name, "undefined", "fixture: git finds no name");
    let id = short(&repo.root, "MERGE_HEAD");
    assert_eq!(id.len(), 12);
    let labels = conflict_labels(&repo.runner()).expect("labels");
    assert_eq!(labels.theirs, format!("theirs (MERGE_HEAD {id})"));
}

// AC11

#[test]
fn ac11_unmerged_without_an_operation_has_plain_labels() {
    let _env = TestEnv::new();
    let repo = stash_pop_conflict();
    let r = repo.runner();
    for state in [
        "MERGE_HEAD",
        "REBASE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
    ] {
        assert!(!git_dir_has(&repo, state), "fixture has no {state}");
    }
    assert_eq!(detect_operation(&r).expect("detect"), None);
    assert_eq!(one(list_unmerged(&r, &[]).expect("list")).xy, "UU");
    let labels = conflict_labels(&r).expect("labels");
    assert_eq!(labels.ours, "ours (HEAD)");
    assert_eq!(labels.theirs, "theirs");
    assert_eq!(labels.ancestor, "ancestor");
}

/// A rebase stopped by a failing `exec`, where git writes no `REBASE_HEAD`, then a `git stash
/// pop` that conflicts in `f.txt`.
fn rebase_stopped_then_stash_pop_conflict() -> TestRepo {
    let repo = TestRepo::new("rebase-stash");
    repo.write("f.txt", b"a\nb\nc\n");
    repo.commit_all("base");
    repo.write("f.txt", b"a\nS\nc\n");
    repo.git(&["stash", "push", "-q"]);
    repo.write("f.txt", b"a\nX\nc\n");
    repo.commit_all("x");
    git_conflicts(&repo.root, &["rebase", "--exec", "false", "HEAD~1"]);
    git_conflicts(&repo.root, &["stash", "pop"]);
    repo
}

#[test]
fn ac11_rebase_stopped_without_rebase_head_has_plain_labels() {
    let _env = TestEnv::new();
    let repo = rebase_stopped_then_stash_pop_conflict();
    assert!(git_dir_has(&repo, "rebase-merge"), "fixture is mid-rebase");
    assert!(
        !git_dir_has(&repo, "REBASE_HEAD"),
        "fixture has no REBASE_HEAD"
    );
    let r = repo.runner();
    assert_eq!(one(list_unmerged(&r, &[]).expect("list")).xy, "UU");
    let labels = conflict_labels(&r).expect("labels");
    assert_eq!(labels.ours, "ours (HEAD)");
    assert_eq!(labels.theirs, "theirs");
    assert_eq!(labels.ancestor, "ancestor");
}

#[test]
fn ac11_checkout_merge_conflict_has_plain_labels_too() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("checkout-m");
    plain_diverge(&repo);
    repo.git(&["checkout", "-q", "-b", "side", "other"]);
    repo.git(&["checkout", "-q", "main"]);
    repo.write("f.txt", b"a\nW\nc\n");
    // Newer git exits 0 here, stashing the change and leaving the conflict.
    git_try(&repo.root, &["checkout", "-m", "side"]);
    assert!(
        !repo.git(&["ls-files", "-u"]).is_empty(),
        "fixture has an unmerged file"
    );
    let r = repo.runner();
    assert_eq!(detect_operation(&r).expect("detect"), None);
    let labels = conflict_labels(&r).expect("labels");
    assert_eq!(labels.ours, "ours (HEAD)");
    assert_eq!(labels.theirs, "theirs");
    assert_eq!(labels.ancestor, "ancestor");
}

// AC12

#[test]
fn ac12_parse_reads_a_submodule_conflict() {
    let line = format!("u UU S... 160000 160000 160000 160000 {H1} {H2} {H3} sub");
    let file = one(parse_unmerged(&nul(&[&line])).expect("parse"));
    assert!(file.is_submodule());
    assert!(file.versions().is_empty());
}

#[test]
fn ac12_real_unmerged_submodule_is_reported_as_one() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("submodule");
    let sub = repo.root.parent().expect("parent").join("subsrc");
    fs::create_dir_all(&sub).expect("mkdir");
    git_in(&sub, &["init", "-q", "-b", "main"]);
    fs::write(sub.join("f"), "1\n").expect("write");
    git_in(&sub, &["add", "f"]);
    git_in(&sub, &["commit", "-q", "-m", "s1"]);
    repo.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        sub.to_str().expect("utf-8"),
        "sub",
    ]);
    repo.git(&["commit", "-q", "-m", "add submodule"]);
    let inner = repo.root.join("sub");
    repo.git(&["checkout", "-q", "-b", "other"]);
    git_in(&inner, &["checkout", "-q", "-b", "x1"]);
    fs::write(inner.join("f"), "2\n").expect("write");
    git_in(&inner, &["commit", "-q", "-a", "-m", "s2"]);
    repo.git(&["add", "sub"]);
    repo.git(&["commit", "-q", "-m", "other"]);
    repo.git(&["checkout", "-q", "main"]);
    git_in(&inner, &["checkout", "-q", "main"]);
    git_in(&inner, &["checkout", "-q", "-b", "x2"]);
    fs::write(inner.join("f"), "3\n").expect("write");
    git_in(&inner, &["commit", "-q", "-a", "-m", "s3"]);
    repo.git(&["add", "sub"]);
    repo.git(&["commit", "-q", "-m", "main"]);
    git_conflicts(&repo.root, &["merge", "other"]);

    let file = one(list_unmerged(&repo.runner(), &[]).expect("list"));
    assert_eq!(file.path, PathBuf::from("sub"));
    assert!(file.is_submodule());
    assert!(file.versions().is_empty());
}
