//! S071 AC4: the eight terminal profiles of D072 and the skip of a missing terminfo entry.

mod common;

use common::start;
use mend_e2e::{Mend, Term};

/// One row of D072's table, with the `LC_TERMINAL` of D075: name, TERM, COLORTERM, TERM_PROGRAM,
/// LC_TERMINAL, NO_COLOR, background answer, kitty keys.
type Row = (
    &'static str,
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<(u8, u8, u8)>,
    bool,
);

const DARK: Option<(u8, u8, u8)> = Some((0x1e, 0x1e, 0x1e));
const LIGHT: Option<(u8, u8, u8)> = Some((0xff, 0xff, 0xff));

fn table() -> Vec<(Row, Term)> {
    vec![
        (
            (
                "iterm2",
                "xterm-256color",
                Some("truecolor"),
                Some("iTerm.app"),
                Some("iTerm2"),
                None,
                DARK,
                true,
            ),
            Term::iterm2(),
        ),
        (
            (
                "iterm2_light",
                "xterm-256color",
                Some("truecolor"),
                Some("iTerm.app"),
                Some("iTerm2"),
                None,
                LIGHT,
                true,
            ),
            Term::iterm2_light(),
        ),
        (
            (
                "apple_terminal",
                "xterm-256color",
                None,
                Some("Apple_Terminal"),
                None,
                None,
                DARK,
                false,
            ),
            Term::apple_terminal(),
        ),
        (
            (
                "ssh_linux",
                "xterm-256color",
                Some("truecolor"),
                None,
                Some("iTerm2"),
                None,
                DARK,
                true,
            ),
            Term::ssh_linux(),
        ),
        (
            (
                "tmux",
                "tmux-256color",
                Some("truecolor"),
                None,
                None,
                None,
                None,
                false,
            ),
            Term::tmux(),
        ),
        (
            (
                "kitty",
                "xterm-kitty",
                Some("truecolor"),
                None,
                None,
                None,
                DARK,
                true,
            ),
            Term::kitty(),
        ),
        (
            ("basic16", "xterm", None, None, None, None, None, false),
            Term::basic16(),
        ),
        (
            (
                "mono",
                "xterm-256color",
                None,
                None,
                None,
                Some("1"),
                None,
                false,
            ),
            Term::mono(),
        ),
    ]
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_there_are_eight_profiles_in_the_order_of_the_table() {
    let names: Vec<String> = Term::all().iter().map(|t| t.name().to_string()).collect();
    assert_eq!(
        names,
        [
            "iterm2",
            "iterm2_light",
            "apple_terminal",
            "ssh_linux",
            "tmux",
            "kitty",
            "basic16",
            "mono"
        ]
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_each_profile_has_the_environment_of_the_table() {
    for ((name, term_var, colorterm, program, lc, no_color, _, _), term) in table() {
        assert_eq!(term.name(), name);
        assert_eq!(term.var("TERM").as_deref(), Some(term_var), "{name} TERM");
        assert_eq!(
            term.var("COLORTERM").as_deref(),
            colorterm,
            "{name} COLORTERM"
        );
        assert_eq!(
            term.var("TERM_PROGRAM").as_deref(),
            program,
            "{name} TERM_PROGRAM"
        );
        assert_eq!(term.var("LC_TERMINAL").as_deref(), lc, "{name} LC_TERMINAL");
        assert_eq!(term.var("NO_COLOR").as_deref(), no_color, "{name} NO_COLOR");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_each_profile_has_the_background_answer_of_the_table() {
    for ((name, _, _, _, _, _, background, _), term) in table() {
        assert_eq!(term.background_answer(), background, "{name}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_dark_profiles_answer_1e1e1e() {
    for term in [
        Term::iterm2(),
        Term::apple_terminal(),
        Term::ssh_linux(),
        Term::kitty(),
    ] {
        assert_eq!(
            term.background_answer(),
            Some((0x1e, 0x1e, 0x1e)),
            "{}",
            term.name()
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_each_profile_has_the_kitty_support_of_the_table() {
    for ((name, _, _, _, _, _, _, kitty), term) in table() {
        assert_eq!(term.kitty_keys(), kitty, "{name}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_every_profile_starts_at_120_by_40() {
    for term in Term::all() {
        assert_eq!(term.dimensions(), (120, 40), "{}", term.name());
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_terminfo_entry_is_the_one_the_term_variable_names() {
    for term in Term::all() {
        assert_eq!(
            Some(term.terminfo_entry()),
            term.var("TERM"),
            "{}",
            term.name()
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_missing_terminfo_entry_skips_with_a_message_naming_profile_and_entry() {
    let term = Term::iterm2().with_terminfo_entry("mend-e2e-no-such-entry");
    let reason = term
        .skip_reason()
        .expect("an entry no machine has skips the test");
    assert!(reason.contains("iterm2"), "{reason}");
    assert!(reason.contains("mend-e2e-no-such-entry"), "{reason}");
    assert!(Mend::start("modified", term).is_none());
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_an_entry_the_machine_has_does_not_skip() {
    // `xterm` ships with every terminfo database mend can run on.
    let term = Term::basic16();
    assert_eq!(term.skip_reason(), None);
    assert!(Mend::start("modified", term).is_some());
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_profile_starts_exactly_when_it_is_not_skipped() {
    for term in Term::all() {
        let skipped = term.skip_reason().is_some();
        let name = term.name().to_string();
        let started = start_opt(term);
        assert_eq!(started, !skipped, "{name}");
    }
}

fn start_opt(term: Term) -> bool {
    Mend::start("modified", term).is_some()
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_started_profile_gives_mend_its_variables() {
    let mend = start!(Term::basic16());
    assert_eq!(mend.env()["TERM"], "xterm");
    assert!(!mend.env().contains_key("COLORTERM"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_skip_message_shows_even_when_the_test_output_is_captured() {
    // Runs the skipping test above alone, in a process of its own, with libtest's capture on.
    let exe = std::env::current_exe().unwrap();
    let output = std::process::Command::new(exe)
        .args([
            "--exact",
            "--include-ignored",
            "ac4_a_missing_terminfo_entry_skips_with_a_message_naming_profile_and_entry",
            "--test-threads=1",
        ])
        .env_remove("RUST_TEST_NOCAPTURE")
        .output()
        .unwrap();
    assert!(output.status.success());
    let shown = String::from_utf8_lossy(&output.stderr);
    assert!(
        shown.contains("the profile iterm2 needs the terminfo entry mend-e2e-no-such-entry"),
        "{shown}"
    );
}
