//! S024: size limits and entry kinds (D021, D038, D042, D052, D063).
//!
//! The pure decisions are tested from facts built by `facts()`; the entry shapes git really
//! lists (mode-only change, symlink, submodule, binary, type change) and the sizes come from
//! throwaway repositories.

#[allow(dead_code)]
mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{TempDir, TestEnv, TestRepo, git_in};
use mend_core::git::{ChangeStatus, ChangedFile, ContentSource, list_changes, read_size};
use mend_core::review::{
    ClassifiedEntry, EntryFacts, EntryKind, EntryStatus, IMMEDIATE_REDIFF_BYTES, LONG_LINE_CHARS,
    ModeChange, REDIFF_DELAY, RediffTiming, SideFacts, VERY_LARGE_BYTES, WORD_PASS_MAX_WORDS,
    classify, longest_line_chars, rediff_timing, skip_word_pass, working_tree_size,
};

const FILE: u32 = 0o100644;
const EXEC: u32 = 0o100755;
const LINK: u32 = 0o120000;
const GITLINK: u32 = 0o160000;
const MB20: u64 = 20_000_000;

/// A modified regular file, `100644` on both sides, not binary, small, working tree on the
/// right.
fn facts() -> EntryFacts {
    EntryFacts {
        status: EntryStatus::Modified,
        path: PathBuf::from("f.txt"),
        old_mode: Some(FILE),
        new_mode: Some(FILE),
        binary: false,
        unmerged: false,
        staged: false,
        old: SideFacts {
            size: Some(10),
            longest_line: 5,
        },
        new: SideFacts {
            size: Some(12),
            longest_line: 5,
        },
    }
}

fn sized(old: Option<u64>, new: Option<u64>) -> EntryFacts {
    EntryFacts {
        old: SideFacts {
            size: old,
            longest_line: 0,
        },
        new: SideFacts {
            size: new,
            longest_line: 0,
        },
        ..facts()
    }
}

fn kind(f: &EntryFacts) -> EntryKind {
    classify(f).kind
}

/// A text comparison without the long-line flag.
fn plain_text() -> EntryKind {
    EntryKind::Text {
        no_highlighting: false,
    }
}

fn with_longest(old: usize, new: usize) -> EntryFacts {
    EntryFacts {
        old: SideFacts {
            size: Some(1),
            longest_line: old,
        },
        new: SideFacts {
            size: Some(1),
            longest_line: new,
        },
        ..facts()
    }
}

// AC1, AC13

#[test]
fn ac1_limits_are_named_constants() {
    assert_eq!(LONG_LINE_CHARS, 10_000);
    assert_eq!(WORD_PASS_MAX_WORDS, 2_000);
    assert_eq!(VERY_LARGE_BYTES, 20_000_000);
    assert_eq!(IMMEDIATE_REDIFF_BYTES, 1_000_000);
    assert_eq!(REDIFF_DELAY, Duration::from_millis(100));
}

#[test]
fn ac13_sizes_are_decimal() {
    assert_eq!(VERY_LARGE_BYTES, 20 * 1_000_000);
    assert_eq!(IMMEDIATE_REDIFF_BYTES, 1_000 * 1_000);
    // 20 MiB is above the limit, so it is too large; 1 MiB is above the immediate limit.
    assert!(matches!(
        kind(&sized(Some(20 * 1024 * 1024), Some(1))),
        EntryKind::TooLarge { .. }
    ));
    assert_eq!(
        rediff_timing(1024 * 1024),
        RediffTiming::After(Duration::from_millis(100))
    );
}

// AC2, AC11

#[test]
fn ac2_either_side_over_the_limit_is_too_large() {
    let want = EntryKind::TooLarge {
        old_size: Some(25_300_000),
        new_size: Some(25_400_000),
    };
    assert_eq!(kind(&sized(Some(25_300_000), Some(25_400_000))), want);
    // Only one side over.
    assert_eq!(
        kind(&sized(Some(10), Some(MB20 + 1))),
        EntryKind::TooLarge {
            old_size: Some(10),
            new_size: Some(MB20 + 1)
        }
    );
    assert_eq!(
        kind(&sized(Some(MB20 + 1), Some(10))),
        EntryKind::TooLarge {
            old_size: Some(MB20 + 1),
            new_size: Some(10)
        }
    );
}

