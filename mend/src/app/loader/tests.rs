//! S046 tests of the real loader: what each loading outcome becomes for the application, and the
//! worker thread's hand-over, including a panic reaching the caller (AC10; D034, S045).

use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mend_core::git::{ChangeStatus, ChangedFile, GitError, SubmoduleSummary};
use mend_core::review::{
    ClassifiedEntry, EntryContent, EntryKind, EntryStatus, LoadError, ReadOnlyReason, decode,
};

use super::{Arrival, GitLoader, Loaded, Loader, Placeholder, Unshown, arrival};
use crate::ui::summary::{Notice, Summary};

fn classified(kind: EntryKind) -> ClassifiedEntry {
    ClassifiedEntry {
        status: EntryStatus::Modified,
        path: PathBuf::from("a.rs"),
        kind,
        mode_change: None,
    }
}

fn text(left: &str, right: &str) -> EntryContent {
    EntryContent::Text {
        left: decode(left.as_bytes()),
        right: decode(right.as_bytes()),
        entry: classified(EntryKind::Text {
            no_highlighting: false,
        }),
    }
}

fn unshown(placeholder: Placeholder) -> Arrival {
    Arrival::Unshown(Unshown {
        path: PathBuf::from("a.rs"),
        placeholder,
    })
}

fn modified(path: &str) -> ChangedFile {
    ChangedFile {
        status: ChangeStatus::Modified,
        path: PathBuf::from(path),
        old_path: None,
        old_mode: Some(0o100644),
        new_mode: Some(0o100644),
        old_id: None,
        binary: false,
    }
}

#[test]
fn ac10_a_text_comparison_arrives_as_both_decoded_texts() {
    let got = arrival(PathBuf::from("a.rs"), Ok(text("one\r\n", "two\n")));
    assert_eq!(
        got,
        Arrival::Text(Loaded {
            path: PathBuf::from("a.rs"),
            left: "one\n".to_string(),
            right: "two\n".to_string(),
            right_read_only: None,
        })
    );
}

#[test]
fn ac10_a_binary_entry_arrives_as_its_summary() {
    let kind = EntryKind::BinarySummary {
        old_size: Some(3),
        new_size: None,
    };
    let got = arrival(
        PathBuf::from("a.rs"),
        Ok(EntryContent::Summary(classified(kind))),
    );
    assert_eq!(
        got,
        unshown(Placeholder::Summary(Summary::Binary {
            old: Some(3),
            new: None
        }))
    );
}

#[test]
fn ac10_a_too_large_entry_arrives_as_its_summary() {
    let kind = EntryKind::TooLarge {
        old_size: Some(30_000_000),
        new_size: Some(1),
    };
    let got = arrival(
        PathBuf::from("a.rs"),
        Ok(EntryContent::Summary(classified(kind))),
    );
    assert_eq!(
        got,
        unshown(Placeholder::Summary(Summary::TooLarge {
            old: Some(30_000_000),
            new: Some(1)
        }))
    );
}

#[test]
fn ac10_a_submodule_arrives_as_its_summary() {
    let summary = SubmoduleSummary {
        old: Some("a".repeat(40)),
        new: Some("b".repeat(40)),
        dirty: true,
    };
    let got = arrival(
        PathBuf::from("a.rs"),
        Ok(EntryContent::Submodule {
            summary: summary.clone(),
            entry: classified(EntryKind::SubmoduleSummary),
        }),
    );
    assert_eq!(
        got,
        unshown(Placeholder::Summary(Summary::Submodule(summary)))
    );
}

#[test]
fn ac10_a_timed_out_read_arrives_as_git_timed_out() {
    let got = arrival(
        PathBuf::from("a.rs"),
        Err(LoadError::Git(GitError::TimedOut)),
    );
    assert_eq!(got, unshown(Placeholder::Notice(Notice::GitTimedOut)));
}

#[test]
fn ac10_another_failure_arrives_as_its_text() {
    let error = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "a.rs: denied");
    let got = arrival(PathBuf::from("a.rs"), Err(LoadError::Io(error)));
    assert_eq!(got, unshown(Placeholder::Error("a.rs: denied".to_string())));
}

/// How long a test waits for the worker before it fails: far beyond any hand-over, it only keeps
/// a regression from hanging the suite.
const WORKER_DEADLINE: Duration = Duration::from_secs(30);

/// Calls `finished` and `unshown` until one of them has something; the worker is a real thread,
/// so the hand-over is awaited by asking again rather than by sleeping. Fails past
/// [`WORKER_DEADLINE`].
fn wait_for(loader: &mut GitLoader) -> (Vec<Loaded>, Vec<Unshown>) {
    let deadline = Instant::now() + WORKER_DEADLINE;
    while Instant::now() < deadline {
        let loaded = loader.finished();
        let unshown = loader.unshown();
        if !loaded.is_empty() || !unshown.is_empty() {
            return (loaded, unshown);
        }
        std::thread::yield_now();
    }
    panic!("nothing arrived from the worker within {WORKER_DEADLINE:?}");
}

