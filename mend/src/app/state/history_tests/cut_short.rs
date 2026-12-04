//! S091 tests: a walk cut short by a failed page says so: the commit list ends with the row
//! `commits not loaded: refresh to retry`, the status line's `n` is followed by `!`, no further
//! page is asked for, a filter with no match shows the row, and `refresh` clears the mark
//! (AC1 to AC6; D034, D076; owner Q304, Q305, Q309).
//!
//! The harness is S086's ([`Fx`]), over the long history (561 commits, pages of 500 and 61) with a
//! walk runner that times out after 400 ms. A `git` first on `PATH` ([`WrapGit`]) makes the walk's
//! `git log -z` go silent after the first page (`stall`: it writes the first 501 commits, which
//! is the first page and the commit read past it, then sleeps) or before any output (`delay`);
//! removing the mode file lets the next `git log` work.
//!
//! The screen to expect with the walk cut short at the end of the first page, in the commit list
//! of 11 rows at 120 x 40: `record 70` to `record 61` above `commits not loaded: refresh to
//! retry`; the status line `commit 500/500! . file 1/1 . change 1/1`.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use mend_core::config::KeymapName;
use mend_core::git::GitRunner;

use super::{BOTH, Fx, Keys, Repo, long_history};
use crate::ui::navigator::{COMMITS_NOT_LOADED as CUT, NO_MATCHING_COMMITS as NO_MATCH};

/// The fake git, shared with the end-to-end test of S091 (S092): it finds its control folder in
/// `MEND_TEST_STALL_DIR` and the real git in `MEND_TEST_REAL_GIT`.
const SCRIPT: &str = include_str!("../../../../../test-support/stalling-git.sh");

/// The variable naming the control folder.
const STALL_DIR: &str = "MEND_TEST_STALL_DIR";

/// The variable naming the real git.
const REAL_GIT: &str = "MEND_TEST_REAL_GIT";

/// What the status line says of the failed page (D034).
const TIMED_OUT: &str = "git timed out";

/// A `git` first on `PATH` that runs the real git, except for the walk's `git log -z` (the one
/// that reads the walk, the only one that passes `-z`): with the file `stall` in its directory it
/// writes the first commits, as many as the file says or 501 when it is empty, and then keeps its
/// output open without a word, and with the file `delay` it first sleeps that many seconds. Each
/// walk's git appends its pid to `walks`. Dropping it restores `PATH` and the two variables of
/// [`SCRIPT`]; the caller holds the environment lock ([`Repo`]).
pub(super) struct WrapGit {
    dir: PathBuf,
    saved: Option<std::ffi::OsString>,
    saved_vars: Vec<(&'static str, Option<std::ffi::OsString>)>,
}

impl WrapGit {
    /// Puts the wrapper first on `PATH`, no mode set. `_repo` is the proof that the environment
    /// lock is held.
    pub(super) fn install(_repo: &Repo) -> WrapGit {
        let saved = std::env::var_os("PATH");
        let path = saved.clone().expect("PATH");
        let real = std::env::split_paths(&path)
            .map(|dir| dir.join("git"))
            .find(|git| git.is_file())
            .expect("git on PATH");
        let dir = std::env::temp_dir().join(format!("mend-s091-wrap-{}", std::process::id()));
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).expect("create bin");
        let git = bin.join("git");
        std::fs::write(&git, SCRIPT).expect("write wrapper");
        std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let mut paths = vec![bin];
        paths.extend(std::env::split_paths(&path));
        let saved_vars = [STALL_DIR, REAL_GIT]
            .map(|name| (name, std::env::var_os(name)))
            .to_vec();
        // SAFETY: the caller holds the environment lock for as long as this value lives.
        unsafe {
            std::env::set_var("PATH", std::env::join_paths(paths).expect("join PATH"));
            std::env::set_var(STALL_DIR, &dir);
            std::env::set_var(REAL_GIT, &real);
        }
        WrapGit {
            dir,
            saved,
            saved_vars,
        }
    }