#[test]
fn ac2_absent_side_holds_no_size() {
    // An added file over the limit.
    assert_eq!(
        kind(&sized(None, Some(MB20 + 1))),
        EntryKind::TooLarge {
            old_size: None,
            new_size: Some(MB20 + 1)
        }
    );
    // A deleted file over the limit.
    assert_eq!(
        kind(&sized(Some(MB20 + 1), None)),
        EntryKind::TooLarge {
            old_size: Some(MB20 + 1),
            new_size: None
        }
    );
}

#[test]
fn ac2_exactly_20_mb_on_both_sides_is_not_too_large() {
    assert_eq!(kind(&sized(Some(MB20), Some(MB20))), plain_text());
}

#[test]
fn ac11_too_large_just_below_at_and_above() {
    assert_eq!(kind(&sized(Some(MB20 - 1), Some(MB20 - 1))), plain_text());
    assert_eq!(kind(&sized(Some(MB20), Some(MB20))), plain_text());
    assert!(matches!(
        kind(&sized(Some(MB20), Some(MB20 + 1))),
        EntryKind::TooLarge { .. }
    ));
    assert!(matches!(
        kind(&sized(Some(MB20 + 1), Some(MB20))),
        EntryKind::TooLarge { .. }
    ));
}

// AC3

#[test]
fn ac3_binary_entry_holds_both_sizes() {
    let f = EntryFacts {
        path: PathBuf::from("img.png"),
        binary: true,
        ..sized(Some(12_480), Some(13_102))
    };
    assert_eq!(
        kind(&f),
        EntryKind::BinarySummary {
            old_size: Some(12_480),
            new_size: Some(13_102)
        }
    );
}

#[test]
fn ac3_added_and_deleted_binary_hold_one_size() {
    let added = EntryFacts {
        status: EntryStatus::Added,
        old_mode: None,
        binary: true,
        ..sized(None, Some(13_102))
    };
    assert_eq!(
        kind(&added),
        EntryKind::BinarySummary {
            old_size: None,
            new_size: Some(13_102)
        }
    );
    let deleted = EntryFacts {
        status: EntryStatus::Deleted,
        new_mode: None,
        binary: true,
        ..sized(Some(12_480), None)
    };
    assert_eq!(
        kind(&deleted),
        EntryKind::BinarySummary {
            old_size: Some(12_480),
            new_size: None
        }
    );
}

// AC4

#[test]
fn ac4_submodule_on_any_existing_side() {
    let both = EntryFacts {
        old_mode: Some(GITLINK),
        new_mode: Some(GITLINK),
        ..facts()
    };
    assert_eq!(kind(&both), EntryKind::SubmoduleSummary);
    let added = EntryFacts {
        status: EntryStatus::Added,
        old_mode: None,
        new_mode: Some(GITLINK),
        ..facts()
    };
    assert_eq!(kind(&added), EntryKind::SubmoduleSummary);
    let removed = EntryFacts {
        status: EntryStatus::Deleted,
        old_mode: Some(GITLINK),
        new_mode: None,
        ..facts()
    };
    assert_eq!(kind(&removed), EntryKind::SubmoduleSummary);
    // Only one side a submodule: a type change.
    let changed = EntryFacts {
        status: EntryStatus::TypeChanged,
        old_mode: Some(FILE),
        new_mode: Some(GITLINK),
        ..facts()
    };
    assert_eq!(kind(&changed), EntryKind::SubmoduleSummary);
}

#[test]
fn ac4_submodule_whatever_binary_flag_or_sizes() {
    let f = EntryFacts {
        old_mode: Some(GITLINK),
        new_mode: Some(GITLINK),
        binary: true,
        ..sized(Some(MB20 + 5), Some(MB20 + 5))
    };
    assert_eq!(kind(&f), EntryKind::SubmoduleSummary);
}

