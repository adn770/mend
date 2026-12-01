//! S062 tests: every buffer mend creates keeps at most 100 undo steps and 100 MB of undo copies
//! (AC5; D056, D063).
//!
//! The limits are read back from the buffers; mend takes "100 MB" as 100,000,000 bytes. A large
//! buffer is also edited, to show its history is cut by the size limit.

use std::path::{Path, PathBuf};

use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::review::ReviewModel;

use edtui::actions::RemoveChar;
use edtui::{EditorState, Index2};

use super::{App, Look, Setup};
use crate::app::loader::{Loaded, Loader};

/// D056's 100 MB, in bytes.
const MAX_UNDO_BYTES: usize = 100_000_000;

/// A loader that answers every start at once with a fixed pair of texts.
struct Instant {
    texts: (String, String),
    loaded: Vec<Loaded>,
}

impl Loader for Instant {
    fn start(&mut self, path: &Path) {
        self.loaded.push(Loaded {
            path: path.to_path_buf(),
            left: self.texts.0.clone(),
            right: self.texts.1.clone(),
            right_read_only: None,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.loaded)
    }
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

fn app(keymap: KeymapName, left: &str, right: &str) -> App {
    let mut model = ReviewModel::new();
    model.refresh(&[modified("a.rs")], &[], &[], &[]);
    let mut app = App::new(Setup {
        config: Config {
            keymap,
            ..Config::default()
        },
        model,
        loader: Box::new(Instant {
            texts: (left.to_string(), right.to_string()),
            loaded: Vec::new(),
        }),
        size: (100, 14),
        look: Look::default(),
    });
    app.poll();
    app
}

fn assert_limits(state: &EditorState, what: &str) {
    assert_eq!(state.max_undo_steps(), 100, "{what}: undo steps");
    assert_eq!(
        state.max_undo_bytes(),
        Some(MAX_UNDO_BYTES),
        "{what}: undo copies"
    );
}

/// Undoes until nothing changes any more and returns how many undos changed the text.
fn undo_all(state: &mut EditorState) -> usize {
    let mut count = 0;
    loop {
        let before = state.lines.clone();
        state.undo();
        if state.lines == before {
            return count;
        }
        count += 1;
    }
}

#[test]
fn ac5_both_buffers_of_an_opened_file_have_the_limits() {
    for keymap in [KeymapName::Meld, KeymapName::Vim] {
        let app = app(keymap, "one\ntwo\n", "one\nTWO\n");
        let view = app.open_file().expect("a file is open");
        assert_limits(&view.left, &format!("{keymap:?} left"));
        assert_limits(&view.right, &format!("{keymap:?} right"));
    }
}

#[test]
fn ac5_a_large_file_gets_the_limits_too() {
    let left: String = (0..20_000).map(|i| format!("line {i}\n")).collect();
    let right = left.replace("line 7\n", "LINE 7\n");
    let app = app(KeymapName::Meld, &left, &right);
    let view = app.open_file().expect("a file is open");
    assert_limits(&view.right, "20,000 lines");
}

#[test]
fn ac5_the_right_buffer_reloaded_from_disk_keeps_the_limits() {
    for keymap in [KeymapName::Meld, KeymapName::Vim] {
        let mut app = app(keymap, "one\ntwo\n", "one\nTWO\n");
        app.open_file_mut()
            .expect("a file is open")
            .reload_right("one\nthree\n", None, None);
        let view = app.open_file().expect("a file is open");
        assert_eq!(view.right.lines.to_string(), "one\nthree\n");
        assert_limits(&view.right, &format!("{keymap:?} reloaded right"));
    }
}

#[test]
fn ac5_many_edits_of_a_large_file_keep_the_history_under_100_mb() {
    // 20,000 lines of 100 characters: each undo copy holds 2,000,000 characters, 8 MB at
    // 4 bytes each before any per-line overhead, so fewer than 13 copies fit in 100 MB.
    let text: String = (0..20_000).map(|i| format!("{i:<99}x\n")).collect();
    let chars_per_copy = 20_000 * 100;
    let mut app = app(KeymapName::Meld, &text, &text);
    let right = &mut app.open_file_mut().expect("a file is open").right;
    let edits = 20;
    for row in 0..edits {
        right.cursor = Index2::new(row, 0);
        right.execute(RemoveChar(1));
    }
    let undos = undo_all(right);
    assert!(undos >= 1, "the newest step is kept");
    assert!(undos < edits, "older steps are dropped, {undos} kept");
    assert!(
        undos * chars_per_copy * std::mem::size_of::<char>() <= MAX_UNDO_BYTES,
        "{undos} copies exceed 100 MB"
    );
}

#[test]
fn ac5_the_left_buffer_reloaded_keeps_the_limits() {
    for keymap in [KeymapName::Meld, KeymapName::Vim] {
        let mut app = app(keymap, "one\ntwo\n", "one\nTWO\n");
        app.open_file_mut()
            .expect("a file is open")
            .reload_left("one\nthree\n".to_string(), None);
        let view = app.open_file().expect("a file is open");
        assert_eq!(view.left.lines.to_string(), "one\nthree\n");
        assert_limits(&view.left, &format!("{keymap:?} reloaded left"));
    }
}
