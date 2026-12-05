//! S085 AC1, AC2 and the configuration error of AC7: what ends mend before the screen opens
//! (D051, D076). mend runs without a terminal on the `history` fixture, as the start-up checks
//! come before the terminal is asked anything.

mod log_support;

use log_support::{git, history_repo, run_mend};

/// Asserts an error before the screen opens: exit `code`, one `mend: ` line on standard error,
/// nothing on standard output.
fn assert_start_error(args: &[&str], code: i32, words: &[&str]) {
    let run = run_mend(history_repo(), args);
    assert_eq!(run.code, code, "{args:?}: {}", run.stderr);
    assert!(run.stdout.is_empty(), "{args:?} printed {:?}", run.stdout);
    let line = run.stderr.trim_end_matches('\n');
    assert!(line.starts_with("mend: "), "{args:?}: {line:?}");
    assert!(!line.contains('\n'), "{args:?}: one line, got {line:?}");
    for word in words {
        assert!(line.contains(word), "{args:?}: {line:?} names {word:?}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_log_with_each_review_option_is_a_usage_error_naming_both() {
    for (other, names) in [
        (vec!["--staged"], vec!["--staged"]),
        (vec!["--cached"], vec!["--cached", "--staged"]),
        (vec!["--base", "HEAD~1"], vec!["--base"]),
        (vec!["--merge-base"], vec!["--merge-base"]),
        (vec!["--untracked"], vec!["--untracked"]),
        (vec!["--no-index"], vec!["--no-index"]),
    ] {
        let mut args = vec!["--log"];
        args.extend(&other);
        let run = run_mend(history_repo(), &args);
        assert_eq!(run.code, 2, "{args:?}: {}", run.stderr);
        let line = run.stderr.trim_end_matches('\n');
        assert!(
            line.starts_with("mend: ") && !line.contains('\n'),
            "{line:?}"
        );
        assert!(line.contains("--log"), "{args:?}: {line:?} names --log");
        assert!(
            names.iter().any(|name| line.contains(name)),
            "{args:?}: {line:?} names one of {names:?}"
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_help_lists_log() {
    let run = run_mend(history_repo(), &["--help"]);
    assert_eq!(run.code, 0);
    assert!(
        run.stdout.lines().any(|line| line.contains("--log")),
        "help lists --log:\n{}",
        run.stdout
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_range_git_rejects_ends_mend_with_gits_message() {
    // git's own words, as the same walk gives them.
    let said = {
        let out = std::process::Command::new("git")
            .args(["log", "--end-of-options", "nosuch", "--"])
            .current_dir(history_repo())
            .output()
            .expect("run git");
        String::from_utf8_lossy(&out.stderr).trim().to_string()
    };
    assert_eq!(said, "fatal: bad revision 'nosuch'");
    // Exit 1, as D051 gives an unknown revision.
    assert_start_error(&["--log", "nosuch"], 1, &["bad revision 'nosuch'"]);
    assert_start_error(&["--log", "nosuch..HEAD"], 1, &["nosuch..HEAD"]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_walk_with_no_commit_prints_no_commits_and_exits_0() {
    for args in [
        vec!["--log", "HEAD..HEAD"],
        vec!["--log", "--", "no/such/path"],
        vec!["--log", "HEAD", "no/such/path"],
    ] {
        let run = run_mend(history_repo(), &args);
        assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
        assert_eq!(run.stderr, "mend: no commits\n", "{args:?}");
        assert!(run.stdout.is_empty(), "{args:?} printed {:?}", run.stdout);
    }
    // The fixture really has commits that the plain walk finds.
    assert!(!git(history_repo(), &["log", "-1", "--format=%H"]).is_empty());
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_a_navigator_height_outside_20_to_80_is_a_configuration_error_naming_the_line() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("s085-config");
    std::fs::create_dir_all(&dir).expect("a folder");
    for (value, name) in [("19", "low.toml"), ("81", "high.toml"), ("0", "zero.toml")] {
        let file = dir.join(name);
        std::fs::write(&file, format!("mouse = true\nnavigator_height = {value}\n"))
            .expect("a configuration file");
        let path = file.to_string_lossy().into_owned();
        let run = run_mend(history_repo(), &["--config", &path, "--log"]);
        assert_eq!(run.code, 2, "{value}: {}", run.stderr);
        let line = run.stderr.trim_end_matches('\n');
        assert!(line.starts_with("mend: "), "{value}: {line:?}");
        assert!(
            line.contains(&format!("{path}:2:")) && line.contains("navigator_height"),
            "{value}: {line:?} names the file, line 2 and the setting"
        );
    }
}
