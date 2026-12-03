//! S088 tests: filtering the commit list: `filter-files` in the commit list opens a filter that
//! narrows the list to the commits whose subject, author name or full hash contains the text,
//! `esc` and `enter`, the commit keys among the commits shown, reading on while the narrowed list
//! is short, and the list with no match (AC1 to AC4; D059, D076).
//!
//! The harness is S086's ([`Fx`]). The standard history, newest first, is `last`, `tidy`,
//! `third`, `add a` and `initial`, at 120 x 40, where the commit list holds 11 rows. The long
//! history has 561 commits in two pages of 500 and 61: `record 560` down to `record 61` on the
//! first page, `record 60` down to `record 1` and `initial` on the second.
//!
//! The commit list's title is not fixed by the story beyond showing the filter; these tests ask
//! that it holds `/<text>`, as the sidebar's `files /<text>` does.

use crossterm::event::{Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers};
use mend_core::config::KeymapName;
use mend_core::keymap::Focus;

use super::{BOTH, Fx, Keys, Repo, long_fx, split_width};

/// What the commit list shows when no commit matches the filter (S088 AC4).
const NO_MATCH: &str = "no matching commits";

/// What it shows instead while no loaded commit matches but more remain to load (Q304).
const LOADING: &str = "loading\u{2026}";

/// Types `text` into `fx` without the loop's `poll`, so no page read for the filter arrives.
fn typed_unpolled(fx: &mut Fx, text: &str) {
    for c in text.chars() {
        fx.app.handle(Event::Key(CtKeyEvent::new(
            CtKey::Char(c),
            KeyModifiers::NONE,
        )));
    }
}

/// The status line's position, which the hints that follow it leave out.
fn position(fx: &mut Fx) -> String {
    let status = fx.status();
    let end = status.find("change ").map_or(status.len(), |at| at + 7);
    status[..end].to_string()
}

/// The subjects the commit list shows, without its empty rows.
fn subjects(fx: &mut Fx) -> Vec<String> {
    fx.list_rows()
        .into_iter()
        .filter(|row| !row.is_empty())
        .collect()
}

/// The commit list's title row: the top border of the navigator's left panel.
fn list_title(fx: &mut Fx) -> String {
    let nav = fx.nav();
    let (list, _) = split_width(nav.width);
    let buf = fx.buffer();
    Fx::text(&buf, nav.y, nav.x, nav.x + list)
}

/// The sidebar's title row.
fn sidebar_title(fx: &mut Fx) -> String {
    let sidebar = fx.app.layout().sidebar.expect("the sidebar is shown");
    let buf = fx.buffer();
    Fx::text(&buf, sidebar.y, sidebar.x, sidebar.right())
}

/// The standard history in `keymap`, walking, with the commit list focused and the filter open.
fn filtering(keymap: KeymapName) -> Fx {
    let mut fx = Fx::new(keymap, 120, 40).walking();
    fx.focus_commit_list();
    fx.typed("/");
    fx
}

/// A history with authors, newest first: `tidy docs` by the default author, `add lexer` by Ada
/// Lovelace, `fix parser` by Grace Hopper and `initial`; every commit changes `f.txt`, so that
/// the panes show each one.
fn authored() -> Fx {
    let repo = Repo::new();
    for (n, subject, author) in [
        (1, "fix parser", "Grace Hopper <grace@example.org>"),
        (2, "add lexer", "Ada Lovelace <ada@example.org>"),
        (3, "tidy docs", "Test Author <author@example.com>"),
    ] {
        repo.write("f.txt", &format!("base\nchange {n}\n"));
        repo.git(&["add", "f.txt"]);
        repo.git(&["commit", "-q", "-m", subject, "--author", author]);
    }
    let mut fx = Fx::over(repo, KeymapName::Meld, 120, 40).walking();
    fx.focus_commit_list();
    fx.typed("/");
    fx
}

// ---- AC1: opening the filter and narrowing the list ----

#[test]
fn ac1_filter_files_in_the_commit_list_narrows_the_list_as_each_character_is_typed() {
    for keymap in BOTH {
        let mut fx = filtering(keymap);
        assert_eq!(subjects(&mut fx).len(), 5, "{keymap:?}: nothing typed yet");
        // `i` is in no author name (`Test Author`) and no hash, so only subjects match.
        fx.typed("i");
        assert_eq!(
            subjects(&mut fx),
            ["tidy", "third", "initial"],
            "{keymap:?}"
        );
        fx.typed("n");
        assert_eq!(subjects(&mut fx), ["initial"], "{keymap:?}");
    }
}