// AC5

#[test]
fn ac5_all_existing_sides_symlinks_is_symlink() {
    let both = EntryFacts {
        old_mode: Some(LINK),
        new_mode: Some(LINK),
        ..facts()
    };
    assert_eq!(kind(&both), EntryKind::Symlink { read_only: true });
    let added = EntryFacts {
        status: EntryStatus::Added,
        old_mode: None,
        new_mode: Some(LINK),
        ..facts()
    };
    assert_eq!(kind(&added), EntryKind::Symlink { read_only: true });
    let deleted = EntryFacts {
        status: EntryStatus::Deleted,
        old_mode: Some(LINK),
        new_mode: None,
        ..facts()
    };
    assert_eq!(kind(&deleted), EntryKind::Symlink { read_only: true });
}

// AC6

#[test]
fn ac6_unmerged_under_staged_is_unmerged_summary() {
    let f = EntryFacts {
        path: PathBuf::from("f.txt"),
        status: EntryStatus::Unmerged,
        unmerged: true,
        staged: true,
        ..facts()
    };
    assert_eq!(kind(&f), EntryKind::UnmergedSummary);
}

#[test]
fn ac6_unmerged_with_working_tree_on_the_right_is_any_other_file() {
    let f = EntryFacts {
        unmerged: true,
        staged: false,
        ..facts()
    };
    assert_eq!(kind(&f), plain_text());
    let binary = EntryFacts {
        binary: true,
        ..f.clone()
    };
    assert!(matches!(kind(&binary), EntryKind::BinarySummary { .. }));
    let big = EntryFacts {
        old: SideFacts {
            size: Some(MB20 + 1),
            longest_line: 0,
        },
        ..f
    };
    assert!(matches!(kind(&big), EntryKind::TooLarge { .. }));
}

#[test]
fn ac6_staged_without_unmerged_is_any_other_file() {
    let f = EntryFacts {
        staged: true,
        ..facts()
    };
    assert_eq!(kind(&f), plain_text());
}

// AC7, AC16

#[test]
fn ac7_text_entry_with_mode_change_carries_it() {
    let f = EntryFacts {
        path: PathBuf::from("run.sh"),
        new_mode: Some(EXEC),
        ..facts()
    };
    let got = classify(&f);
    assert_eq!(got.kind, plain_text());
    let change = got.mode_change.expect("mode change");
    assert_eq!(
        change,
        ModeChange {
            old: 0o644,
            new: 0o755
        }
    );
    assert_eq!(change.label(), "644 → 755");
    assert_eq!(change.note(), "mode 644 → 755");
}

#[test]
fn ac7_equal_modes_carry_no_mode_change() {
    assert_eq!(classify(&facts()).mode_change, None);
    let exec = EntryFacts {
        old_mode: Some(EXEC),
        new_mode: Some(EXEC),
        ..facts()
    };
    assert_eq!(classify(&exec).mode_change, None);
}

#[test]
fn ac7_mode_change_in_the_other_direction() {
    let f = EntryFacts {
        old_mode: Some(EXEC),
        new_mode: Some(FILE),
        ..facts()
    };
    assert_eq!(
        classify(&f).mode_change.expect("change").label(),
        "755 → 644"
    );
}

#[test]
fn ac7_added_or_deleted_file_has_no_mode_change() {
    let added = EntryFacts {
        status: EntryStatus::Added,
        old_mode: None,
        new_mode: Some(EXEC),
        ..facts()
    };
    assert_eq!(classify(&added).mode_change, None);
    let deleted = EntryFacts {
        status: EntryStatus::Deleted,
        old_mode: Some(EXEC),
        new_mode: None,
        ..facts()
    };
    assert_eq!(classify(&deleted).mode_change, None);
}

