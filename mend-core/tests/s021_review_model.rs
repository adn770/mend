//! S021: the review model (D008, D010, D011, D020, D042, D044, D058, D059, D061, D063).
//!
//! AC1 and AC2 run over a throwaway repository in the middle of a merge; the others feed plain
//! lists to `ReviewModel::refresh`. A row is written `<code> <path>` in the assertions.

#[allow(dead_code)]
mod common;

use std::path::{Path, PathBuf};

use common::{TempDir, TestEnv, TestRepo};
use mend_core::git::{ChangeStatus, ChangedFile, UnmergedFile, list_changes, list_unmerged};
use mend_core::review::{
    EntryStatus, FileForm, LineEndingStyle, RecoveredFile, RecoveryStore, ReviewModel,
};
use std::process::Command;

fn change(status: ChangeStatus, path: &str) -> ChangedFile {
    ChangedFile {
        status,
        path: PathBuf::from(path),
        old_path: None,
        old_mode: Some(0o100644),
        new_mode: Some(0o100644),
        old_id: Some("1111111111111111111111111111111111111111".to_string()),
        binary: false,
    }
}

fn modified(path: &str) -> ChangedFile {
    change(ChangeStatus::Modified, path)
}

fn renamed(old: &str, new: &str) -> ChangedFile {
    ChangedFile {
        old_path: Some(PathBuf::from(old)),
        ..change(ChangeStatus::Renamed, new)
    }
}

fn unmerged(path: &str) -> UnmergedFile {
    UnmergedFile {
        path: PathBuf::from(path),
        xy: "UU".to_string(),
        ancestor: None,
        ours: None,
        theirs: None,
    }
}

fn recovered(path: &str) -> RecoveredFile {
    RecoveredFile {
        path: PathBuf::from(path),
        content: b"recovered\n".to_vec(),
    }
}

fn paths(list: &[&str]) -> Vec<PathBuf> {
    list.iter().map(PathBuf::from).collect()
}

/// A model refreshed from `changes` only.
fn model_of(changes: &[ChangedFile]) -> ReviewModel {
    let mut model = ReviewModel::new();
    model.refresh(changes, &[], &[], &[]);
    model
}

/// The shown rows as `<code> <path>`.
fn rows(model: &ReviewModel) -> Vec<String> {
    model
        .rows()
        .iter()
        .map(|e| format!("{} {}", e.status.code(), e.path.display()))
        .collect()
}

fn selected_path(model: &ReviewModel) -> Option<PathBuf> {
    model.selected().map(|e| e.path.clone())
}

// AC1

#[test]
fn ac1_every_status_has_its_code() {
    let codes: Vec<char> = [
        EntryStatus::Modified,
        EntryStatus::Added,
        EntryStatus::Deleted,
        EntryStatus::Renamed,
        EntryStatus::Copied,
        EntryStatus::TypeChanged,
        EntryStatus::Untracked,
        EntryStatus::Unmerged,
        EntryStatus::Resolved,
        EntryStatus::Recovered,
    ]
    .iter()
    .map(|s| s.code())
    .collect();
    assert_eq!(
        codes,
        vec!['M', 'A', 'D', 'R', 'C', 'T', '?', 'U', '✓', '!']
    );
}

#[test]
fn ac1_changes_keep_their_status_and_paths() {
    let mut copy = change(ChangeStatus::Copied, "c_new.rs");
    copy.old_path = Some(PathBuf::from("c_old.rs"));
    let model = model_of(&[
        modified("m.rs"),
        change(ChangeStatus::Added, "a.rs"),
        change(ChangeStatus::Deleted, "d.rs"),
        renamed("r_old.rs", "r_new.rs"),
        copy,
        change(ChangeStatus::TypeChanged, "t.rs"),
        change(ChangeStatus::Untracked, "u.rs"),
    ]);
    assert_eq!(
        rows(&model),
        vec![
            "A a.rs",
            "C c_new.rs",
            "D d.rs",
            "M m.rs",
            "R r_new.rs",
            "T t.rs",
            "? u.rs"
        ]
    );
    let by_path = |p: &str| {
        model
            .rows()
            .into_iter()
            .find(|e| e.path == Path::new(p))
            .cloned()
            .expect("row")
    };
    assert_eq!(
        by_path("r_new.rs").old_path,
        Some(PathBuf::from("r_old.rs"))
    );
    assert_eq!(
        by_path("c_new.rs").old_path,
        Some(PathBuf::from("c_old.rs"))
    );
    assert_eq!(by_path("m.rs").old_path, None);
}

