//! S085 AC3 and AC4 on screen: the commit list, the message panel and the details subpanel of
//! the first commit of `mend --log` on the `history` fixture (D067, D076).
//!
//! At 120 x 40 in `iterm2` the sidebar is shown and takes 30 columns; the navigator takes 13 rows
//! (33% of 40, rounded down) above the status line and 90 columns, the list the first 45 and the
//! message panel the other 45, each with 43 columns inside its borders. The fixture is
//! deterministic: the newest commit is the merge of `topic` (tagged `v1.0`), and the walk holds
//! 531 commits, so the first page of 500 leaves more to load. Dates are in UTC (`TZ=UTC`).

mod log_support;

use log_support::{Navigator, cell, cut, git, id_of, short, sidebar_width, slice};
use mend_e2e::{Mend, Options, Term};

/// Starts `mend --log <args>` on the `history` fixture in `iterm2` at `columns` x `rows`.
fn start_log(columns: u16, rows: u16, args: &[&str]) -> Option<Mend> {
    let mut options = Options::new().arg("--log");
    for arg in args {
        options = options.arg(arg);
    }
    Mend::start_with("history", Term::iterm2().size(columns, rows), options)
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_commit_list_holds_one_row_per_commit_with_its_subject_only() {
    let Some(mend) = start_log(120, 40, &[]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    assert_eq!((nav.top, nav.height), (26, 13), "{}", screen.text());
    assert_eq!(nav.list_width(), 43);
    let subjects = git(mend.repo(), &["log", "--format=%s", "-n", "11"]);
    let expected: Vec<String> = subjects
        .lines()
        .map(|subject| cut(subject, nav.list_width()))
        .collect();
    assert_eq!(nav.list(&screen), expected, "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_subject_wider_than_the_list_is_cut_with_an_ellipsis() {
    let Some(mend) = start_log(120, 40, &[]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let row = nav
        .list(&screen)
        .into_iter()
        .find(|row| row.starts_with("rework how the application"))
        .unwrap_or_else(|| panic!("the long subject is listed:\n{}", screen.text()));
    assert!(row.ends_with('…'), "{row:?}");
    assert_eq!(row.chars().count(), nav.list_width(), "{row:?}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_selected_row_is_marked_as_the_sidebar_marks_its_selected_row() {
    let Some(mend) = start_log(120, 40, &[]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let text_col = nav.left + 1;
    let first = nav.top + 1;
    let selected = cell(&screen, text_col, first);
    let other = cell(&screen, text_col, first + 1);
    // The sidebar marks its selected row in reverse video when focused and in bold otherwise.
    assert!(
        selected.attrs.bold || selected.attrs.reverse,
        "the first row is marked: {selected:?}\n{}",
        screen.text()
    );
    assert!(!other.attrs.bold && !other.attrs.reverse, "{other:?}");
    for row in first + 2..nav.top + nav.height - 1 {
        let c = cell(&screen, text_col, row);
        assert_eq!((c.fg, c.bg, c.attrs), (other.fg, other.bg, other.attrs));
    }
}

#[test]
fn ac3_the_message_panel_holds_the_message_and_the_details_at_its_bottom() {
    let Some(mend) = start_log(120, 40, &[]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let rows = nav.message(&screen);
    assert_eq!(rows[0], "Merge branch 'topic'", "{}", screen.text());
    // The details are the last rows of the panel, down to its last inner row.
    let id = git(mend.repo(), &["rev-parse", "HEAD"]);
    let (at, taken) = hash_item(&rows, &id)
        .unwrap_or_else(|| panic!("the details start with the hash:\n{}", screen.text()));
    assert_eq!(
        taken,
        2,
        "the hash wraps onto a second row:\n{}",
        screen.text()
    );
    // Four items on five rows: the hash item takes two (Q297).
    assert_eq!(rows.len() - at, 5, "four details items:\n{}", screen.text());
}

/// Where the hash item `commit <id>` begins among `rows`, and how many rows it takes: wider than
/// the panel, it wraps onto the next rows as the message does, whole when they are joined
/// (Q297). `None` when no rows join into it.
fn hash_item(rows: &[String], id: &str) -> Option<(usize, usize)> {
    let item = format!("commit {id}");
    (0..rows.len()).find_map(|at| {
        let mut joined = String::new();
        for (taken, row) in rows[at..].iter().enumerate() {
            joined.push_str(row);
            if joined == item {
                return Some((at, taken + 1));
            }
            if row.is_empty() || !item.starts_with(&joined) {
                return None;
            }
        }
        None
    })
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_long_message_is_wrapped_to_the_panel_and_complete() {
    // Tall enough for the whole message beside its details: 90 rows, a navigator of 29.
    let id = id_of(history_path(), "rework how the application greets");
    let Some(mend) = start_log(120, 90, &[&id]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    assert_eq!(nav.height, 29, "{}", screen.text());
    let rows = nav.message(&screen);
    let (details, _) = hash_item(&rows, &id)
        .unwrap_or_else(|| panic!("the details start with the hash:\n{}", screen.text()));
    // The rule of S098 sits between the message and the details.
    assert!(
        details > 0 && rows[details - 1].chars().all(|c| c == '─'),
        "{rows:?}"
    );
    let message = &rows[..details - 1];
    assert!(
        message[0].starts_with("rework how the application greets"),
        "{message:?}"
    );
    let shown: String = message.concat().split_whitespace().collect();
    let body = git(mend.repo(), &["log", "-1", "--format=%B", &id]);
    let whole: String = body.split_whitespace().collect();
    assert_eq!(
        shown,
        whole,
        "the whole message is shown:\n{}",
        screen.text()
    );
    // The paragraphs stay apart: three blank rows between the four of them.
    let last = message.iter().rposition(|row| !row.is_empty()).unwrap_or(0);
    let blank = message[..last].iter().filter(|row| row.is_empty()).count();
    assert_eq!(blank, 3, "{message:?}");
    // The long line did not run off the panel: the panel's right border is intact.
    for row in nav.inner_rows() {
        let c = cell(&screen, nav.right - 1, row);
        assert_eq!(c.ch, '│', "row {row}:\n{}", screen.text());
    }
}

/// The folder of the fixture's repository, for lookups that do not need mend's copy.
fn history_path() -> &'static std::path::Path {
    log_support::history_repo()
}

// AC4

/// The details items at the bottom of the message panel of the first commit, `id`, from the
/// hash item down to the panel's last inner row: the hash item wraps onto two rows (Q297), which
/// are joined into one item here, and every other item takes one row.
fn details(mend: &Mend, id: &str) -> Vec<String> {
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let rows = nav.message(&screen);
    let (at, taken) = hash_item(&rows, id)
        .unwrap_or_else(|| panic!("the details start with the hash:\n{}", screen.text()));
    assert_eq!(
        taken,
        2,
        "the hash wraps onto a second row:\n{}",
        screen.text()
    );
    let mut items = vec![rows[at..at + taken].concat()];
    items.extend(rows[at + taken..].iter().cloned());
    items
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_merge_shows_its_parents_its_names_and_no_committer() {
    let Some(mend) = start_log(120, 40, &[]) else {
        return;
    };
    let repo = mend.repo();
    let id = git(repo, &["rev-parse", "HEAD"]);
    let lines = vec![
        format!("commit {id}"),
        "author mend fixture 2026-01-23 12:00".to_string(),
        format!(
            "parents {} {}",
            short(repo, "HEAD^1"),
            short(repo, "HEAD^2")
        ),
        "main, v1.0".to_string(),
    ];
    assert_eq!(details(&mend, &id), lines, "{}", mend.screen().text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_commit_whose_author_is_not_its_committer_shows_both() {
    let id = id_of(history_path(), "describe the fixture in the readme");
    let Some(mend) = start_log(120, 40, &[&id]) else {
        return;
    };
    let repo = mend.repo();
    let lines = vec![
        format!("commit {id}"),
        "author Ada Author 2026-01-23 07:30".to_string(),
        "committer mend fixture 2026-01-23 08:00".to_string(),
        format!("parent {}", short(repo, &format!("{id}^"))),
    ];
    assert_eq!(details(&mend, &id), lines, "{}", mend.screen().text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_root_commit_has_no_parents_line_and_shows_its_tag() {
    let Some(mend) = start_log(120, 40, &["v0.1"]) else {
        return;
    };
    let id = git(mend.repo(), &["rev-parse", "v0.1"]);
    let lines = vec![
        format!("commit {id}"),
        "author mend fixture 2026-01-01 10:00".to_string(),
        "v0.1".to_string(),
    ];
    assert_eq!(details(&mend, &id), lines, "{}", mend.screen().text());
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let rows = nav.message(&screen);
    assert!(
        !rows.iter().any(|row| row.starts_with("parent")),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_plain_commit_has_no_names_line() {
    let id = id_of(history_path(), "rename the application to main");
    let Some(mend) = start_log(120, 40, &[&id]) else {
        return;
    };
    let repo = mend.repo();
    let lines = vec![
        format!("commit {id}"),
        "author mend fixture 2026-01-23 03:00".to_string(),
        format!("parent {}", short(repo, &format!("{id}^"))),
    ];
    assert_eq!(details(&mend, &id), lines, "{}", mend.screen().text());
}

/// The text of the list's selected row and the message panel's subject agree on the commit.
#[test]
#[ignore = "full e2e suite"]
fn ac3_the_message_panel_follows_the_first_commit_of_the_range() {
    let id = id_of(history_path(), "greet the topic");
    let Some(mend) = start_log(120, 40, &[&id]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    assert_eq!(nav.list(&screen)[0], "greet the topic", "{}", screen.text());
    assert_eq!(nav.message(&screen)[0], "greet the topic");
    assert!(slice(&screen, 39, 0, 120).contains("commit 1/"));
}