#[test]
fn ac16_mode_change_on_binary_entry_is_reported() {
    let f = EntryFacts {
        binary: true,
        new_mode: Some(EXEC),
        ..sized(Some(5), Some(5))
    };
    let got = classify(&f);
    assert!(matches!(got.kind, EntryKind::BinarySummary { .. }));
    assert_eq!(got.mode_change.expect("change").note(), "mode 644 → 755");
}

#[test]
fn ac16_mode_change_on_too_large_entry_is_reported() {
    let f = EntryFacts {
        new_mode: Some(EXEC),
        ..sized(Some(MB20 + 1), Some(MB20 + 1))
    };
    let got = classify(&f);
    assert!(matches!(got.kind, EntryKind::TooLarge { .. }));
    assert_eq!(got.mode_change.expect("change").label(), "644 → 755");
}

#[test]
fn ac16_submodule_entry_with_equal_modes_has_no_mode_note() {
    // Not a realistic git entry (a gitlink's mode is always 160000), but the rule is by object
    // type: both sides a submodule. The low digits of 160000 are 000 on both, so no change.
    let f = EntryFacts {
        old_mode: Some(GITLINK),
        new_mode: Some(GITLINK),
        ..facts()
    };
    assert_eq!(classify(&f).mode_change, None);
}

#[test]
fn ac16_type_change_is_not_a_mode_change() {
    // Owner ruling: a type change (`100644` to `120000`) is status T, not a mode change.
    let to_link = EntryFacts {
        status: EntryStatus::TypeChanged,
        new_mode: Some(LINK),
        ..facts()
    };
    assert_eq!(classify(&to_link).mode_change, None);
    let from_exec = EntryFacts {
        status: EntryStatus::TypeChanged,
        old_mode: Some(EXEC),
        new_mode: Some(LINK),
        ..facts()
    };
    assert_eq!(classify(&from_exec).mode_change, None);
    let to_gitlink = EntryFacts {
        status: EntryStatus::TypeChanged,
        new_mode: Some(GITLINK),
        ..facts()
    };
    assert_eq!(classify(&to_gitlink).mode_change, None);
}

// AC8, AC11

#[test]
fn ac8_long_line_on_either_side_sets_no_highlighting() {
    let want = EntryKind::Text {
        no_highlighting: true,
    };
    assert_eq!(kind(&with_longest(12_000, 5)), want);
    assert_eq!(kind(&with_longest(5, 12_000)), want);
    assert_eq!(want.title_note(), Some("long lines: no highlighting"));
}

#[test]
fn ac8_normal_text_has_no_title_note() {
    assert_eq!(plain_text().title_note(), None);
}

#[test]
fn ac11_long_line_just_below_at_and_above() {
    assert_eq!(kind(&with_longest(9_999, 9_999)), plain_text());
    assert_eq!(kind(&with_longest(10_000, 10_000)), plain_text());
    let flagged = EntryKind::Text {
        no_highlighting: true,
    };
    assert_eq!(kind(&with_longest(10_001, 0)), flagged);
    assert_eq!(kind(&with_longest(0, 10_001)), flagged);
}

#[test]
fn ac8_characters_are_scalar_values_and_line_ending_is_not_counted() {
    // Three bytes per character.
    let euro = "€".repeat(10_000);
    assert_eq!(euro.len(), 30_000);
    assert_eq!(longest_line_chars(&euro), 10_000);
    assert_eq!(longest_line_chars(&format!("{euro}\n")), 10_000);
    assert_eq!(longest_line_chars(&format!("{euro}\r\n")), 10_000);
    assert_eq!(longest_line_chars(&format!("{euro}€")), 10_001);
    let ascii = "x".repeat(10_000);
    assert_eq!(
        longest_line_chars(&format!("short\n{ascii}\r\nmore\n")),
        10_000
    );
    assert_eq!(longest_line_chars(&format!("{ascii}x\n")), 10_001);
}

#[test]
fn ac8_longest_line_of_empty_text_is_zero() {
    assert_eq!(longest_line_chars(""), 0);
    assert_eq!(longest_line_chars("\n\n"), 0);
}