/// A repository in the middle of a merge: `f.txt` conflicted, `a.rs` modified in the working
/// tree, and a recovery copy of `b.rs` in a store under a temporary root.
struct MergeFixture {
    repo: TestRepo,
    _root: TempDir,
    copies: Vec<RecoveredFile>,
}

fn merge_fixture(env: &TestEnv) -> MergeFixture {
    let _ = env;
    let repo = TestRepo::new("s021-merge");
    repo.write("f.txt", b"a\nb\nc\n");
    repo.write("a.rs", b"fn a() {}\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("f.txt", b"a\nB-theirs\nc\n");
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("f.txt", b"a\nB-ours\nc\n");
    repo.commit_all("ours");
    let merge = Command::new("git")
        .current_dir(&repo.root)
        .args(["merge", "-q", "other"])
        .output()
        .expect("spawn git");
    assert!(!merge.status.success(), "the merge did not conflict");
    repo.write("a.rs", b"fn a() { 1 }\n");

    let root = TempDir::new("s021-recovery");
    let store = RecoveryStore::new(root.path(), &repo.root);
    let form = FileForm {
        line_ending: Some(LineEndingStyle::Lf),
        final_newline: true,
        bom: false,
    };
    store
        .write(Path::new("b.rs"), "fn b() {}\n", &form)
        .expect("write recovery copy");
    let copies = store.list().expect("list recovery copies").copies;
    MergeFixture {
        repo,
        _root: root,
        copies,
    }
}

#[test]
fn ac1_merge_in_progress_gives_recovered_unmerged_and_modified_rows() {
    let env = TestEnv::new();
    let fx = merge_fixture(&env);
    let runner = fx.repo.runner();
    let changes = list_changes(&runner, "HEAD", false, &[]).expect("list changes");
    let conflicts = list_unmerged(&runner, &[]).expect("list unmerged");
    assert_eq!(fx.copies.len(), 1, "one recovery copy");

    let mut model = ReviewModel::new();
    model.refresh(&changes.entries, &conflicts, &fx.copies, &[]);
    assert_eq!(rows(&model), vec!["! b.rs", "U f.txt", "M a.rs"]);
}

// AC2

#[test]
fn ac2_conflicted_file_appears_once_as_unmerged() {
    let env = TestEnv::new();
    let fx = merge_fixture(&env);
    let runner = fx.repo.runner();
    let changes = list_changes(&runner, "HEAD", false, &[]).expect("list changes");
    let conflicts = list_unmerged(&runner, &[]).expect("list unmerged");
    // The premise: git's own diff lists the conflicted file as `M`, and the unmerged list has it.
    assert!(
        changes
            .entries
            .iter()
            .any(|e| e.path == Path::new("f.txt") && e.status == ChangeStatus::Modified),
        "git diff HEAD lists f.txt as M: {:?}",
        changes.entries
    );
    assert_eq!(conflicts.len(), 1);

    let mut model = ReviewModel::new();
    model.refresh(&changes.entries, &conflicts, &[], &[]);
    let f_rows: Vec<String> = rows(&model)
        .into_iter()
        .filter(|r| r.ends_with("f.txt"))
        .collect();
    assert_eq!(f_rows, vec!["U f.txt"]);
}

#[test]
fn ac2_unit_conflicted_path_in_both_lists_keeps_only_the_unmerged_entry() {
    let mut model = ReviewModel::new();
    model.refresh(
        &[modified("f.txt"), modified("x.rs")],
        &[unmerged("f.txt")],
        &[],
        &[],
    );
    assert_eq!(rows(&model), vec!["U f.txt", "M x.rs"]);
}

// AC3

#[test]
fn ac3_groups_recovered_then_unmerged_then_others() {
    let mut model = ReviewModel::new();
    model.refresh(
        &[modified("a.rs"), modified("m.rs"), modified("z.rs")],
        &[unmerged("y.txt"), unmerged("c.txt")],
        &[recovered("q.rs"), recovered("k.rs")],
        &[],
    );
    assert_eq!(
        rows(&model),
        vec![
            "! k.rs", "! q.rs", "U c.txt", "U y.txt", "M a.rs", "M m.rs", "M z.rs"
        ]
    );
}

#[test]
fn ac3_resolved_and_unmerged_share_one_group_sorted_by_path() {
    let mut model = ReviewModel::new();
    model.refresh(
        &[modified("a.rs")],
        &[unmerged("b.txt"), unmerged("c.txt"), unmerged("d.txt")],
        &[recovered("z.rs")],
        &[],
    );
    model.set_has_markers(Path::new("c.txt"), false);
    assert_eq!(
        rows(&model),
        vec!["! z.rs", "U b.txt", "✓ c.txt", "U d.txt", "M a.rs"]
    );
}

#[test]
fn ac3_paths_sort_in_byte_order_as_git_sorts_them() {
    // Byte order, not component order: `docs.md` < `docs/x` since '.' (0x2e) < '/' (0x2f),
    // upper case before lower case, and `-` (0x2d) before `/`. Input order is scrambled.
    let model = model_of(&[
        modified("docs/x.md"),
        modified("a/b"),
        modified("docs.md"),
        modified("a-b"),
        modified("b.rs"),
        modified("B.rs"),
    ]);
    assert_eq!(
        rows(&model),
        vec![
            "M B.rs",
            "M a-b",
            "M a/b",
            "M b.rs",
            "M docs.md",
            "M docs/x.md"
        ]
    );
}

// AC4

#[test]
fn ac4_order_and_groups_are_recomputed_on_refresh() {
    let mut model = ReviewModel::new();
    model.refresh(&[modified("x.rs"), modified("y.rs")], &[], &[], &[]);
    assert_eq!(rows(&model), vec!["M x.rs", "M y.rs"]);

    // y.rs becomes unmerged, a new file sorts first, and the input arrives in reverse order.
    model.refresh(
        &[modified("y.rs"), modified("x.rs"), modified("a.rs")],
        &[unmerged("y.rs")],
        &[],
        &[],
    );
    assert_eq!(rows(&model), vec!["U y.rs", "M a.rs", "M x.rs"]);

    // A recovery copy appears: it goes on top; nothing of the previous order is kept.
    model.refresh(
        &[modified("a.rs"), modified("x.rs")],
        &[],
        &[recovered("x.rs")],
        &[],
    );
    assert_eq!(rows(&model), vec!["! x.rs", "M a.rs", "M x.rs"]);
}

// AC5

#[test]
fn ac5_clean_saved_conflict_shows_resolved_and_markers_bring_back_unmerged() {
    let mut model = ReviewModel::new();
    model.refresh(&[], &[unmerged("f.txt")], &[], &[]);
    assert_eq!(rows(&model), vec!["U f.txt"]);

    model.set_has_markers(Path::new("f.txt"), false);
    assert_eq!(rows(&model), vec!["✓ f.txt"]);

    model.set_has_markers(Path::new("f.txt"), true);
    assert_eq!(rows(&model), vec!["U f.txt"]);
}

#[test]
fn ac5_resolved_state_is_held_while_the_file_stays_unmerged() {
    let mut model = ReviewModel::new();
    model.refresh(&[modified("f.txt")], &[unmerged("f.txt")], &[], &[]);
    model.set_has_markers(Path::new("f.txt"), false);
    model.refresh(&[modified("f.txt")], &[unmerged("f.txt")], &[], &[]);
    assert_eq!(rows(&model), vec!["✓ f.txt"]);
}

#[test]
fn ac5_markers_of_another_path_do_not_change_the_row() {
    let mut model = ReviewModel::new();
    model.refresh(&[], &[unmerged("f.txt"), unmerged("g.txt")], &[], &[]);
    model.set_has_markers(Path::new("g.txt"), false);
    assert_eq!(rows(&model), vec!["U f.txt", "✓ g.txt"]);
}

// AC6

#[test]
fn ac6_staged_resolved_file_that_still_differs_becomes_an_ordinary_entry() {
    let mut model = ReviewModel::new();
    model.refresh(&[modified("f.txt")], &[unmerged("f.txt")], &[], &[]);
    model.set_has_markers(Path::new("f.txt"), false);
    assert_eq!(rows(&model), vec!["✓ f.txt"]);

    model.refresh(&[modified("f.txt")], &[], &[], &[]);
    assert_eq!(rows(&model), vec!["M f.txt"]);
}

#[test]
fn ac6_staged_resolved_file_that_no_longer_differs_is_absent() {
    let mut model = ReviewModel::new();
    model.refresh(&[modified("f.txt")], &[unmerged("f.txt")], &[], &[]);
    model.set_has_markers(Path::new("f.txt"), false);

    model.refresh(&[], &[], &[], &[]);
    assert!(rows(&model).is_empty());
}

#[test]
fn ac6_resolved_state_does_not_come_back_when_unmerged_again() {
    let mut model = ReviewModel::new();
    model.refresh(&[], &[unmerged("f.txt")], &[], &[]);
    model.set_has_markers(Path::new("f.txt"), false);
    model.refresh(&[modified("f.txt")], &[], &[], &[]);
    model.refresh(&[modified("f.txt")], &[unmerged("f.txt")], &[], &[]);
    assert_eq!(rows(&model), vec!["U f.txt"]);
}

// AC7

fn filter_model() -> ReviewModel {
    model_of(&[
        modified("src/a.rs"),
        modified("README.md"),
        modified("docs/readme.md"),
    ])
}

#[test]
fn ac7_filter_keeps_paths_containing_the_text_case_insensitively() {
    let mut model = filter_model();
    model.set_filter("read");
    assert_eq!(rows(&model), vec!["M README.md", "M docs/readme.md"]);
    assert_eq!(selected_path(&model), Some(PathBuf::from("README.md")));
    assert_eq!(model.filter(), "read");
}

#[test]
fn ac7_upper_case_filter_text_matches_lower_case_paths() {
    let mut model = filter_model();
    model.set_filter("READ");
    assert_eq!(rows(&model), vec!["M README.md", "M docs/readme.md"]);
}

#[test]
fn ac7_filter_moves_the_selection_to_the_first_remaining_row() {
    let mut model = filter_model();
    assert!(model.select_path(Path::new("src/a.rs")));
    model.set_filter("docs");
    assert_eq!(selected_path(&model), Some(PathBuf::from("docs/readme.md")));
}

#[test]
fn ac7_clearing_the_filter_shows_every_row_and_an_empty_filter_text() {
    let mut model = filter_model();
    model.set_filter("read");
    model.clear_filter();
    assert_eq!(
        rows(&model),
        vec!["M README.md", "M docs/readme.md", "M src/a.rs"]
    );
    assert_eq!(model.filter(), "");
}

#[test]
fn ac7_filter_matching_nothing_leaves_no_rows_and_no_selection() {
    let mut model = filter_model();
    model.set_filter("zzz");
    assert!(rows(&model).is_empty());
    assert_eq!(selected_path(&model), None);
}

// AC8

#[test]
fn ac8_next_and_previous_move_only_among_filtered_rows_and_stop_at_the_ends() {
    let mut model = model_of(&[
        modified("a.rs"),
        modified("x1.rs"),
        modified("b.rs"),
        modified("x2.rs"),
        modified("c.rs"),
        modified("x3.rs"),
    ]);
    model.set_filter("x");
    assert_eq!(selected_path(&model), Some(PathBuf::from("x1.rs")));
    model.previous_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("x1.rs")));
    model.next_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("x2.rs")));
    model.next_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("x3.rs")));
    model.next_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("x3.rs")));
    model.previous_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("x2.rs")));
}

