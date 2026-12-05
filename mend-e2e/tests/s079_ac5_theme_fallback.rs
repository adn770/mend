//! S079 AC5: with the background query unanswered, `theme` decides, then `COLORFGBG`, then dark
//! (S061 AC11 item 11.6; D030, D053, D060, D074).
//!
//! The `tmux` profile answers no background query. The `modified` fixture at 120 x 40: changed
//! line 5 is on rows 5 of both panes (left text from column 34), and the background of a
//! changed line is the set's `changed` colour, `0x1f2f4a` in the dark set and `0xdde8fb` in the
//! light set (D030, D053), as `s078_ac5_colours` has them. `theme` names a syntax theme that
//! brings its own diff set: `Monokai Extended Light` is light, `Monokai Extended` is dark.

mod common;

use common::{DARK_CHANGED, LIGHT_CHANGED, contains, rgb};
use mend_e2e::{Color, Mend, Options, Term, snapshot};

/// The background of changed line 5 in the left pane.
fn changed_line(mend: &Mend) -> Color {
    mend.screen().cell(34, 5).expect("a cell").bg
}

/// Starts mend with the unanswered `tmux` profile, `COLORFGBG` set when `colorfgbg` is, and the
/// configuration `config`, or gives `None` when the machine cannot run the profile.
fn start_unanswered(colorfgbg: Option<&str>, config: &str) -> Option<Mend> {
    let term = match colorfgbg {
        Some(value) => Term::tmux().with_var("COLORFGBG", value),
        None => Term::tmux(),
    };
    assert_eq!(term.background_answer(), None, "the query goes unanswered");
    let mend = Mend::start_with("modified", term, Options::new().config(config))?;
    assert!(
        !contains(&mend.sent(), b"\x1b]11;"),
        "no background answer was sent"
    );
    Some(mend)
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_11_6_theme_decides_first() {
    // A light theme beats a dark `COLORFGBG` ...
    let Some(mend) = start_unanswered(Some("15;0"), "theme = \"Monokai Extended Light\"\n") else {
        return;
    };
    assert_eq!(changed_line(&mend), rgb(LIGHT_CHANGED));
    snapshot!(mend, "theme_light");
    // ... and a dark theme beats a light one.
    let Some(mend) = start_unanswered(Some("0;15"), "theme = \"Monokai Extended\"\n") else {
        return;
    };
    assert_eq!(changed_line(&mend), rgb(DARK_CHANGED));
    snapshot!(mend, "theme_dark");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_11_6_without_theme_colorfgbg_decides() {
    // `COLORFGBG` is foreground;background: the last field names the background.
    let Some(mend) = start_unanswered(Some("0;15"), "") else {
        return;
    };
    assert_eq!(
        changed_line(&mend),
        rgb(LIGHT_CHANGED),
        "a light background"
    );
    snapshot!(mend, "colorfgbg_light");
    let Some(mend) = start_unanswered(Some("15;0"), "") else {
        return;
    };
    assert_eq!(changed_line(&mend), rgb(DARK_CHANGED), "a dark background");
    snapshot!(mend, "colorfgbg_dark");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_11_6_without_either_the_background_is_dark() {
    let Some(mend) = start_unanswered(None, "") else {
        return;
    };
    assert_eq!(changed_line(&mend), rgb(DARK_CHANGED));
    snapshot!(mend, "dark");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_11_6_mend_is_usable_throughout() {
    let Some(mut mend) = start_unanswered(Some("0;15"), "") else {
        return;
    };
    mend.press("alt+down");
    mend.wait_for_text("change 2/3");
}