#[test]
fn ac8_long_lines_never_apply_to_non_text_kinds() {
    // The long-line check applies to text kinds only (story notes).
    let binary = EntryFacts {
        binary: true,
        ..with_longest(20_000, 20_000)
    };
    assert!(matches!(kind(&binary), EntryKind::BinarySummary { .. }));
}

// AC9, AC11
//
// Only the decision is in this story: that the change's lines stay marked changed when the word
// pass is skipped is covered with the word pass itself (S026).

#[test]
fn ac9_word_pass_skipped_above_2000_words_on_either_side() {
    assert!(!skip_word_pass(2_000, 2_000));
    assert!(skip_word_pass(2_001, 0));
    assert!(skip_word_pass(0, 2_001));
    assert!(skip_word_pass(2_001, 2_001));
}

#[test]
fn ac11_word_pass_just_below_at_and_above() {
    assert!(!skip_word_pass(1_999, 1_999));
    assert!(!skip_word_pass(2_000, 1));
    assert!(!skip_word_pass(1, 2_000));
    assert!(skip_word_pass(2_001, 1));
}

// AC10, AC11
//
// The size handed to `rediff_timing` is chosen where the timer is used (S047).

#[test]
fn ac10_rediff_timing_by_size() {
    assert_eq!(rediff_timing(0), RediffTiming::AfterEveryEdit);
    assert_eq!(rediff_timing(1_000_000), RediffTiming::AfterEveryEdit);
    assert_eq!(
        rediff_timing(1_000_001),
        RediffTiming::After(Duration::from_millis(100))
    );
}

#[test]
fn ac11_rediff_just_below_at_and_above() {
    assert_eq!(rediff_timing(999_999), RediffTiming::AfterEveryEdit);
    assert_eq!(rediff_timing(1_000_000), RediffTiming::AfterEveryEdit);
    assert_eq!(rediff_timing(1_000_001), RediffTiming::After(REDIFF_DELAY));
}

// AC12

#[test]
fn ac12_every_kind_keeps_status_and_path() {
    let shapes: Vec<(EntryFacts, EntryStatus)> = vec![
        (
            EntryFacts {
                binary: true,
                ..facts()
            },
            EntryStatus::Modified,
        ),
        (sized(Some(MB20 + 1), Some(1)), EntryStatus::Modified),
        (
            EntryFacts {
                status: EntryStatus::Added,
                old_mode: None,
                new_mode: Some(LINK),
                ..facts()
            },
            EntryStatus::Added,
        ),
        (
            EntryFacts {
                status: EntryStatus::Deleted,
                old_mode: Some(GITLINK),
                new_mode: None,
                ..facts()
            },
            EntryStatus::Deleted,
        ),
        (
            EntryFacts {
                status: EntryStatus::Unmerged,
                unmerged: true,
                staged: true,
                ..facts()
            },
            EntryStatus::Unmerged,
        ),
        (facts(), EntryStatus::Modified),
    ];
    for (f, status) in shapes {
        let got: ClassifiedEntry = classify(&f);
        assert_eq!(got.status, status, "{:?}", got.kind);
        assert_eq!(got.status.code(), status.code());
        assert_eq!(got.path, PathBuf::from("f.txt"));
    }
}

#[test]
fn ac12_from_change_keeps_the_listed_status_and_path() {
    let change = ChangedFile {
        status: ChangeStatus::Renamed,
        path: PathBuf::from("new/name.png"),
        old_path: Some(PathBuf::from("old.png")),
        old_mode: Some(FILE),
        new_mode: Some(EXEC),
        old_id: Some("0".repeat(39) + "1"),
        binary: true,
    };
    let f = EntryFacts::from_change(&change, true);
    assert_eq!(f.status, EntryStatus::Renamed);
    assert_eq!(f.path, PathBuf::from("new/name.png"));
    assert_eq!(f.old_mode, Some(FILE));
    assert_eq!(f.new_mode, Some(EXEC));
    assert!(f.binary);
    assert!(f.staged);
    assert!(!f.unmerged);
    let got = classify(&f);
    assert_eq!(got.status.code(), 'R');
    assert_eq!(got.path, PathBuf::from("new/name.png"));
}