#[test]
fn ac8_without_a_filter_next_and_previous_follow_list_order() {
    let mut model = model_of(&[modified("a.rs"), modified("b.rs"), modified("c.rs")]);
    assert!(model.select_path(Path::new("a.rs")));
    model.next_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("b.rs")));
    model.next_file();
    model.next_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("c.rs")));
    model.previous_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("b.rs")));
}

// AC9

#[test]
fn ac9_selected_file_stays_selected_by_path_wherever_it_moves() {
    let mut model = model_of(&[modified("a.rs"), modified("b.rs"), modified("c.rs")]);
    assert!(model.select_path(Path::new("b.rs")));
    // b.rs now sits after a new first file and an unmerged one.
    model.refresh(
        &[modified("0.rs"), modified("b.rs"), modified("c.rs")],
        &[unmerged("z.txt")],
        &[],
        &[],
    );
    assert_eq!(rows(&model), vec!["U z.txt", "M 0.rs", "M b.rs", "M c.rs"]);
    assert_eq!(selected_path(&model), Some(PathBuf::from("b.rs")));
}

#[test]
fn ac9_selected_file_stays_selected_across_refresh_while_a_filter_is_active() {
    let mut model = model_of(&[modified("a.rs"), modified("x1.rs"), modified("x2.rs")]);
    model.set_filter("x");
    model.next_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("x2.rs")));
    model.refresh(
        &[modified("0x.rs"), modified("x1.rs"), modified("x2.rs")],
        &[],
        &[],
        &[],
    );
    assert_eq!(rows(&model), vec!["M 0x.rs", "M x1.rs", "M x2.rs"]);
    assert_eq!(selected_path(&model), Some(PathBuf::from("x2.rs")));
}

