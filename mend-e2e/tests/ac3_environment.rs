//! S071 AC3: the environment of every run (D072, D073).

mod common;

use common::start;
use mend_e2e::Term;

#[test]
#[ignore = "full e2e suite"]
fn ac3_own_folders_for_home_config_state_and_tmp() {
    let mend = start!(Term::iterm2());
    let env = mend.env();
    assert_eq!(env["HOME"], mend.home().to_str().unwrap());
    assert_eq!(env["XDG_CONFIG_HOME"], mend.config_home().to_str().unwrap());
    assert_eq!(env["XDG_STATE_HOME"], mend.state_home().to_str().unwrap());
    assert_eq!(env["TMPDIR"], mend.tmpdir().to_str().unwrap());
    let folders = [
        mend.home(),
        mend.config_home(),
        mend.state_home(),
        mend.tmpdir(),
    ];
    for (i, a) in folders.iter().enumerate() {
        assert!(a.is_dir(), "{a:?} exists");
        for b in &folders[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_folders_are_not_the_users_own() {
    let mend = start!(Term::iterm2());
    let real_home = std::env::var("HOME").unwrap_or_default();
    assert_ne!(mend.env()["HOME"], real_home);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_time_zone_is_utc() {
    let mend = start!(Term::iterm2());
    assert_eq!(mend.env()["TZ"], "UTC");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_clipboard_is_the_terminals() {
    let mend = start!(Term::iterm2());
    let args = mend.args();
    let at = args
        .iter()
        .position(|a| a == "--clipboard")
        .expect("--clipboard given");
    assert_eq!(args[at + 1], "terminal");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_profile_variables_are_set() {
    let mend = start!(Term::iterm2());
    let env = mend.env();
    assert_eq!(env["TERM"], "xterm-256color");
    assert_eq!(env["COLORTERM"], "truecolor");
    assert_eq!(env["TERM_PROGRAM"], "iTerm.app");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_nothing_else_but_path_is_set() {
    let mend = start!(Term::iterm2());
    let allowed = [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "TMPDIR",
        "TZ",
        "PATH",
        "TERM",
        "COLORTERM",
        "TERM_PROGRAM",
        "LC_TERMINAL",
        "NO_COLOR",
    ];
    for name in mend.env().keys() {
        assert!(
            allowed.contains(&name.as_str()),
            "unexpected variable {name}"
        );
    }
    assert_eq!(mend.env().get("PATH"), std::env::var("PATH").ok().as_ref());
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_profile_leaves_the_variables_it_does_not_name_unset() {
    let mend = start!(Term::apple_terminal());
    let env = mend.env();
    assert_eq!(env["TERM_PROGRAM"], "Apple_Terminal");
    assert!(!env.contains_key("COLORTERM"));
    assert!(!env.contains_key("LC_TERMINAL"));
    assert!(!env.contains_key("NO_COLOR"));
}