// AC14

#[test]
fn ac14_precedence_unmerged_staged_over_submodule() {
    let f = EntryFacts {
        unmerged: true,
        staged: true,
        old_mode: Some(GITLINK),
        new_mode: Some(GITLINK),
        binary: true,
        ..sized(Some(MB20 + 1), Some(MB20 + 1))
    };
    assert_eq!(kind(&f), EntryKind::UnmergedSummary);
}

#[test]
fn ac14_precedence_submodule_over_symlink() {
    let f = EntryFacts {
        status: EntryStatus::TypeChanged,
        old_mode: Some(LINK),
        new_mode: Some(GITLINK),
        binary: true,
        ..sized(Some(MB20 + 1), Some(MB20 + 1))
    };
    assert_eq!(kind(&f), EntryKind::SubmoduleSummary);
}

#[test]
fn ac14_precedence_symlink_over_too_large_and_binary() {
    let f = EntryFacts {
        old_mode: Some(LINK),
        new_mode: Some(LINK),
        binary: true,
        ..sized(Some(MB20 + 1), Some(MB20 + 1))
    };
    assert_eq!(kind(&f), EntryKind::Symlink { read_only: true });
}

#[test]
fn ac14_precedence_too_large_over_binary() {
    let f = EntryFacts {
        binary: true,
        ..sized(Some(MB20 + 1), Some(5))
    };
    assert_eq!(
        kind(&f),
        EntryKind::TooLarge {
            old_size: Some(MB20 + 1),
            new_size: Some(5)
        }
    );
}

#[test]
fn ac14_precedence_binary_over_text_and_too_large_over_long_lines() {
    let binary = EntryFacts {
        binary: true,
        ..with_longest(20_000, 20_000)
    };
    assert!(matches!(kind(&binary), EntryKind::BinarySummary { .. }));
    let big = EntryFacts {
        old: SideFacts {
            size: Some(MB20 + 1),
            longest_line: 20_000,
        },
        ..facts()
    };
    assert!(matches!(kind(&big), EntryKind::TooLarge { .. }));
}

// AC17

#[test]
fn ac17_file_to_symlink_is_classified_by_its_file_side() {
    let f = EntryFacts {
        status: EntryStatus::TypeChanged,
        old_mode: Some(FILE),
        new_mode: Some(LINK),
        ..facts()
    };
    assert_eq!(kind(&f), plain_text());
    let back = EntryFacts {
        status: EntryStatus::TypeChanged,
        old_mode: Some(LINK),
        new_mode: Some(EXEC),
        ..facts()
    };
    assert_eq!(kind(&back), plain_text());
}

#[test]
fn ac17_binary_file_side_makes_the_type_change_binary() {
    let f = EntryFacts {
        status: EntryStatus::TypeChanged,
        old_mode: Some(FILE),
        new_mode: Some(LINK),
        binary: true,
        ..sized(Some(500), Some(7))
    };
    assert_eq!(
        kind(&f),
        EntryKind::BinarySummary {
            old_size: Some(500),
            new_size: Some(7)
        }
    );
}

#[test]
fn ac17_too_large_file_side_makes_the_type_change_too_large() {
    let f = EntryFacts {
        status: EntryStatus::TypeChanged,
        old_mode: Some(LINK),
        new_mode: Some(FILE),
        ..sized(Some(7), Some(MB20 + 1))
    };
    assert_eq!(
        kind(&f),
        EntryKind::TooLarge {
            old_size: Some(7),
            new_size: Some(MB20 + 1)
        }
    );
}

#[test]
fn ac17_long_line_on_the_file_side_still_flags_a_type_change() {
    let f = EntryFacts {
        status: EntryStatus::TypeChanged,
        old_mode: Some(LINK),
        new_mode: Some(FILE),
        old: SideFacts {
            size: Some(7),
            longest_line: 7,
        },
        new: SideFacts {
            size: Some(30_000),
            longest_line: 10_001,
        },
        ..facts()
    };
    assert_eq!(
        kind(&f),
        EntryKind::Text {
            no_highlighting: true
        }
    );
}