#[test]
fn ac1_the_filter_takes_every_key_while_it_is_open() {
    // `l` and `a` are the vim keymap's commit and navigator keys outside the filter.
    for keymap in BOTH {
        let mut fx = filtering(keymap);
        fx.typed("last");
        assert_eq!(subjects(&mut fx), ["last"], "{keymap:?}");
        assert_eq!(fx.app.focus(), Focus::CommitList, "{keymap:?}");
    }
}

#[test]
fn ac1_the_selection_moves_to_the_first_commit_shown_and_the_panes_follow() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40).walking();
    fx.select(3);
    fx.typed("/ti");
    assert_eq!(fx.commit_counter(), "commit 1/2");
    // The first commit shown is `tidy`, the second of the history.
    fx.advance(100);
    fx.wait_panes(1);
}

#[test]
fn ac1_the_commit_lists_title_shows_the_filter() {
    let mut fx = filtering(KeymapName::Meld);
    assert!(
        !list_title(&mut fx).contains('/'),
        "{}",
        list_title(&mut fx)
    );
    fx.typed("ti");
    assert!(
        list_title(&mut fx).contains("/ti"),
        "{}",
        list_title(&mut fx)
    );
}

#[test]
fn ac1_the_filter_is_the_commit_lists_not_the_sidebars() {
    let mut fx = filtering(KeymapName::Meld);
    fx.typed("ti");
    assert!(
        list_title(&mut fx).contains("/ti"),
        "{}",
        list_title(&mut fx)
    );
    assert!(
        !sidebar_title(&mut fx).contains("/ti"),
        "{}",
        sidebar_title(&mut fx)
    );
    assert_eq!(fx.app.focus(), Focus::CommitList);
}

#[test]
fn ac1_the_text_matches_the_subject_whatever_its_case() {
    let mut fx = filtering(KeymapName::Meld);
    fx.typed("THIRD");
    assert_eq!(subjects(&mut fx), ["third"]);
}

#[test]
fn ac1_the_text_matches_the_author_name_whatever_its_case() {
    let mut fx = authored();
    fx.typed("LOVEL");
    assert_eq!(subjects(&mut fx), ["add lexer"]);
    fx.typed("ace");
    assert_eq!(subjects(&mut fx), ["add lexer"]);
}

#[test]
fn ac1_the_author_email_is_not_searched() {
    let mut fx = authored();
    fx.typed("grace@");
    assert_eq!(subjects(&mut fx), [NO_MATCH]);
}

#[test]
fn ac1_the_text_matches_the_full_hash_whatever_its_case() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40).walking();
    // Characters from the middle of `tidy`'s hash, which no short id shows.
    let hash = fx.repo.git(&["rev-parse", "HEAD~1"]).trim().to_string();
    let part = hash[20..30].to_uppercase();
    fx.focus_commit_list();
    fx.typed("/");
    fx.typed(&part);
    assert_eq!(subjects(&mut fx), ["tidy"]);
    assert_eq!(fx.commit_counter(), "commit 1/1");
}

#[test]
fn ac1_the_message_body_is_not_searched() {
    let mut fx = filtering(KeymapName::Meld);
    fx.typed("body of");
    assert_eq!(subjects(&mut fx), [NO_MATCH]);
}

// ---- AC2: esc and enter ----

#[test]
fn ac2_esc_clears_the_filter_and_shows_the_whole_list() {
    for keymap in BOTH {
        let mut fx = filtering(keymap);
        fx.typed("ti");
        fx.keys("esc");
        assert_eq!(
            subjects(&mut fx),
            ["last", "tidy", "third", "add a", "initial"],
            "{keymap:?}"
        );
        // The selected commit, `tidy`, is kept.
        assert_eq!(fx.commit_counter(), "commit 2/5", "{keymap:?}");
        assert!(!list_title(&mut fx).contains('/'), "{keymap:?}");
        assert_eq!(fx.app.focus(), Focus::CommitList, "{keymap:?}");
    }
}

#[test]
fn ac2_esc_keeps_the_commit_selected_in_the_narrowed_list() {
    let mut fx = filtering(KeymapName::Meld);
    fx.typed("ti");
    fx.keys("enter");
    fx.keys("down");
    assert_eq!(fx.commit_counter(), "commit 2/2");
    fx.typed("/");
    fx.keys("esc");
    // `initial` is the last of the whole list.
    assert_eq!(fx.commit_counter(), "commit 5/5");
    assert_eq!(subjects(&mut fx).len(), 5);
}

