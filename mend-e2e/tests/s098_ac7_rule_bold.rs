//! S098 AC7 on screen: the rule above the commit details and the bold keys, with the details
//! shown and after `toggle-details` hides them (D076, owner Q344, Q345).
//!
//! `mend --log` on the `history` fixture at 120 x 40, meld keymap. The navigator takes rows 26 to
//! 38 and its message panel's inside the rows 27 to 37 (11 rows, 43 columns). The first commit,
//! the merge of `topic`, has five details rows (the hash wraps onto a second row): the message
//! `Merge branch 'topic'` on row 27 over four blank rows, the rule on row 32, then `commit` (two
//! rows), `author`, `parents` and `main, v1.0` on rows 33 to 37. The rule is `─` across the 43
//! columns in the style of the panel's border; `commit`, `author` and `parents` are bold, the
//! hash, the name, the date and the short hashes plain, the names line plain, the hash's second
//! row plain. After `i` there is no rule and no details: the message and blank rows only.
//!
//! The snapshots to read before accepting: `shown` is the first screen of S085 with the rule row
//! `───...` in the message panel above `commit bbbe52e...`; `hidden` has no rule row and the
//! message panel blank under its message; both with their style letters showing the key cells
//! (`commit`, `author`, `parents`) in one style of their own (bold) apart from the borders.

mod common;
mod log_support;

use common::start_with;
use log_support::{Navigator, cell, focused_are, sidebar_width};
use mend_e2e::{Attrs, Color, Options, Screen, Term, snapshot};

/// The screen row of the first message panel row whose text starts with `start`.
fn row_starting(screen: &Screen, nav: &Navigator, start: &str) -> u16 {
    let rows = nav.message(screen);
    let index = rows
        .iter()
        .position(|row| row.starts_with(start))
        .unwrap_or_else(|| {
            panic!(
                "no row starts with {start:?} in {rows:?}\n{}",
                screen.text()
            )
        });
    nav.top + 1 + u16::try_from(index).unwrap_or(0)
}

/// The columns of `row` inside the message panel that are bold.
fn bold_columns(screen: &Screen, nav: &Navigator, row: u16) -> Vec<u16> {
    (0..nav.right - nav.middle - 2)
        .filter(|col| cell(screen, nav.middle + 1 + col, row).attrs.bold)
        .collect()
}

fn is_rule(screen: &Screen, nav: &Navigator, row: u16) -> bool {
    (nav.middle + 1..nav.right - 1).all(|col| cell(screen, col, row).ch == '─')
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_rule_and_the_bold_keys_with_the_details_shown() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let commit = row_starting(&screen, &nav, "commit ");
    let rule = commit - 1;
    assert_eq!(rule, 32, "{}", screen.text());
    assert!(is_rule(&screen, &nav, rule), "{}", screen.text());
    // The rule has the style of the border: the `─` of the panel's top border.
    let border = cell(&screen, nav.middle + 1, nav.top);
    // Unfocused, the border is the plain style: the terminal's colours and no attribute.
    assert_eq!(
        (border.fg, border.bg, border.attrs),
        (Color::Default, Color::Default, Attrs::default())
    );
    for col in nav.middle + 1..nav.right - 1 {
        let c = cell(&screen, col, rule);
        assert_eq!((c.fg, c.bg, c.attrs), (border.fg, border.bg, border.attrs));
    }
    // Only the keys are bold: `commit`, `author`, `parents`; the hash's second row is plain.
    let columns = |len: u16| (0..len).collect::<Vec<u16>>();
    assert_eq!(bold_columns(&screen, &nav, commit), columns(6));
    assert!(bold_columns(&screen, &nav, commit + 1).is_empty());
    let author = row_starting(&screen, &nav, "author ");
    assert_eq!(bold_columns(&screen, &nav, author), columns(6));
    let parents = row_starting(&screen, &nav, "parents ");
    assert_eq!(bold_columns(&screen, &nav, parents), columns(7));
    let names = row_starting(&screen, &nav, "main, v1.0");
    assert!(bold_columns(&screen, &nav, names).is_empty());
    assert!(bold_columns(&screen, &nav, nav.top + 1).is_empty());
    assert_eq!(nav.message(&screen)[0], "Merge branch 'topic'");
    snapshot!(mend, "shown");
    mend.press("ctrl+o ctrl+o ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["message"]));
    let screen = mend.screen();
    let focused = cell(&screen, nav.middle + 1, nav.top);
    assert_ne!(focused.fg, border.fg, "the focused border differs");
    for col in nav.middle + 1..nav.right - 1 {
        let c = cell(&screen, col, rule);
        assert_eq!(
            (c.fg, c.bg, c.attrs),
            (focused.fg, focused.bg, focused.attrs)
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_no_rule_and_no_bold_keys_with_the_details_hidden() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    mend.press("ctrl+o ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["list"]));
    mend.press("i");
    mend.wait_for_gone("author ");
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    for row in nav.top + 1..nav.top + nav.height - 1 {
        assert!(!is_rule(&screen, &nav, row), "row {row}\n{}", screen.text());
        assert!(bold_columns(&screen, &nav, row).is_empty(), "row {row}");
    }
    snapshot!(mend, "hidden");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_with_colour_off_the_keys_are_bold_and_the_rule_is_drawn() {
    let mend = start_with!(
        "history",
        Term::mono().size(120, 40),
        Options::new().arg("--log")
    );
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let commit = row_starting(&screen, &nav, "commit ");
    assert!(is_rule(&screen, &nav, commit - 1), "{}", screen.text());
    let columns = |len: u16| (0..len).collect::<Vec<u16>>();
    assert_eq!(bold_columns(&screen, &nav, commit), columns(6));
    let author = row_starting(&screen, &nav, "author ");
    assert_eq!(bold_columns(&screen, &nav, author), columns(6));
    let rule = cell(&screen, nav.middle + 1, commit - 1);
    assert_eq!(rule.fg, Color::Default);
}
