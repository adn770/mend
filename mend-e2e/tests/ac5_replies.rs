//! S071 AC5: the fake terminal answers mend's queries as the profile says (D072).

mod common;

use common::{
    background_reply, contains, has_device_attributes, has_kitty_reply, rgb_backgrounds, start,
};
use mend_e2e::{Mend, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_dark_profile_answers_the_background_query_with_its_colour() {
    let mend = start!(Term::iterm2());
    assert_eq!(background_reply(&mend.sent()), Some((0x1e, 0x1e, 0x1e)));
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_light_profile_answers_white() {
    let mend = start!(Term::iterm2_light());
    assert_eq!(background_reply(&mend.sent()), Some((0xff, 0xff, 0xff)));
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_light_and_dark_profiles_make_mend_choose_different_colours() {
    let dark = start!(Term::iterm2());
    let light = start!(Term::iterm2_light());
    let dark_colours = rgb_backgrounds(&dark.screen());
    let light_colours = rgb_backgrounds(&light.screen());
    assert!(!dark_colours.is_empty());
    assert_ne!(dark_colours, light_colours);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_profiles_without_a_background_answer_send_no_answer() {
    for term in [Term::tmux(), Term::basic16(), Term::mono()] {
        let name = term.name().to_string();
        let Some(mend) = Mend::start("modified", term) else {
            continue;
        };
        assert!(
            !contains(&mend.sent(), b"\x1b]11;"),
            "{name}: {:?}",
            mend.sent()
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_mend_starts_when_the_background_query_goes_unanswered() {
    // Scenario: the tmux profile.
    let Some(mend) = Mend::start("modified", Term::tmux()) else {
        return;
    };
    assert!(mend.screen().text().contains("M notes.txt"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_kitty_query_is_answered_only_by_profiles_with_kitty_keys() {
    for term in Term::all() {
        let name = term.name().to_string();
        let kitty = term.kitty_keys();
        let Some(mend) = Mend::start("modified", term) else {
            continue;
        };
        assert_eq!(
            has_kitty_reply(&mend.sent()),
            kitty,
            "{name}: {:?}",
            mend.sent()
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_device_attributes_are_always_answered() {
    for term in Term::all() {
        let name = term.name().to_string();
        let Some(mend) = Mend::start("modified", term) else {
            continue;
        };
        assert!(
            has_device_attributes(&mend.sent()),
            "{name}: {:?}",
            mend.sent()
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_kitty_keys_are_active_with_a_kitty_profile_and_not_without() {
    let with = start!(Term::iterm2());
    assert_eq!(with.screen().modes().kitty_flags, 1);
    let without = start!(Term::apple_terminal());
    assert_eq!(without.screen().modes().kitty_flags, 0);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_ctrl_i_arrives_as_ctrl_i_and_not_as_tab_through_the_kitty_protocol() {
    // Scenario: the iterm2 profile. ctrl+i opens the go-to-line prompt; tab does not.
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+i");
    mend.wait_for_text("line:");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_without_the_kitty_protocol_ctrl_i_is_tab() {
    let mut mend = start!(Term::apple_terminal());
    mend.press("ctrl+i");
    mend.settle();
    assert!(
        !mend.screen().text().contains("line:"),
        "{}",
        mend.screen().text()
    );
}