#[test]
fn ac2_enter_closes_the_filter_keeping_the_narrowed_list_and_the_selection() {
    for keymap in BOTH {
        let mut fx = filtering(keymap);
        fx.typed("ti");
        fx.keys("enter");
        assert_eq!(subjects(&mut fx), ["tidy", "initial"], "{keymap:?}");
        assert_eq!(fx.commit_counter(), "commit 1/2", "{keymap:?}");
        assert!(list_title(&mut fx).contains("/ti"), "{keymap:?}");
        assert_eq!(fx.app.focus(), Focus::CommitList, "{keymap:?}");
        // The input is closed: the keys are the commit list's again, so `down` moves.
        fx.keys("down");
        assert_eq!(fx.commit_counter(), "commit 2/2", "{keymap:?}");
        assert_eq!(subjects(&mut fx), ["tidy", "initial"], "{keymap:?}");
    }
}

#[test]
fn ac2_next_commit_and_previous_commit_move_only_among_the_commits_shown() {
    for keymap in BOTH {
        let mut fx = filtering(keymap);
        let keys = Keys::of(keymap);
        fx.typed("ti");
        fx.keys("enter");
        // `tidy` is the second commit of the history, `initial` the fifth.
        fx.keys(keys.next_commit);
        assert_eq!(fx.commit_counter(), "commit 2/2", "{keymap:?}");
        fx.wait_panes(4);
        fx.keys(keys.next_commit);
        assert!(
            fx.status().contains("last commit"),
            "{keymap:?}: {}",
            fx.status()
        );
        assert_eq!(fx.commit_counter(), "commit 2/2", "{keymap:?}");
        fx.keys(keys.previous_commit);
        assert_eq!(fx.commit_counter(), "commit 1/2", "{keymap:?}");
        fx.wait_panes(1);
        fx.keys(keys.previous_commit);
        assert!(
            fx.status().contains("first commit"),
            "{keymap:?}: {}",
            fx.status()
        );
    }
}

#[test]
fn ac2_with_no_commit_shown_next_commit_and_previous_commit_say_so() {
    for keymap in BOTH {
        let mut fx = filtering(keymap);
        let keys = Keys::of(keymap);
        fx.typed("zzz");
        fx.keys("enter");
        fx.keys(keys.next_commit);
        assert!(
            fx.status().contains("last commit"),
            "{keymap:?}: {}",
            fx.status()
        );
        fx.keys(keys.previous_commit);
        assert!(
            fx.status().contains("first commit"),
            "{keymap:?}: {}",
            fx.status()
        );
    }
}

#[test]
fn ac2_next_commit_after_esc_moves_among_the_whole_list() {
    let mut fx = filtering(KeymapName::Meld);
    fx.typed("ti");
    fx.keys("esc");
    fx.keys("ctrl+shift+down");
    assert_eq!(fx.commit_counter(), "commit 3/5");
}

// ---- AC3: reading further pages ----

#[test]
fn ac3_a_match_past_the_first_page_is_read_for_and_selected() {
    let mut fx = long_fx(KeymapName::Meld);
    fx.focus_commit_list();
    fx.typed("/initial");
    fx.wait("the next page", |fx| fx.commit_counter() == "commit 1/1");
    assert_eq!(subjects(&mut fx), ["initial"]);
    // The walk is read to its end: no `+`.
    assert!(!fx.status().contains("1/1+"), "{}", fx.status());
    // The panes follow the selection once it has rested.
    fx.advance(100);
    fx.wait_panes(560);
}

#[test]
fn ac3_pages_are_read_until_the_panel_is_full_or_the_walk_ends() {
    // Nine commits, `record 61` to `record 69`, are on the first page; `record 6` and
    // `record 60` are on the second: eleven commits fill the panel, and the walk ends.
    let mut fx = long_fx(KeymapName::Meld);
    fx.focus_commit_list();
    fx.typed("/record 6");
    fx.wait("the next page", |fx| fx.commit_counter() == "commit 1/11");
    assert_eq!(subjects(&mut fx).len(), 11);
}

#[test]
fn ac3_the_screen_takes_keys_and_draws_while_a_page_is_read_for_the_filter() {
    // The keys are handled without the loop's `poll`, so no page read for the filter can arrive
    // in between: each key returns, and the screen draws, with the page still on its way.
    let mut fx = long_fx(KeymapName::Meld);
    fx.focus_commit_list();
    for c in "/record 6".chars() {
        fx.app.handle(Event::Key(CtKeyEvent::new(
            CtKey::Char(c),
            KeyModifiers::NONE,
        )));
    }
    // `record 61` to `record 69`, the first page's nine matches, leave the panel short.
    assert_eq!(subjects(&mut fx).len(), 9);
    assert_eq!(fx.commit_counter(), "commit 1/9+");
    assert!(list_title(&mut fx).contains("/record 6"));
    fx.app.handle(Event::Key(CtKeyEvent::new(
        CtKey::Backspace,
        KeyModifiers::NONE,
    )));
    assert!(list_title(&mut fx).contains("/record "));
    assert_eq!(
        subjects(&mut fx).len(),
        11,
        "the first page fills the panel"
    );
    // The page read meanwhile arrives at the loop's next polls.
    fx.typed("6");
    fx.wait("the next page", |fx| fx.commit_counter() == "commit 1/11");
}

