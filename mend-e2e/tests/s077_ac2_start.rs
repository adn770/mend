//! S077 AC2: mend starts through a real tmux under any profile (D074).

mod common;

use std::path::Path;

use common::{alive, client_size, start, tmux, tmux_server, tmux_term};
use mend_e2e::Term;

#[test]
#[ignore = "full e2e suite"]
fn ac2_mend_runs_inside_tmux_and_its_first_screen_is_drawn() {
    let mend = start!(tmux_term());
    let text = mend.screen().text();
    assert!(text.contains("M notes.txt"), "{text}");
    assert!(text.contains("file 1/2"), "{text}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_tmux_runs_on_a_socket_inside_the_tests_folders() {
    let mend = start!(tmux_term());
    let socket = mend.tmux_socket().expect("a socket");
    let root = mend.home().parent().expect("the run's folder");
    assert!(socket.starts_with(root), "{socket:?} is not under {root:?}");
    assert!(socket.exists(), "{socket:?} exists");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_plain_profile_has_no_tmux() {
    let mend = start!(Term::iterm2());
    assert!(mend.tmux_socket().is_none());
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_tmux_reads_the_readme_conf_and_no_other_file() {
    let mend = start!(tmux_term());
    let conf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmux/readme.conf");
    let files = tmux(&mend, &["display-message", "-p", "#{config_files}"]);
    let files: Vec<&str> = files.split(',').collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(
        Path::new(files[0]).canonicalize().unwrap(),
        conf.canonicalize().unwrap()
    );
    assert_eq!(tmux(&mend, &["show-options", "-gv", "focus-events"]), "on");
    assert_eq!(tmux(&mend, &["show-options", "-gv", "set-clipboard"]), "on");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_session_is_the_profiles_size() {
    let mend = start!(tmux_term());
    assert_eq!(mend.screen().size(), (120, 40));
    assert_eq!(client_size(&mend), "120x40");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_profile_of_another_size_gives_a_session_of_that_size() {
    let mend = start!(Term::iterm2().size(100, 30).through_tmux());
    assert_eq!(mend.screen().size(), (100, 30));
    assert_eq!(client_size(&mend), "100x30");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_tmux_works_under_another_profile_too() {
    let mend = start!(Term::apple_terminal().through_tmux());
    assert!(mend.screen().text().contains("file 1/2"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_mend_runs_in_the_fixtures_repository() {
    let mend = start!(tmux_term());
    let path = tmux(&mend, &["display-message", "-p", "#{pane_current_path}"]);
    assert_eq!(
        Path::new(&path).canonicalize().unwrap(),
        mend.repo().canonicalize().unwrap()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_ending_the_test_ends_the_tmux_server() {
    let mend = start!(tmux_term());
    let pid = tmux_server(&mend);
    assert!(alive(pid), "the server {pid} runs while the test does");
    drop(mend);
    assert!(!alive(pid), "the server {pid} is gone when the test ends");
}