// AC10

#[test]
fn ac10_unsaved_file_that_leaves_the_list_stays_marked_until_saved_or_discarded() {
    let mut model = model_of(&[modified("src/a.rs"), modified("src/b.rs")]);
    assert!(model.select_path(Path::new("src/b.rs")));

    model.refresh(&[modified("src/a.rs")], &[], &[], &paths(&["src/b.rs"]));
    assert_eq!(rows(&model), vec!["M src/a.rs", "M src/b.rs"]);
    let b = model
        .rows()
        .into_iter()
        .find(|e| e.path == Path::new("src/b.rs"))
        .cloned()
        .expect("b row");
    assert!(b.no_longer_changed);
    let a = model
        .rows()
        .into_iter()
        .find(|e| e.path == Path::new("src/a.rs"))
        .cloned()
        .expect("a row");
    assert!(!a.no_longer_changed);
    assert_eq!(selected_path(&model), Some(PathBuf::from("src/b.rs")));

    // Still unsaved on the next refresh: still listed.
    model.refresh(&[modified("src/a.rs")], &[], &[], &paths(&["src/b.rs"]));
    assert_eq!(rows(&model), vec!["M src/a.rs", "M src/b.rs"]);

    // Saved or discarded: it leaves the list.
    model.refresh(&[modified("src/a.rs")], &[], &[], &[]);
    assert_eq!(rows(&model), vec!["M src/a.rs"]);
}