// AC15: sizes from the file system and from git.

fn repo(label: &str) -> (TestEnv, TestRepo) {
    let env = TestEnv::new();
    let repo = TestRepo::new(label);
    (env, repo)
}

fn rev_parse(repo: &TestRepo, spec: &str) -> String {
    String::from_utf8(repo.git(&["rev-parse", spec]))
        .expect("utf8")
        .trim()
        .to_string()
}

#[test]
fn ac15_working_tree_size_comes_from_the_file_system() {
    let (_env, repo) = repo("size-wt");
    repo.write("w.bin", &[7u8; 1234]);
    let got = working_tree_size(&repo.root, Path::new("w.bin")).expect("size");
    assert_eq!(got, 1234);
}

#[test]
fn ac15_working_tree_symlink_size_is_not_followed() {
    let (_env, repo) = repo("size-link");
    repo.write("big", &[1u8; 5000]);
    symlink("big", repo.root.join("l")).expect("symlink");
    let got = working_tree_size(&repo.root, Path::new("l")).expect("size");
    assert_eq!(got, 3);
}

#[test]
fn ac15_revision_size_is_the_stored_size_not_the_filtered_one() {
    let (_env, repo) = repo("size-rev");
    // With `eol=crlf` a filtered read would give 6 bytes; the stored blob has 4.
    repo.write(".gitattributes", b"* text eol=crlf\n");
    repo.write("t.txt", b"a\nb\n");
    repo.commit_all("add t");
    let id = rev_parse(&repo, "HEAD:t.txt");
    let got = read_size(
        &repo.runner(),
        Path::new("t.txt"),
        ContentSource::Revision(&id),
    )
    .expect("size");
    assert_eq!(got, Some(4));
}

#[test]
fn ac15_index_size_is_the_staged_size() {
    let (_env, repo) = repo("size-index");
    repo.write("s.txt", b"staged!");
    repo.git(&["add", "s.txt"]);
    // The working tree now differs from the index.
    repo.write("s.txt", b"much longer working tree text");
    let got = read_size(&repo.runner(), Path::new("s.txt"), ContentSource::Index).expect("size");
    assert_eq!(got, Some(7));
}

#[test]
fn ac15_absent_side_has_no_size() {
    let (_env, repo) = repo("size-absent");
    let got = read_size(&repo.runner(), Path::new("nothing"), ContentSource::Absent).expect("size");
    assert_eq!(got, None);
}

#[test]
fn ac15_unknown_revision_is_an_error() {
    let (_env, repo) = repo("size-bad");
    let bad = "f".repeat(40);
    let got = read_size(
        &repo.runner(),
        Path::new("README"),
        ContentSource::Revision(&bad),
    );
    assert!(got.is_err());
}

#[test]
fn ac15_missing_working_tree_file_error_names_the_path() {
    let (_env, repo) = repo("size-missing");
    let err = working_tree_size(&repo.root, Path::new("gone.bin")).expect_err("missing");
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    assert!(err.to_string().contains("gone.bin"), "{err}");
}

#[test]
fn ac15_an_absent_side_never_outweighs_the_present_one() {
    // The larger side is the present one: at the limit with the other side absent is not too
    // large, in either direction.
    assert_eq!(kind(&sized(None, Some(MB20))), plain_text());
    assert_eq!(kind(&sized(Some(MB20), None)), plain_text());
}

// Real entry shapes from git.

fn list(repo: &TestRepo) -> Vec<ChangedFile> {
    list_changes(&repo.runner(), "HEAD", false, &[])
        .expect("list")
        .entries
}

fn entry<'a>(entries: &'a [ChangedFile], path: &str) -> &'a ChangedFile {
    entries
        .iter()
        .find(|e| e.path == Path::new(path))
        .unwrap_or_else(|| panic!("{path} not listed: {entries:?}"))
}

