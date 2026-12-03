//! S085 tests: `--log`, its range and paths, and what it cannot be combined with (D051, D076).

use std::path::PathBuf;

use mend_core::config::KeymapName;

use super::*;

fn history(args: &[&str]) -> (Option<String>, Vec<PathBuf>) {
    match parse(args.iter().copied()) {
        Ok(Parsed::Run(Options {
            mode: Mode::History { range, paths },
            ..
        })) => (range, paths),
        other => panic!("{args:?} should start history mode, got {other:?}"),
    }
}

fn paths(list: &[&str]) -> Vec<PathBuf> {
    list.iter().map(PathBuf::from).collect()
}

/// The usage error of `args`: exit 2, one `mend: ` line.
fn usage_error(args: &[&str]) -> Exit {
    match parse(args.iter().copied()) {
        Ok(parsed) => panic!("{args:?} should be a usage error, got {parsed:?}"),
        Err(exit) => {
            assert_eq!(exit.code(), 2, "exit code for {args:?}: {exit:?}");
            let line = exit.line();
            assert!(line.starts_with("mend: "), "{line:?} starts with `mend: `");
            assert!(!line.trim_end().contains('\n'), "{line:?} is one line");
            exit
        }
    }
}

#[test]
fn ac1_log_alone_walks_from_head_without_paths() {
    assert_eq!(history(&["--log"]), (None, Vec::new()));
}

#[test]
fn ac1_the_first_argument_after_log_is_the_range() {
    assert_eq!(
        history(&["--log", "main..topic"]),
        (Some("main..topic".to_string()), Vec::new())
    );
    assert_eq!(
        history(&["--log", "v1.0.."]),
        (Some("v1.0..".to_string()), Vec::new())
    );
}

#[test]
fn ac1_the_arguments_after_the_range_are_paths() {
    assert_eq!(
        history(&["--log", "main", "src", "docs/guide.md"]),
        (Some("main".to_string()), paths(&["src", "docs/guide.md"]))
    );
}

#[test]
fn ac1_after_a_double_dash_every_argument_is_a_path() {
    assert_eq!(history(&["--log", "--", "src"]), (None, paths(&["src"])));
    assert_eq!(
        history(&["--log", "--", "main", "src"]),
        (None, paths(&["main", "src"]))
    );
    assert_eq!(
        history(&["--log", "main", "--", "src"]),
        (Some("main".to_string()), paths(&["src"]))
    );
}

#[test]
fn ac1_the_range_may_follow_other_options() {
    let Ok(Parsed::Run(options)) = parse(["--log", "--keymap", "vim", "main..topic", "src"]) else {
        panic!("should parse to a run");
    };
    assert_eq!(options.keymap, Some(KeymapName::Vim));
    assert_eq!(
        options.mode,
        Mode::History {
            range: Some("main..topic".to_string()),
            paths: paths(&["src"]),
        }
    );
}

#[test]
fn ac1_log_cannot_be_combined_with_the_review_options() {
    let others: [(&[&str], &[&str]); 6] = [
        (&["--staged"], &["--staged"]),
        (&["--cached"], &["--cached", "--staged"]),
        (&["--base", "main"], &["--base"]),
        (&["--merge-base"], &["--merge-base"]),
        (&["--untracked"], &["--untracked"]),
        (&["--no-index"], &["--no-index"]),
    ];
    for (args, names) in others {
        for order in [0, 1] {
            let mut line = vec!["--log"];
            if order == 0 {
                line.extend(args);
            } else {
                line = args.to_vec();
                line.push("--log");
            }
            let exit = usage_error(&line);
            let text = exit.line();
            assert!(text.contains("--log"), "{line:?}: {text:?} names --log");
            assert!(
                names.iter().any(|name| text.contains(name)),
                "{line:?}: {text:?} names one of {names:?}"
            );
        }
    }
}

#[test]
fn ac1_help_lists_log() {
    for flag in ["--help", "-h"] {
        let Ok(Parsed::Help(text)) = parse([flag]) else {
            panic!("{flag} should print help");
        };
        assert!(
            text.lines().any(|line| line.contains("--log")),
            "help for {flag} lists --log:\n{text}"
        );
    }
}