#[test]
fn ac10_unsaved_file_that_is_still_in_the_list_is_not_marked() {
    let mut model = model_of(&[modified("a.rs")]);
    model.refresh(&[modified("a.rs")], &[], &[], &paths(&["a.rs"]));
    let entries = model.rows();
    assert_eq!(entries.len(), 1);
    assert!(!entries[0].no_longer_changed);
}

// AC11

#[test]
fn ac11_selected_file_that_leaves_moves_the_selection_to_the_next_file() {
    let mut model = model_of(&[modified("a.rs"), modified("b.rs"), modified("c.rs")]);
    assert!(model.select_path(Path::new("b.rs")));
    model.refresh(&[modified("a.rs"), modified("c.rs")], &[], &[], &[]);
    assert_eq!(rows(&model), vec!["M a.rs", "M c.rs"]);
    assert_eq!(selected_path(&model), Some(PathBuf::from("c.rs")));
}

#[test]
fn ac11_with_a_filter_the_selection_moves_to_the_next_row_the_filter_keeps() {
    let mut model = model_of(&[
        modified("x1.rs"),
        modified("x2.rs"),
        modified("y.rs"),
        modified("x3.rs"),
    ]);
    model.set_filter("x");
    model.next_file();
    assert_eq!(selected_path(&model), Some(PathBuf::from("x2.rs")));
    model.refresh(
        &[modified("x1.rs"), modified("y.rs"), modified("x3.rs")],
        &[],
        &[],
        &[],
    );
    assert_eq!(rows(&model), vec!["M x1.rs", "M x3.rs"]);
    assert_eq!(selected_path(&model), Some(PathBuf::from("x3.rs")));
}