#[test]
fn ac7_real_chmod_only_change_is_a_text_comparison_with_mode_change() {
    let (_env, repo) = repo("real-chmod");
    repo.write("run.sh", b"echo hi\n");
    repo.commit_all("add run.sh");
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(repo.root.join("run.sh"), fs::Permissions::from_mode(0o755))
        .expect("chmod");
    let entries = list(&repo);
    let got = classify(&EntryFacts::from_change(entry(&entries, "run.sh"), false));
    assert_eq!(got.kind, plain_text());
    assert_eq!(got.status.code(), 'M');
    assert_eq!(got.mode_change.expect("mode change").label(), "644 → 755");
}

#[test]
fn ac5_real_symlink_change_is_a_symlink_entry() {
    let (_env, repo) = repo("real-link");
    symlink("README", repo.root.join("l")).expect("symlink");
    repo.commit_all("add link");
    fs::remove_file(repo.root.join("l")).expect("rm");
    symlink("other", repo.root.join("l")).expect("symlink");
    let entries = list(&repo);
    let got = classify(&EntryFacts::from_change(entry(&entries, "l"), false));
    assert_eq!(got.kind, EntryKind::Symlink { read_only: true });
    assert_eq!(got.status.code(), 'M');
    assert_eq!(got.mode_change, None);
}

#[test]
fn ac4_real_submodule_change_is_a_submodule_entry() {
    let (_env, repo) = repo("real-sub");
    let sub = TempDir::new("subsrc");
    let sub_root = sub.path().join("s");
    fs::create_dir_all(&sub_root).expect("mkdir");
    git_in(&sub_root, &["init", "-q", "-b", "main"]);
    fs::write(sub_root.join("a"), "1\n").expect("write");
    git_in(&sub_root, &["add", "a"]);
    git_in(&sub_root, &["commit", "-q", "-m", "one"]);
    repo.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        sub_root.to_str().expect("utf8"),
        "sub",
    ]);
    repo.commit_all("add submodule");
    // Move the submodule to a new commit.
    let inner = repo.root.join("sub");
    fs::write(inner.join("a"), "2\n").expect("write");
    git_in(&inner, &["commit", "-q", "-am", "two"]);
    let entries = list(&repo);
    let got = classify(&EntryFacts::from_change(entry(&entries, "sub"), false));
    assert_eq!(got.kind, EntryKind::SubmoduleSummary);
    assert_eq!(got.status.code(), 'M');
}

#[test]
fn ac3_real_binary_change_is_a_binary_summary() {
    let (_env, repo) = repo("real-bin");
    repo.write("img.png", b"\x89PNG\0\0old");
    repo.commit_all("add img");
    repo.write("img.png", b"\x89PNG\0\0newer bytes"); // 9 bytes before, 17 after
    let entries = list(&repo);
    let change = entry(&entries, "img.png");
    let old_id = change.old_id.as_deref().expect("old id");
    let mut f = EntryFacts::from_change(change, false);
    f.old.size = read_size(
        &repo.runner(),
        &change.path,
        ContentSource::Revision(old_id),
    )
    .expect("old size");
    f.new.size = Some(working_tree_size(&repo.root, &change.path).expect("new size"));
    assert_eq!(
        kind(&f),
        EntryKind::BinarySummary {
            old_size: Some(9),
            new_size: Some(17)
        }
    );
}

#[test]
fn ac17_real_file_to_symlink_change_is_classified_by_its_file_side() {
    let (_env, repo) = repo("real-type");
    repo.write("t", b"text\n");
    repo.commit_all("add t");
    fs::remove_file(repo.root.join("t")).expect("rm");
    symlink("README", repo.root.join("t")).expect("symlink");
    let entries = list(&repo);
    let e = entry(&entries, "t");
    assert_eq!(e.status, ChangeStatus::TypeChanged);
    let got = classify(&EntryFacts::from_change(e, false));
    assert_eq!(got.status.code(), 'T');
    assert_eq!(got.kind, plain_text());
    assert_eq!(got.mode_change, None);
}