#[test]
fn ac3_a_full_panel_reads_no_further_page_and_the_counter_has_a_plus() {
    // `record 500` to `record 560` are 61 commits on the first page: the 11-row panel is full.
    let mut fx = long_fx(KeymapName::Meld);
    fx.focus_commit_list();
    fx.typed("/record 5");
    fx.quiet();
    assert_eq!(fx.commit_counter(), "commit 1/61+");
    fx.keys("down");
    fx.keys("down");
    assert_eq!(fx.commit_counter(), "commit 3/61+");
}

#[test]
fn ac3_the_counter_counts_the_narrowed_list() {
    let mut fx = filtering(KeymapName::Meld);
    // `i` is in no author name (`Test Author`) and no hash: `tidy`, `third` and `initial`.
    fx.typed("i");
    assert_eq!(fx.commit_counter(), "commit 1/3");
    fx.keys("enter");
    fx.keys("end");
    assert_eq!(fx.commit_counter(), "commit 3/3");
}

// ---- AC4: no commit matches ----

#[test]
fn ac4_no_match_shows_no_matching_commits_and_the_panes_keep_the_commit() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40).walking();
    fx.select(2);
    fx.typed("/zzz");
    assert_eq!(subjects(&mut fx), [NO_MATCH]);
    fx.advance(100);
    fx.quiet();
    assert!(fx.panes_show(2), "{}", fx.right_title());
    // The filter is cleared by `esc`, and the commit the panes show is still selected.
    fx.keys("esc");
    assert_eq!(fx.commit_counter(), "commit 3/5");
    assert_eq!(subjects(&mut fx).len(), 5);
}

#[test]
fn ac4_a_kept_filter_with_no_match_shows_the_same() {
    let mut fx = filtering(KeymapName::Meld);
    fx.typed("zzz");
    fx.keys("enter");
    assert_eq!(subjects(&mut fx), [NO_MATCH]);
    fx.quiet();
    assert!(fx.panes_show(0), "{}", fx.right_title());
}

#[test]
fn ac4_no_match_in_a_long_walk_is_shown_once_every_page_is_read() {
    let mut fx = long_fx(KeymapName::Meld);
    fx.focus_commit_list();
    fx.typed("/zzz");
    fx.wait("the list without a match", |fx| subjects(fx) == [NO_MATCH]);
    fx.quiet();
    assert_eq!(subjects(&mut fx), [NO_MATCH]);
    assert!(fx.panes_show(0), "{}", fx.right_title());
}

#[test]
fn ac4_no_match_while_pages_remain_shows_loading() {
    for keymap in BOTH {
        let mut fx = long_fx(keymap);
        fx.focus_commit_list();
        // No page is read in between: no loaded commit matches yet.
        typed_unpolled(&mut fx, "/zzz");
        assert_eq!(subjects(&mut fx), [LOADING], "{keymap:?}");
        fx.wait("the list without a match", |fx| subjects(fx) == [NO_MATCH]);
    }
}

#[test]
fn ac4_no_match_once_the_walk_is_read_shows_no_matching_commits() {
    for keymap in BOTH {
        // The standard history is one page: the walk is read to its end.
        let mut fx = filtering(keymap);
        fx.typed("zzz");
        assert_eq!(subjects(&mut fx), [NO_MATCH], "{keymap:?}");
        fx.keys("enter");
        assert_eq!(subjects(&mut fx), [NO_MATCH], "{keymap:?}");
    }
}

#[test]
fn ac4_no_match_leaves_the_commit_counter_out_of_the_status_line() {
    for keymap in BOTH {
        let mut fx = filtering(keymap);
        fx.typed("zzz");
        let status = position(&mut fx);
        assert!(!status.contains("commit "), "{keymap:?}: {status}");
        assert!(status.contains("file "), "{keymap:?}: {status}");
        assert!(status.contains("change "), "{keymap:?}: {status}");
    }
}

#[test]
fn ac4_no_match_in_a_long_walk_leaves_the_commit_counter_out_while_pages_remain_and_after() {
    for keymap in BOTH {
        let mut fx = long_fx(keymap);
        fx.focus_commit_list();
        typed_unpolled(&mut fx, "/zzz");
        let status = position(&mut fx);
        assert!(!status.contains("commit "), "{keymap:?}: {status}");
        fx.wait("the list without a match", |fx| subjects(fx) == [NO_MATCH]);
        let status = position(&mut fx);
        assert!(!status.contains("commit "), "{keymap:?}: {status}");
        assert!(status.contains("file "), "{keymap:?}: {status}");
    }
}