#[test]
fn ac11_next_file_is_the_row_after_the_removed_place_not_one_that_changed_group() {
    let mut model = model_of(&[
        modified("a.rs"),
        modified("b.rs"),
        modified("c.rs"),
        modified("d.rs"),
    ]);
    assert!(model.select_path(Path::new("b.rs")));
    // b.rs leaves; c.rs, its old next file, becomes unmerged in the same refresh.
    model.refresh(
        &[modified("a.rs"), modified("c.rs"), modified("d.rs")],
        &[unmerged("c.rs")],
        &[],
        &[],
    );
    assert_eq!(rows(&model), vec!["U c.rs", "M a.rs", "M d.rs"]);
    assert_eq!(selected_path(&model), Some(PathBuf::from("d.rs")));
}

#[test]
fn ac11_no_row_after_the_removed_place_selects_the_last_row() {
    let mut model = model_of(&[modified("a.rs"), modified("b.rs"), modified("c.rs")]);
    assert!(model.select_path(Path::new("b.rs")));
    model.refresh(
        &[modified("a.rs"), modified("c.rs")],
        &[unmerged("c.rs")],
        &[],
        &[],
    );
    assert_eq!(rows(&model), vec!["U c.rs", "M a.rs"]);
    assert_eq!(selected_path(&model), Some(PathBuf::from("a.rs")));
}

// AC12

#[test]
fn ac12_selected_rename_no_longer_detected_selects_the_new_path_entry() {
    let mut model = model_of(&[modified("a.rs"), renamed("m_old.rs", "n_new.rs")]);
    assert!(model.select_path(Path::new("n_new.rs")));
    assert_eq!(
        model.selected().map(|e| e.status),
        Some(EntryStatus::Renamed)
    );

    // diff.renames=false: a D for the old path and an A for the new one.
    model.refresh(
        &[
            modified("a.rs"),
            change(ChangeStatus::Deleted, "m_old.rs"),
            change(ChangeStatus::Added, "n_new.rs"),
        ],
        &[],
        &[],
        &[],
    );
    assert_eq!(rows(&model), vec!["M a.rs", "D m_old.rs", "A n_new.rs"]);
    let selected = model.selected().expect("selection");
    assert_eq!(selected.path, Path::new("n_new.rs"));
    assert_eq!(selected.status, EntryStatus::Added);
}

// AC13

#[test]
fn ac13_recovered_file_that_is_also_in_the_review_appears_twice() {
    let mut model = ReviewModel::new();
    model.refresh(
        &[modified("a.rs"), modified("b.rs")],
        &[],
        &[recovered("b.rs")],
        &[],
    );
    assert_eq!(rows(&model), vec!["! b.rs", "M a.rs", "M b.rs"]);
    // Selecting by path picks the first of the two rows, the `!` one.
    assert!(model.select_path(Path::new("b.rs")));
    assert_eq!(
        model.selected().map(|e| e.status),
        Some(EntryStatus::Recovered)
    );
    model.next_file();
    model.next_file();
    let own = model.selected().expect("selection");
    assert_eq!(
        (own.status, own.path.as_path()),
        (EntryStatus::Modified, Path::new("b.rs"))
    );
}

// AC14

#[test]
fn ac14_renamed_entry_sorts_by_its_new_path() {
    // Sorted by old path `z_old.rs` it would come last; by new path `b_new.rs` it is second.
    let model = model_of(&[
        modified("a.rs"),
        renamed("z_old.rs", "b_new.rs"),
        modified("c.rs"),
    ]);
    assert_eq!(rows(&model), vec!["M a.rs", "R b_new.rs", "M c.rs"]);
}

#[test]
fn ac14_copied_entry_sorts_by_its_new_path() {
    let mut copy = change(ChangeStatus::Copied, "b_new.rs");
    copy.old_path = Some(PathBuf::from("z_old.rs"));
    let model = model_of(&[modified("a.rs"), copy, modified("c.rs")]);
    assert_eq!(rows(&model), vec!["M a.rs", "C b_new.rs", "M c.rs"]);
}