    /// Switches the mode file `name` on, with `contents`.
    pub(super) fn set(&self, name: &str, contents: &str) {
        std::fs::write(self.dir.join(name), contents).expect("write mode");
    }

    /// Switches the mode file `name` off.
    fn clear(&self, name: &str) {
        let _ = std::fs::remove_file(self.dir.join(name));
    }

    /// How many `git log -z` the walk has started so far.
    fn walks(&self) -> usize {
        std::fs::read_to_string(self.dir.join("walks"))
            .map(|text| text.lines().count())
            .unwrap_or(0)
    }
}

impl Drop for WrapGit {
    fn drop(&mut self) {
        // SAFETY: the lock is still held: `Fx` drops this before its repository.
        unsafe {
            match self.saved.take() {
                Some(path) => std::env::set_var("PATH", path),
                None => std::env::remove_var("PATH"),
            }
            for (name, value) in std::mem::take(&mut self.saved_vars) {
                match value {
                    Some(value) => std::env::set_var(name, value),
                    None => std::env::remove_var(name),
                }
            }
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn ac5_the_wrapper_sets_its_two_variables_while_it_lives_and_restores_them_after() {
    let repo = Repo::new();
    let names = ["PATH", STALL_DIR, REAL_GIT];
    let original = [STALL_DIR, REAL_GIT].map(|name| (name, std::env::var_os(name)));
    // SAFETY: the repository holds the environment lock.
    unsafe {
        std::env::set_var(STALL_DIR, "/before/stall");
        std::env::remove_var(REAL_GIT);
    }
    let before: Vec<_> = names.iter().map(std::env::var_os).collect();
    let wrap = WrapGit::install(&repo);
    assert_eq!(
        std::env::var_os(STALL_DIR).map(PathBuf::from),
        Some(wrap.dir.clone())
    );
    let real = std::env::var_os(REAL_GIT)
        .map(PathBuf::from)
        .expect("real git set");
    assert!(real.ends_with("git") && real.is_file(), "{real:?}");
    drop(wrap);
    let after: Vec<_> = names.iter().map(std::env::var_os).collect();
    for (name, value) in original {
        // SAFETY: as above.
        unsafe {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
    }
    assert_eq!(after, before);
}

/// The long history, walking, whose walk goes silent after its first page.
fn stalled(keymap: KeymapName) -> Fx {
    let repo = Repo::new();
    long_history(&repo, 560);
    let wrap = WrapGit::install(&repo);
    wrap.set("stall", "");
    Fx::over_with(
        repo,
        keymap,
        120,
        40,
        Some(Duration::from_millis(400)),
        Some(wrap),
    )
    .walking()
}

impl Fx {
    /// The mode wrapper of this fixture.
    fn wrapper(&self) -> &WrapGit {
        self.wrap.as_ref().expect("the fixture has a wrapper")
    }

    /// Whether the commit list shows the row of a walk cut short.
    fn shows_cut(&mut self) -> bool {
        self.list_rows().iter().any(|row| row == CUT)
    }

    /// The status line up to its `change` counter, which the hints that follow leave out.
    fn position(&mut self) -> String {
        let status = self.status();
        let end = status.find("change ").map_or(status.len(), |at| at + 7);
        status[..end].to_string()
    }

    /// The subjects the commit list shows, without its empty rows.
    fn subjects(&mut self) -> Vec<String> {
        self.list_rows()
            .into_iter()
            .filter(|row| !row.is_empty())
            .collect()
    }

    /// Reads the first page's end: the selection goes to the last loaded commit, the page asked
    /// for fails, and the list shows the row. The error is shown and left on the status line.
    fn cut_short(&mut self) {
        self.focus_commit_list();
        self.keys("end");
        self.failed_page();
    }

    /// Waits for the failed page's error.
    fn page_error(&mut self) {
        self.wait("the failed page's error", |fx| {
            fx.status().contains(TIMED_OUT)
        });
    }

    /// Waits for the failed page's error, then checks that the list shows the row with it.
    fn failed_page(&mut self) {
        self.page_error();
        assert!(
            self.shows_cut(),
            "the list ends with the row once the page has failed:\n{}",
            self.rows().join("\n")
        );
    }
}

// ---- AC1: the row ----

#[test]
fn ac1_a_failed_page_shows_its_error_once_and_the_list_ends_with_the_row() {
    for keymap in BOTH {
        let mut fx = stalled(keymap);
        fx.cut_short();
        assert!(
            fx.status().contains(TIMED_OUT),
            "{keymap:?}: {}",
            fx.status()
        );
        let rows = fx.list_rows();
        assert_eq!(rows[10], CUT, "{keymap:?}: {rows:#?}");
        assert_eq!(
            rows[9], "record 61",
            "{keymap:?}: the last commit is above the row"
        );
        // The error stays until `esc`, which removes it; it is not shown again.
        fx.keys("esc");
        assert!(
            !fx.status().contains(TIMED_OUT),
            "{keymap:?}: {}",
            fx.status()
        );
        fx.quiet();
        assert!(
            !fx.status().contains(TIMED_OUT),
            "{keymap:?}: {}",
            fx.status()
        );
    }
}

#[test]
fn ac1_the_row_is_drawn_as_the_loading_row_is_drawn_not_as_a_commit() {
    let mut fx = stalled(KeymapName::Meld);
    fx.cut_short();
    let nav = fx.nav();
    let buf = fx.buffer();
    // The list's rows are 11 inside the border; the row is the last, the selected commit above.
    let row = nav.y + 1 + 10;
    let column = nav.x + 1;
    let style = |y: u16| {
        let cell = &buf[(column, y)];
        (cell.fg, cell.bg, cell.modifier)
    };
    assert_eq!(
        Fx::text(&buf, row, nav.x + 1, nav.x + 1 + CUT.len() as u16),
        CUT
    );
    // A commit that is not selected is drawn in the plain style, as the row is.
    assert_eq!(style(row), style(row - 2), "the row is plain, not selected");
    assert_ne!(style(row), style(row - 1), "the selected commit is marked");
}

#[test]
fn ac1_the_row_cannot_be_selected_and_the_movement_keys_stop_at_the_last_commit() {
    for keymap in BOTH {
        let mut fx = stalled(keymap);
        fx.cut_short();
        assert_eq!(fx.commit_counter(), "commit 500/500!", "{keymap:?}");
        fx.keys("down");
        assert_eq!(fx.commit_counter(), "commit 500/500!", "{keymap:?}: down");
        fx.keys("end");
        assert_eq!(fx.commit_counter(), "commit 500/500!", "{keymap:?}: end");
        fx.keys(Keys::of(keymap).next_commit);
        assert_eq!(
            fx.commit_counter(),
            "commit 500/500!",
            "{keymap:?}: next-commit"
        );
        // The commit above the row is still reachable, and the row is still there.
        fx.keys("up");
        assert_eq!(fx.commit_counter(), "commit 499/500!", "{keymap:?}: up");
        assert!(fx.shows_cut(), "{keymap:?}");
        // The row is not a commit a click selects.
        let nav = fx.nav();
        fx.keys("end");
        fx.click(nav.x + 2, nav.y + 1 + 10);
        assert_eq!(fx.commit_counter(), "commit 500/500!", "{keymap:?}: click");
    }
}

// ---- AC2: the `!` ----

#[test]
fn ac2_the_status_line_reads_commit_i_n_bang_and_keeps_it_while_moving() {
    for keymap in BOTH {
        let mut fx = stalled(keymap);
        assert_eq!(fx.commit_counter(), "commit 1/500+", "{keymap:?}: before");
        fx.cut_short();
        assert_eq!(fx.commit_counter(), "commit 500/500!", "{keymap:?}");
        fx.keys("up");
        assert_eq!(fx.commit_counter(), "commit 499/500!", "{keymap:?}: up");
        fx.keys("home");
        assert_eq!(fx.commit_counter(), "commit 1/500!", "{keymap:?}: home");
        fx.keys(Keys::of(keymap).next_commit);
        assert_eq!(
            fx.commit_counter(),
            "commit 2/500!",
            "{keymap:?}: next-commit"
        );
        // Through the commit's files.
        fx.advance(100);
        fx.keys(Keys::of(keymap).next_file);
        assert_eq!(
            fx.commit_counter(),
            "commit 2/500!",
            "{keymap:?}: next-file"
        );
        fx.keys(Keys::of(keymap).next_change);
        assert_eq!(
            fx.commit_counter(),
            "commit 2/500!",
            "{keymap:?}: next-change"
        );
    }
}

// ---- AC3: no further page ----

#[test]
fn ac3_no_further_page_is_asked_for_and_the_error_is_not_repeated() {
    for keymap in BOTH {
        let mut fx = stalled(keymap);
        fx.cut_short();
        assert_eq!(fx.wrapper().walks(), 1, "{keymap:?}: one git log so far");
        fx.keys("esc");
        // Moving to the last commit, and a filter that needs more commits, ask for nothing.
        fx.keys("home");
        fx.keys("end");
        fx.quiet();
        assert!(
            !fx.status().contains(TIMED_OUT),
            "{keymap:?}: {}",
            fx.status()
        );
        fx.typed("/");
        fx.typed("initial");
        fx.quiet();
        assert_eq!(fx.subjects(), [CUT], "{keymap:?}");
        assert!(
            !fx.status().contains(TIMED_OUT),
            "{keymap:?}: {}",
            fx.status()
        );
        assert_eq!(fx.wrapper().walks(), 1, "{keymap:?}: no git started");
    }
}

#[test]
fn ac3_the_walk_stays_cut_short_for_as_long_as_it_is_left() {
    let mut fx = stalled(KeymapName::Meld);
    fx.cut_short();
    fx.keys("esc");
    // Even with the git that works again, nothing reads on by itself.
    fx.wrapper().clear("stall");
    fx.keys("end");
    fx.quiet();
    assert_eq!(fx.commit_counter(), "commit 500/500!");
    assert!(fx.shows_cut());
    assert_eq!(fx.wrapper().walks(), 1);
}

// ---- AC4: the filter ----

#[test]
fn ac4_a_filter_with_no_loaded_match_shows_the_row_instead_of_no_matching_commits() {
    for keymap in BOTH {
        let mut fx = stalled(keymap);
        fx.cut_short();
        fx.typed("/zzz");
        assert_eq!(fx.subjects(), [CUT], "{keymap:?}");
        assert!(!fx.contains(NO_MATCH), "{keymap:?}");
        // The commit part is left out, as Q305 gives; the rest of the position stays.
        let status = fx.position();
        assert!(!status.contains("commit "), "{keymap:?}: {status}");
        assert!(status.contains("file "), "{keymap:?}: {status}");
        assert!(status.contains("change "), "{keymap:?}: {status}");
        fx.keys("enter");
        assert_eq!(fx.subjects(), [CUT], "{keymap:?}: kept filter");
    }
}

#[test]
fn ac4_a_filter_with_matches_lists_them_and_ends_with_the_row() {
    for keymap in BOTH {
        let mut fx = stalled(keymap);
        fx.cut_short();
        // `record 61` to `record 69` are loaded; `record 6` and `record 60` are on the page
        // that failed.
        fx.typed("/record 6");
        let subjects = fx.subjects();
        assert_eq!(subjects.len(), 10, "{keymap:?}: {subjects:#?}");
        assert!(
            subjects[..9].iter().all(|s| s.starts_with("record 6")),
            "{keymap:?}"
        );
        assert_eq!(subjects[9], CUT, "{keymap:?}");
        assert_eq!(fx.commit_counter(), "commit 1/9!", "{keymap:?}");
        assert_eq!(
            fx.wrapper().walks(),
            1,
            "{keymap:?}: no git for the short list"
        );
    }
}

#[test]
fn ac4_a_filter_that_needs_a_page_which_then_fails_shows_the_row_not_loading() {
    let mut fx = stalled(KeymapName::Meld);
    fx.focus_commit_list();
    // `initial` is on the second page.
    fx.typed("/initial");
    fx.failed_page();
    assert_eq!(fx.subjects(), [CUT]);
    assert!(!fx.contains("loading"));
    assert!(!fx.contains(NO_MATCH));
    assert!(!fx.position().contains("commit "));
}

// ---- AC5: refresh ----

#[test]
fn ac5_refresh_clears_the_mark_once_its_first_page_is_read() {
    for keymap in BOTH {
        let mut fx = stalled(keymap);
        fx.cut_short();
        fx.keys("home");
        fx.keys("esc");
        fx.wrapper().clear("stall");
        fx.refresh();
        fx.wait("the refreshed list", |fx| {
            fx.commit_counter() == "commit 1/500+"
        });
        assert!(!fx.shows_cut(), "{keymap:?}");
        assert!(
            !fx.commit_counter().contains('!'),
            "{keymap:?}: {}",
            fx.status()
        );
        // The selection is far from the end: no page is asked for.
        fx.quiet();
        assert_eq!(fx.commit_counter(), "commit 1/500+", "{keymap:?}");
        // Near the end, pages are asked for again, and the walk reads on to its end.
        fx.keys("end");
        fx.wait("the next page", |fx| {
            fx.commit_counter() == "commit 500/561"
        });
        assert!(!fx.shows_cut(), "{keymap:?}");
        assert!(
            !fx.commit_counter().contains('!'),
            "{keymap:?}: {}",
            fx.status()
        );
        assert_eq!(
            fx.wrapper().walks(),
            2,
            "{keymap:?}: the first walk and the refresh's"
        );
    }
}

#[test]
fn ac5_a_refresh_whose_own_page_fails_marks_the_list_cut_short() {
    for keymap in BOTH {
        // The first page is read, nothing failed yet.
        let mut fx = stalled(keymap);
        fx.focus_commit_list();
        fx.wrapper().clear("stall");
        assert_eq!(fx.commit_counter(), "commit 1/500+", "{keymap:?}");
        assert!(!fx.shows_cut(), "{keymap:?}");
        // The refresh's git says nothing for longer than the timeout.
        fx.wrapper().set("delay", "3");
        fx.refresh();
        fx.page_error();
        assert_eq!(fx.commit_counter(), "commit 1/500!", "{keymap:?}");
        // The row ends the list, below the commits the list's panel holds.
        fx.keys("end");
        assert!(fx.shows_cut(), "{keymap:?}: {}", fx.rows().join("\n"));
        fx.keys("home");
        // As after any failed page, nothing reads on until the next refresh, which works.
        fx.wrapper().clear("delay");
        fx.keys("esc");
        fx.keys("end");
        fx.quiet();
        assert_eq!(fx.commit_counter(), "commit 500/500!", "{keymap:?}");
        fx.refresh();
        fx.wait("the walk read on", |fx| {
            fx.commit_counter() == "commit 500/561"
        });
        assert!(!fx.shows_cut(), "{keymap:?}");
    }
}

#[test]
fn ac5_refresh_clears_the_mark_on_its_first_page_before_it_replaces_the_list() {
    // 1060 commits: pages of 500, 500 and 60. The first walk goes silent on its third page.
    let repo = Repo::new();
    long_history(&repo, 1060);
    let wrap = WrapGit::install(&repo);
    wrap.set("stall", "1001");
    let mut fx = Fx::over_with(
        repo,
        KeymapName::Meld,
        120,
        40,
        Some(Duration::from_millis(400)),
        Some(wrap),
    )
    .walking();
    fx.focus_commit_list();
    fx.keys("end");
    fx.wait("the second page", |fx| {
        fx.commit_counter() == "commit 500/1000+"
    });
    fx.keys("end");
    fx.failed_page();
    assert_eq!(fx.commit_counter(), "commit 1000/1000!");
    fx.keys("esc");
    // The refresh's walk reads its first page, then goes silent on its second: the selected
    // commit is the thousandth, so the refresh needs both pages before it replaces the list.
    fx.wrapper().set("stall", "501");
    fx.refresh();
    fx.wait("the refresh's first page", |fx| {
        fx.commit_counter() == "commit 1000/1000+"
    });
    assert!(!fx.shows_cut(), "{}", fx.rows().join("\n"));
    // Its second page fails: the list is cut short again.
    fx.failed_page();
    assert_eq!(fx.commit_counter(), "commit 1000/1000!");
}

// ---- AC6: never marked ----

#[test]
fn ac6_a_walk_read_to_its_end_is_not_marked() {
    for keymap in BOTH {
        let mut fx = super::long_fx(keymap);
        fx.focus_commit_list();
        fx.keys("end");
        fx.wait("the next page", |fx| {
            fx.commit_counter() == "commit 500/561"
        });
        fx.keys("end");
        assert_eq!(fx.commit_counter(), "commit 561/561", "{keymap:?}");
        fx.quiet();
        assert!(!fx.shows_cut(), "{keymap:?}");
        assert!(
            !fx.commit_counter().contains('!'),
            "{keymap:?}: {}",
            fx.status()
        );
        assert_eq!(
            fx.list_rows().last().map(String::as_str),
            Some("initial"),
            "{keymap:?}"
        );
    }
}

#[test]
fn ac6_a_walk_replaced_by_refresh_while_a_page_is_on_its_way_is_not_marked() {
    for keymap in BOTH {
        let mut fx = stalled(keymap);
        fx.focus_commit_list();
        // The page asked for goes silent; the refresh's git works. The old walk is replaced
        // (or fails first, and the refresh clears that): either way the list ends unmarked.
        fx.keys("end");
        fx.wrapper().clear("stall");
        fx.refresh();
        fx.wait("the walk read on", |fx| {
            fx.commit_counter() == "commit 500/561"
        });
        fx.quiet();
        assert_eq!(fx.commit_counter(), "commit 500/561", "{keymap:?}");
        assert!(!fx.shows_cut(), "{keymap:?}");
        assert!(
            !fx.commit_counter().contains('!'),
            "{keymap:?}: {}",
            fx.status()
        );
    }
}

#[test]
fn ac6_a_page_of_a_walk_stopped_on_purpose_is_not_marked() {
    for keymap in BOTH {
        // The walk is stopped before its next page is read, as replacing or dropping it stops
        // it: the page it is asked for fails with `GitError::Stopped`.
        let mut fx = super::long_repo_fx(keymap);
        let (walk, runner) = fx.walk.take().expect("the walk is given once");
        walk.stopper().stop();
        let root = GitRunner::new(fx.repo.root());
        fx.app.set_walk(walk, runner, root, None, Vec::new());
        fx.focus_commit_list();
        fx.keys("end");
        fx.wait("the stopped page", |fx| {
            fx.commit_counter() == "commit 500/500"
        });
        fx.quiet();
        assert!(!fx.shows_cut(), "{keymap:?}: {}", fx.rows().join("\n"));
        assert_eq!(fx.commit_counter(), "commit 500/500", "{keymap:?}");
        fx.typed("/zzz");
        assert!(
            fx.contains(NO_MATCH),
            "{keymap:?}: {}",
            fx.rows().join("\n")
        );
    }
}

#[test]
fn ac6_a_refresh_replaced_by_another_is_not_marked() {
    let mut fx = super::long_fx(KeymapName::Meld);
    fx.focus_commit_list();
    fx.refresh();
    fx.refresh();
    fx.wait("the refreshed list", |fx| {
        fx.commit_counter() == "commit 1/500+"
    });
    fx.quiet();
    assert_eq!(fx.commit_counter(), "commit 1/500+");
    assert!(!fx.shows_cut());
    assert!(!fx.commit_counter().contains('!'), "{}", fx.status());
}