#[test]
fn ac10_the_worker_reads_a_started_file_and_hands_it_over() {
    let mut loader = GitLoader::spawn(
        vec![modified("a.rs")],
        Box::new(|change| {
            assert_eq!(change.path, Path::new("a.rs"));
            Ok(text("left\n", "right\n"))
        }),
    )
    .expect("the worker starts");
    assert!(loader.finished().is_empty(), "nothing was started");
    loader.start(Path::new("a.rs"));
    let (loaded, unshown) = wait_for(&mut loader);
    assert_eq!(
        loaded,
        vec![Loaded {
            path: PathBuf::from("a.rs"),
            left: "left\n".to_string(),
            right: "right\n".to_string(),
            right_read_only: None,
        }]
    );
    assert!(unshown.is_empty());
}

#[test]
fn ac10_the_worker_hands_over_what_has_no_text() {
    let mut loader = GitLoader::spawn(
        vec![modified("a.rs")],
        Box::new(|_| Err(LoadError::Git(GitError::TimedOut))),
    )
    .expect("the worker starts");
    loader.start(Path::new("a.rs"));
    let (loaded, unshown) = wait_for(&mut loader);
    assert!(loaded.is_empty());
    assert_eq!(
        unshown,
        vec![Unshown {
            path: PathBuf::from("a.rs"),
            placeholder: Placeholder::Notice(Notice::GitTimedOut),
        }]
    );
}

#[test]
fn ac10_a_file_not_in_the_review_is_not_read() {
    let mut loader = GitLoader::spawn(
        vec![modified("a.rs")],
        Box::new(|change| panic!("{} must not be read", change.path.display())),
    )
    .expect("the worker starts");
    loader.start(Path::new("other.rs"));
    // Nothing reaches the worker, so it never panics and nothing ever arrives.
    for _ in 0..1000 {
        assert!(loader.finished().is_empty());
        assert!(loader.unshown().is_empty());
        std::thread::yield_now();
    }
}

#[test]
fn ac10_a_panic_on_the_worker_reaches_the_caller() {
    let mut loader = GitLoader::spawn(
        vec![modified("a.rs")],
        Box::new(|_| panic!("worker failed")),
    )
    .expect("the worker starts");
    loader.start(Path::new("a.rs"));
    let deadline = Instant::now() + WORKER_DEADLINE;
    let caught = panic::catch_unwind(AssertUnwindSafe(|| {
        while Instant::now() < deadline {
            loader.finished();
            std::thread::yield_now();
        }
    }));
    let payload = caught.expect_err("the worker's panic is raised again");
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default();
    assert!(message.contains("worker failed"), "{message:?}");
}

/// A text comparison of two byte strings, decoded as the real loading decodes them.
fn bytes(left: &[u8], right: &[u8]) -> EntryContent {
    EntryContent::Text {
        left: decode(left),
        right: decode(right),
        entry: classified(EntryKind::Text {
            no_highlighting: false,
        }),
    }
}

/// The reason the right side of an arrival is read-only, panicking when it is not a text one.
fn right_read_only(content: EntryContent) -> Option<ReadOnlyReason> {
    match arrival(PathBuf::from("a.rs"), Ok(content)) {
        Arrival::Text(loaded) => loaded.right_read_only,
        other => panic!("expected a text arrival, got {other:?}"),
    }
}

#[test]
fn ac4_a_right_side_that_is_not_utf8_arrives_read_only() {
    // 0xE9 is Latin-1 `é` and invalid as UTF-8 (D043).
    let got = right_read_only(bytes(b"a\n", b"caf\xe9\n"));
    assert_eq!(got, Some(ReadOnlyReason::NotUtf8));
}

#[test]
fn ac4_a_right_side_with_mixed_line_endings_arrives_read_only() {
    let got = right_read_only(bytes(b"a\n", b"one\r\ntwo\n"));
    assert_eq!(got, Some(ReadOnlyReason::MixedLineEndings));
}

#[test]
fn ac4_a_right_side_that_is_valid_utf8_with_one_line_ending_style_is_editable() {
    assert_eq!(right_read_only(bytes(b"a\n", b"one\ntwo\n")), None);
    assert_eq!(right_read_only(bytes(b"a\n", b"one\r\ntwo\r\n")), None);
    assert_eq!(
        right_read_only(bytes(b"a\n", "h\u{e9}llo\n".as_bytes())),
        None
    );
}

#[test]
fn ac4_only_the_right_side_decides_editability() {
    // The left side is never editable, so its own problems change nothing for the right pane; the
    // right side's problems are still seen.
    assert_eq!(right_read_only(bytes(b"caf\xe9\n", b"fine\n")), None);
    assert_eq!(
        right_read_only(bytes(b"caf\xe9\n", b"caf\xe9\n")),
        Some(ReadOnlyReason::NotUtf8)
    );
}