#[test]
fn ac14_filter_matches_the_old_or_the_new_path_of_a_rename() {
    let mut model = model_of(&[
        modified("a.rs"),
        renamed("src/old_name.rs", "lib/new_name.rs"),
    ]);
    model.set_filter("old_name");
    assert_eq!(rows(&model), vec!["R lib/new_name.rs"]);
    model.set_filter("NEW_NAME");
    assert_eq!(rows(&model), vec!["R lib/new_name.rs"]);
    model.set_filter("a.rs");
    assert_eq!(rows(&model), vec!["M a.rs"]);
}

// AC15

#[test]
fn ac15_removing_the_selected_last_file_selects_the_new_last_file() {
    let mut model = model_of(&[modified("a.rs"), modified("b.rs"), modified("c.rs")]);
    assert!(model.select_path(Path::new("c.rs")));
    model.refresh(&[modified("a.rs"), modified("b.rs")], &[], &[], &[]);
    assert_eq!(selected_path(&model), Some(PathBuf::from("b.rs")));
}

// AC16

#[test]
fn ac16_untracked_files_sort_among_the_other_files_by_path() {
    let model = model_of(&[
        modified("c.rs"),
        change(ChangeStatus::Untracked, "b.rs"),
        change(ChangeStatus::Added, "d.rs"),
        change(ChangeStatus::Untracked, "a.rs"),
    ]);
    assert_eq!(rows(&model), vec!["? a.rs", "? b.rs", "M c.rs", "A d.rs"]);
}

// AC17

#[test]
fn ac17_unmerged_file_leaving_the_list_with_unsaved_edits_stays_marked() {
    let mut model = ReviewModel::new();
    model.refresh(&[modified("a.rs")], &[unmerged("f.txt")], &[], &[]);
    assert!(model.select_path(Path::new("f.txt")));

    model.refresh(&[modified("a.rs")], &[], &[], &paths(&["f.txt"]));
    let entries = model.rows();
    let f = entries
        .iter()
        .find(|e| e.path == Path::new("f.txt"))
        .expect("f.txt stays listed");
    assert!(f.no_longer_changed);
    assert_eq!(f.status, EntryStatus::Modified);
    assert_eq!(entries.len(), 2);
    assert_eq!(selected_path(&model), Some(PathBuf::from("f.txt")));

    model.refresh(&[modified("a.rs")], &[], &[], &[]);
    assert_eq!(rows(&model), vec!["M a.rs"]);
}

#[test]
fn ac17_kept_unmerged_file_is_an_ordinary_modified_row_sorted_by_path() {
    let mut model = ReviewModel::new();
    model.refresh(
        &[modified("a.rs"), modified("z.rs")],
        &[unmerged("f.txt")],
        &[],
        &[],
    );
    assert_eq!(rows(&model), vec!["U f.txt", "M a.rs", "M z.rs"]);

    model.refresh(
        &[modified("a.rs"), modified("z.rs")],
        &[],
        &[],
        &paths(&["f.txt"]),
    );
    assert_eq!(rows(&model), vec!["M a.rs", "M f.txt", "M z.rs"]);
    assert!(model.rows()[1].no_longer_changed);

    // A kept row has no conflict markers: marking it does not make it unmerged again.
    model.set_has_markers(Path::new("f.txt"), true);
    assert_eq!(rows(&model), vec!["M a.rs", "M f.txt", "M z.rs"]);
}

#[test]
fn ac17_kept_resolved_file_is_an_ordinary_modified_row() {
    let mut model = ReviewModel::new();
    model.refresh(&[modified("a.rs")], &[unmerged("f.txt")], &[], &[]);
    model.set_has_markers(Path::new("f.txt"), false);
    assert_eq!(rows(&model), vec!["✓ f.txt", "M a.rs"]);

    model.refresh(&[modified("a.rs")], &[], &[], &paths(&["f.txt"]));
    assert_eq!(rows(&model), vec!["M a.rs", "M f.txt"]);
    assert!(model.rows()[1].no_longer_changed);
}
