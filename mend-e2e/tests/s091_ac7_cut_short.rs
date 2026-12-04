//! S091 AC7: a walk cut short by a failed page, end to end (D034, D076).
//!
//! `mend --log` on the `history` fixture (531 commits, the first page 500) in `iterm2` at 120 x 40,
//! meld keymap, with a `git` first on `PATH` whose walk (`git log -z`) goes silent after the first
//! page. mend's git timeout is its default 10 seconds (the binary has no way to shorten it), so
//! the test waits up to 30. The screen to expect after `end` in the commit list and the timeout:
//! the commit list ending with the first page's last commit and, on the row below it,
//! `commits not loaded: refresh to retry`; the status line `commit 500/500! . file ... . change
//! ...`. After the git works again and `ctrl+r`, the row and `!` are gone and the walk reads on
//! to `commit 500/531`.

mod common;
mod log_support;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use common::start_with;
use log_support::{Navigator, sidebar_width, status_line};
use mend_e2e::{Options, Term};

const CUT: &str = "commits not loaded: refresh to retry";

/// Puts a `git` first on `PATH` that runs the real git, except that while the file `stall` is in
/// the returned folder the walk's `git log -z` writes its first 501 commits and then keeps its
/// output open without a word. Gives the folder.
fn wrap_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    let real = std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|git| git.is_file())
        .expect("git on PATH");
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("s091-wrap");
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).expect("create bin");
    let script = format!(
        r#"#!/bin/sh
d="{dir}"
case " $* " in
  *" log "*" -z "*)
    if [ -e "$d/stall" ]; then
      count=$#; i=0; done=
      while [ $i -lt $count ]; do
        a="$1"; shift
        set -- "$@" "$a"
        if [ "$a" = log ] && [ -z "$done" ]; then set -- "$@" -n 501; done=1; fi
        i=$((i + 1))
      done
      "{real}" "$@"
      exec /bin/sleep 60
    fi
    ;;
esac
exec "{real}" "$@"
"#,
        dir = dir.display(),
        real = real.display()
    );
    let git = bin.join("git");
    std::fs::write(&git, script).expect("write wrapper");
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let mut paths = vec![bin];
    paths.extend(std::env::split_paths(&path));
    // SAFETY: this file holds one test, which sets the variable before any thread of its own.
    unsafe { std::env::set_var("PATH", std::env::join_paths(paths).expect("join PATH")) };
    dir
}

#[test]
fn ac7_a_git_that_goes_silent_on_the_second_page_marks_the_walk_and_refresh_loads_on() {
    let dir = wrap_git();
    std::fs::write(dir.join("stall"), "").expect("switch the stall on");
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    mend.set_timeout(Duration::from_secs(30));
    mend.press("ctrl+o ctrl+o");
    mend.wait_for(|screen| status_line(screen).contains("commit 1/500+"));
    mend.press("end");
    mend.wait_for(|screen| screen.text().contains(CUT));
    let screen = mend.screen();
    assert!(
        status_line(&screen).contains("commit 500/500!"),
        "{}",
        screen.text()
    );
    // The row ends the commit list, below the last commit.
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let rows = nav.list(&screen);
    assert_eq!(rows.last().map(String::as_str), Some(CUT), "{rows:#?}");
    assert!(!rows[rows.len() - 2].is_empty(), "{rows:#?}");
    // The history stays as it was: more keys do not start a page, and the selection stops.
    mend.press("end down");
    mend.settle();
    assert!(status_line(&mend.screen()).contains("commit 500/500!"));

    // With git working again, `refresh` reads the walk anew and on.
    std::fs::remove_file(dir.join("stall")).expect("switch the stall off");
    mend.press("ctrl+r");
    mend.wait_for(|screen| status_line(screen).contains("commit 500/531"));
    let screen = mend.screen();
    assert!(!screen.text().contains(CUT), "{}", screen.text());
    assert!(!status_line(&screen).contains('!'), "{}", screen.text());
}
