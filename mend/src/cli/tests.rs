//! S036 tests: command-line parsing, flag rules, exit codes and start-up messages (D005, D007,
//! D008, D022, D028, D047, D048, D051, D063).

use std::path::{Path, PathBuf};

use mend_core::config::{BandStyle, ClipboardMode, Config, KeymapName};

use super::*;

fn run(args: &[&str]) -> Options {
    match parse(args.iter().copied()) {
        Ok(Parsed::Run(options)) => options,
        other => panic!("{args:?} should parse to a run, got {other:?}"),
    }
}

fn usage_error(args: &[&str]) -> Exit {
    match parse(args.iter().copied()) {
        Ok(parsed) => panic!("{args:?} should be a usage error, got {parsed:?}"),
        Err(exit) => {
            assert_eq!(exit.code(), 2, "exit code for {args:?}: {exit:?}");
            assert_one_mend_line(&exit);
            exit
        }
    }
}

fn assert_one_mend_line(exit: &Exit) {
    let line = exit.line();
    assert!(line.starts_with("mend: "), "{line:?} starts with `mend: `");
    assert!(!line.trim_end().contains('\n'), "{line:?} is one line");
}

fn review(args: &[&str]) -> (LeftSide, RightSide, bool, Vec<PathBuf>) {
    match run(args).mode {
        Mode::Review {
            left,
            right,
            untracked,
            paths,
        } => (left, right, untracked, paths),
        other => panic!("{args:?} should be a review, got {other:?}"),
    }
}

fn paths(list: &[&str]) -> Vec<PathBuf> {
    list.iter().map(PathBuf::from).collect()
}

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(name: &str) -> ScratchDir {
        let dir = std::env::temp_dir().join(format!("mend-s036-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        ScratchDir(dir)
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// AC1

#[test]
fn ac1_no_arguments_is_a_review_of_everything() {
    let (_, _, _, p) = review(&[]);
    assert!(p.is_empty());
}

#[test]
fn ac1_paths_keep_their_order_and_repeats() {
    let (_, _, _, p) = review(&["src", "docs/a.md", "src", "."]);
    assert_eq!(p, paths(&["src", "docs/a.md", "src", "."]));
}

#[test]
fn ac1_options_and_paths_parse_together() {
    let options = run(&["--untracked", "a", "b"]);
    match options.mode {
        Mode::Review {
            untracked,
            paths: p,
            ..
        } => {
            assert!(untracked);
            assert_eq!(p, paths(&["a", "b"]));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn ac1_path_after_double_dash_is_a_path_even_with_a_dash() {
    let (_, _, untracked, p) = review(&["--", "-b", "--staged", "c"]);
    assert_eq!(p, paths(&["-b", "--staged", "c"]));
    assert!(!untracked);
    let (_, right, _, p) = review(&["--staged", "a", "--", "--untracked"]);
    assert_eq!(right, RightSide::Index);
    assert_eq!(p, paths(&["a", "--untracked"]));
}

#[test]
fn ac1_options_may_come_after_and_between_paths() {
    let (_, right, _, p) = review(&["src", "--staged"]);
    assert_eq!(right, RightSide::Index);
    assert_eq!(p, paths(&["src"]));
    let (left, _, untracked, p) = review(&["a", "--untracked", "b", "--base", "main", "c"]);
    assert_eq!(left, LeftSide::Rev("main".into()));
    assert!(untracked);
    assert_eq!(p, paths(&["a", "b", "c"]));
}

#[test]
fn ac1_empty_double_dash_means_no_paths() {
    let (_, _, _, p) = review(&["--"]);
    assert!(p.is_empty());
}

// AC2

#[test]
fn ac2_staged_and_cached_are_the_same_option() {
    assert_eq!(run(&["--staged"]), run(&["--cached"]));
    assert_eq!(review(&["--cached"]).1, RightSide::Index);
}

#[test]
fn ac2_every_long_option_is_accepted() {
    run(&["--staged"]);
    run(&["--cached"]);
    run(&["--base", "main"]);
    run(&["--base", "main", "--merge-base"]);
    run(&["--untracked"]);
    run(&["--no-index", "a", "b"]);
    run(&["--keymap", "vim"]);
    run(&["--keymap", "meld"]);
    run(&["--config", "c.toml"]);
    for flag in ["--help", "-h"] {
        assert!(matches!(parse([flag]), Ok(Parsed::Help(_))), "{flag}");
    }
    for flag in ["--version", "-V"] {
        assert!(matches!(parse([flag]), Ok(Parsed::Version(_))), "{flag}");
    }
}

#[test]
fn ac2_only_h_and_capital_v_have_short_forms() {
    for short in ["-s", "-b", "-u", "-m", "-n", "-k", "-c", "-v", "-H"] {
        usage_error(&[short]);
    }
}

#[test]
fn ac2_base_takes_the_revision_as_its_value() {
    let (left, _, _, p) = review(&["--base", "main", "src"]);
    assert_eq!(left, LeftSide::Rev("main".into()));
    assert_eq!(p, paths(&["src"]));
}

#[test]
fn ac2_config_path_is_kept() {
    assert_eq!(
        run(&["--config", "/x/c.toml"]).config,
        Some(PathBuf::from("/x/c.toml"))
    );
    assert_eq!(run(&[]).config, None);
}

// AC3

#[test]
fn ac3_default_is_head_against_the_working_tree() {
    let (left, right, untracked, _) = review(&["."]);
    assert_eq!(left, LeftSide::Head);
    assert_eq!(right, RightSide::WorkingTree);
    assert!(!untracked);
}

#[test]
fn ac3_staged_compares_head_with_the_index() {
    let (left, right, _, _) = review(&["--staged", "."]);
    assert_eq!((left, right), (LeftSide::Head, RightSide::Index));
}

#[test]
fn ac3_base_compares_the_revision_with_the_working_tree() {
    let (left, right, _, _) = review(&["--base", "v1.0", "."]);
    assert_eq!(
        (left, right),
        (LeftSide::Rev("v1.0".into()), RightSide::WorkingTree)
    );
}

#[test]
fn ac3_base_and_staged_compare_the_revision_with_the_index() {
    let (left, right, _, p) = review(&["--base", "main", "--staged", "src", "docs"]);
    assert_eq!(
        (left, right),
        (LeftSide::Rev("main".into()), RightSide::Index)
    );
    assert_eq!(p, paths(&["src", "docs"]));
}

#[test]
fn ac3_merge_base_marks_the_left_side_as_the_merge_base() {
    let (left, right, _, _) = review(&["--merge-base", "--base", "main", "."]);
    assert_eq!(
        (left, right),
        (LeftSide::MergeBase("main".into()), RightSide::WorkingTree)
    );
}

#[test]
fn ac3_merge_base_flag_may_come_after_base() {
    let (left, _, _, _) = review(&["--base", "main", "--merge-base"]);
    assert_eq!(left, LeftSide::MergeBase("main".into()));
}

#[test]
fn ac3_merge_base_combines_with_staged() {
    let (left, right, _, _) = review(&["--merge-base", "--base", "main", "--staged"]);
    assert_eq!(
        (left, right),
        (LeftSide::MergeBase("main".into()), RightSide::Index)
    );
}

#[test]
fn ac3_untracked_combines_with_base_and_paths() {
    let (left, right, untracked, p) = review(&["--untracked", "--base", "dev", "x"]);
    assert_eq!(
        (left, right, untracked, p),
        (
            LeftSide::Rev("dev".into()),
            RightSide::WorkingTree,
            true,
            paths(&["x"])
        )
    );
}

#[test]
fn ac3_scenario_base_main_staged_src_docs() {
    let options = run(&["--base", "main", "--staged", "src", "docs"]);
    assert_eq!(
        options.mode,
        Mode::Review {
            left: LeftSide::Rev("main".into()),
            right: RightSide::Index,
            untracked: false,
            paths: paths(&["src", "docs"]),
        }
    );
}

// AC4

#[test]
fn ac4_merge_base_without_base_is_a_usage_error() {
    usage_error(&["--merge-base", "."]);
    usage_error(&["--merge-base"]);
    usage_error(&["--merge-base", "--staged"]);
}

// AC5

#[test]
fn ac5_untracked_with_staged_has_the_fixed_message() {
    let want = "mend: `--untracked` cannot be used with `--staged`";
    assert_eq!(usage_error(&["--untracked", "--staged"]).line(), want);
    assert_eq!(
        usage_error(&["--staged", "--untracked", "src"]).line(),
        want
    );
}

#[test]
fn ac5_untracked_with_cached_is_a_usage_error() {
    // `--cached` is an alias of `--staged`, so the fixed message names `--staged`.
    assert_eq!(
        usage_error(&["--untracked", "--cached"]).line(),
        "mend: `--untracked` cannot be used with `--staged`"
    );
}

// AC6

#[test]
fn ac6_no_index_takes_old_and_new() {
    let options = run(&["--no-index", "a.txt", "b.txt"]);
    assert_eq!(
        options.mode,
        Mode::NoIndex {
            old: PathBuf::from("a.txt"),
            new: PathBuf::from("b.txt"),
        }
    );
}

#[test]
fn ac6_no_index_accepts_dev_null_and_dash_paths_after_double_dash() {
    match run(&["--no-index", "/dev/null", "b"]).mode {
        Mode::NoIndex { old, .. } => assert_eq!(old, Path::new("/dev/null")),
        other => panic!("{other:?}"),
    }
    match run(&["--no-index", "--", "-a", "-b"]).mode {
        Mode::NoIndex { old, new } => {
            assert_eq!((old, new), (PathBuf::from("-a"), PathBuf::from("-b")))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn ac6_no_index_needs_exactly_two_paths() {
    usage_error(&["--no-index"]);
    usage_error(&["--no-index", "a"]);
    usage_error(&["--no-index", "a", "b", "c"]);
}

#[test]
fn ac6_no_index_cannot_combine_with_comparison_flags() {
    for flag in [
        &["--staged"][..],
        &["--cached"][..],
        &["--base", "main"][..],
        &["--merge-base"][..],
        &["--merge-base", "--base", "main"][..],
        &["--untracked"][..],
    ] {
        let mut args = vec!["--no-index"];
        args.extend_from_slice(flag);
        args.extend(["a", "b"]);
        usage_error(&args);
    }
}

#[test]
fn ac6_scenario_no_index_with_base() {
    usage_error(&["--no-index", "--base", "main", "a", "b"]);
}

#[test]
fn ac6_no_index_combines_with_keymap_and_config() {
    let options = run(&[
        "--no-index",
        "--keymap",
        "vim",
        "--config",
        "c.toml",
        "a",
        "b",
    ]);
    assert_eq!(options.keymap, Some(KeymapName::Vim));
    assert_eq!(options.config, Some(PathBuf::from("c.toml")));
    assert!(matches!(options.mode, Mode::NoIndex { .. }));
}

// AC7

#[test]
fn ac7_keymap_values_override_the_configured_keymap() {
    assert_eq!(run(&["--keymap", "vim"]).keymap, Some(KeymapName::Vim));
    assert_eq!(run(&["--keymap", "meld"]).keymap, Some(KeymapName::Meld));
    assert_eq!(run(&[]).keymap, None);
}

#[test]
fn ac7_effective_keymap_prefers_the_option() {
    let mut config = Config::default();
    assert_eq!(config.keymap, KeymapName::Meld);
    assert_eq!(effective_keymap(&run(&[]), &config), KeymapName::Meld);
    assert_eq!(
        effective_keymap(&run(&["--keymap", "vim"]), &config),
        KeymapName::Vim
    );
    config.keymap = KeymapName::Vim;
    assert_eq!(effective_keymap(&run(&[]), &config), KeymapName::Vim);
    assert_eq!(
        effective_keymap(&run(&["--keymap", "meld"]), &config),
        KeymapName::Meld
    );
}

#[test]
fn ac7_other_keymap_values_are_usage_errors() {
    let exit = usage_error(&["--keymap", "emacs"]);
    assert!(
        exit.line().contains("emacs"),
        "{:?} names the value",
        exit.line()
    );
    usage_error(&["--keymap", ""]);
    usage_error(&["--keymap", "VIM"]);
}

#[test]
fn ac7_config_option_reads_that_file_instead_of_the_default() {
    let dir = ScratchDir::new("ac7-explicit");
    let explicit = dir.file("mine.toml", "keymap = \"vim\"\n");
    let default = dir.file("default.toml", "keymap = \"meld\"\n");
    let args = ["--config", explicit.to_str().unwrap()];
    let config = load_configuration(&run(&args), &default).expect("valid file");
    assert_eq!(config.keymap, KeymapName::Vim);
}

#[test]
fn ac7_without_config_option_the_default_file_is_read() {
    let dir = ScratchDir::new("ac7-default");
    let default = dir.file("default.toml", "keymap = \"vim\"\n");
    let config = load_configuration(&run(&[]), &default).expect("valid file");
    assert_eq!(config.keymap, KeymapName::Vim);
}

#[test]
fn ac7_absent_default_file_gives_the_defaults() {
    let dir = ScratchDir::new("ac7-absent");
    let config = load_configuration(&run(&[]), &dir.0.join("none.toml")).expect("defaults");
    assert_eq!(config, Config::default());
}

#[test]
fn ac7_invalid_configuration_is_exit_2_naming_file_line_and_problem() {
    let dir = ScratchDir::new("ac7-invalid");
    let bad = dir.file("bad.toml", "keymap = \"vim\"\ngutter_width = 12\n");
    let default = dir.0.join("none.toml");
    let args = ["--config", bad.to_str().unwrap()];
    let exit = load_configuration(&run(&args), &default).expect_err("invalid file");
    assert_eq!(exit.code(), 2);
    assert_one_mend_line(&exit);
    let line = exit.line();
    assert!(
        line.starts_with(&format!("mend: {}:2: ", bad.display())),
        "{line:?} names the file and line 2"
    );
    assert!(line.contains("gutter_width"), "{line:?} names the problem");
}

#[test]
fn ac7_invalid_default_file_is_exit_2_too() {
    let dir = ScratchDir::new("ac7-invalid-default");
    let bad = dir.file("bad.toml", "keymap = \"emacs\"\n");
    let exit = load_configuration(&run(&[]), &bad).expect_err("invalid file");
    assert_eq!(exit.code(), 2);
    assert_one_mend_line(&exit);
    let line = exit.line();
    assert!(
        line.starts_with(&format!("mend: {}:1: ", bad.display())),
        "{line:?} names the file and line 1"
    );
    assert!(line.contains("keymap"), "{line:?} names the problem");
}

#[test]
fn ac7_explicit_config_that_cannot_be_read_is_exit_2() {
    let dir = ScratchDir::new("ac7-unreadable");
    let missing = dir.0.join("missing.toml");
    let args = ["--config", missing.to_str().unwrap()];
    let exit = load_configuration(&run(&args), &dir.0.join("none.toml")).expect_err("missing");
    assert_eq!(exit.code(), 2);
    assert_one_mend_line(&exit);
    assert!(
        exit.line().starts_with("mend: cannot read config "),
        "{:?}",
        exit.line()
    );
}

// AC8

#[test]
fn ac8_unknown_options_are_usage_errors() {
    usage_error(&["--bogus"]);
    usage_error(&["--stage"]);
    usage_error(&["--no-color", "a"]);
    usage_error(&["--staged", "--bogus", "a"]);
}

#[test]
fn ac8_help_shows_both_synopsis_lines_and_every_option() {
    for flag in ["--help", "-h"] {
        let Ok(Parsed::Help(text)) = parse([flag]) else {
            panic!("{flag} should print help");
        };
        for want in [
            "mend [options] [--] [<path>...]",
            "mend --no-index [options] <old> <new>",
            "--staged",
            "--cached",
            "--base <rev>",
            "--merge-base",
            "--untracked",
            "--no-index",
            "--keymap <keymap>",
            "[possible values: vim, meld]",
            "--config <path>",
            "-h, --help",
            "-V, --version",
        ] {
            assert!(
                text.contains(want),
                "help for {flag} shows {want:?}:\n{text}"
            );
        }
    }
}

#[test]
fn ac8_version_prints_the_package_version() {
    for flag in ["--version", "-V"] {
        let Ok(Parsed::Version(text)) = parse([flag]) else {
            panic!("{flag} should print the version");
        };
        assert!(
            text.contains(env!("CARGO_PKG_VERSION")),
            "{text:?} has the version"
        );
    }
}

#[test]
fn ac8_help_and_version_exit_with_0() {
    for flag in ["--help", "-h", "--version", "-V"] {
        let parsed = parse([flag]).expect("help or version");
        assert_eq!(parsed.exit_code(), Some(0), "{flag}");
    }
    assert_eq!(Parsed::Run(run(&[])).exit_code(), None);
}

#[test]
fn ac8_help_and_version_win_over_other_arguments() {
    assert!(matches!(parse(["--staged", "-h"]), Ok(Parsed::Help(_))));
    assert!(matches!(
        parse(["src", "--version"]),
        Ok(Parsed::Version(_))
    ));
}

// AC9

#[test]
fn ac9_runtime_errors_exit_1_with_one_mend_line() {
    let exit = Exit::runtime("unknown revision 'mian'");
    assert_eq!(exit.code(), 1);
    assert_eq!(exit.line(), "mend: unknown revision 'mian'");
    let exit = Exit::runtime("not a git repository (use --no-index to compare files)");
    assert_eq!(exit.code(), 1);
    assert_eq!(
        exit.line(),
        "mend: not a git repository (use --no-index to compare files)"
    );
}

#[test]
fn ac9_usage_errors_exit_2_with_one_mend_line() {
    let exit = Exit::usage("unknown option");
    assert_eq!(exit.code(), 2);
    assert_eq!(exit.line(), "mend: unknown option");
}

#[test]
fn ac9_line_ends_and_control_characters_become_spaces() {
    let exit = Exit::runtime("cannot read config /a\nb.toml: bad\r\nthing\tx\u{1b}[31m");
    assert_eq!(
        exit.line(),
        "mend: cannot read config /a b.toml: bad  thing x [31m"
    );
    // clap's report is cut to its first line, so a quoted argument with a line end stays one
    // line too.
    usage_error(&["--keymap", "em\nacs"]);
    usage_error(&["--bo\ngus"]);
}

// AC10

#[test]
fn ac10_no_changes_line_without_untracked_files() {
    let exit = Exit::no_changes(0);
    assert_eq!(exit.code(), 0);
    assert_eq!(exit.line(), "mend: no changes");
}

#[test]
fn ac10_no_changes_line_carries_the_untracked_count() {
    let exit = Exit::no_changes(3);
    assert_eq!(exit.code(), 0);
    assert_eq!(
        exit.line(),
        "mend: no changes (3 untracked files; use --untracked)"
    );
    assert_eq!(
        Exit::no_changes(12).line(),
        "mend: no changes (12 untracked files; use --untracked)"
    );
}

fn startup(review: Result<ReviewState, Exit>) -> StartUp {
    StartUp {
        options: Ok(()),
        config: Ok(()),
        review,
        stdin_is_terminal: true,
        stdout_is_terminal: true,
    }
}

fn empty(untracked: usize, recovery_copies: bool) -> Result<ReviewState, Exit> {
    Ok(ReviewState::Empty {
        untracked,
        recovery_copies,
    })
}

#[test]
fn ac10_empty_review_ends_the_run_with_no_changes() {
    let exit = check_startup(startup(empty(0, false))).expect("ends");
    assert_eq!((exit.code(), exit.line()), (0, "mend: no changes"));
}

#[test]
fn ac10_empty_review_with_untracked_files_adds_the_hint() {
    let exit = check_startup(startup(empty(3, false))).expect("ends");
    assert_eq!(exit.code(), 0);
    assert_eq!(
        exit.line(),
        "mend: no changes (3 untracked files; use --untracked)"
    );
}

#[test]
fn ac10_recovery_copies_let_an_empty_review_proceed() {
    assert_eq!(check_startup(startup(empty(0, true))), None);
    assert_eq!(check_startup(startup(empty(3, true))), None);
}

#[test]
fn ac10_a_review_with_files_proceeds() {
    assert_eq!(check_startup(startup(Ok(ReviewState::Files))), None);
}

// AC11

#[test]
fn ac11_needs_terminal_line_and_code() {
    let exit = Exit::needs_terminal();
    assert_eq!(exit.code(), 1);
    assert_eq!(exit.line(), "mend: needs a terminal");
}

#[test]
fn ac11_input_or_output_not_a_terminal_ends_the_run() {
    for (stdin, stdout) in [(false, true), (true, false), (false, false)] {
        let mut s = startup(Ok(ReviewState::Files));
        s.stdin_is_terminal = stdin;
        s.stdout_is_terminal = stdout;
        let exit = check_startup(s).expect("needs a terminal");
        assert_eq!(
            (exit.code(), exit.line()),
            (1, "mend: needs a terminal"),
            "stdin {stdin}, stdout {stdout}"
        );
    }
}

#[test]
fn ac11_recovery_copies_do_not_excuse_a_missing_terminal() {
    let mut s = startup(empty(0, true));
    s.stdout_is_terminal = false;
    let exit = check_startup(s).expect("needs a terminal");
    assert_eq!(exit.line(), "mend: needs a terminal");
}

// AC12

#[test]
fn ac12_options_come_first() {
    let mut s = startup(Err(Exit::runtime("unknown revision 'x'")));
    s.options = Err(Exit::usage("options"));
    s.config = Err(Exit::usage("config"));
    s.stdin_is_terminal = false;
    assert_eq!(check_startup(s), Some(Exit::usage("options")));
}

#[test]
fn ac12_configuration_comes_second() {
    let mut s = startup(Err(Exit::runtime("not a git repository")));
    s.config = Err(Exit::usage("config"));
    s.stdout_is_terminal = false;
    assert_eq!(check_startup(s), Some(Exit::usage("config")));
}

#[test]
fn ac12_repository_and_revisions_come_third() {
    let mut s = startup(Err(Exit::runtime("unknown revision 'mian'")));
    s.stdin_is_terminal = false;
    s.stdout_is_terminal = false;
    assert_eq!(
        check_startup(s),
        Some(Exit::runtime("unknown revision 'mian'"))
    );
}

#[test]
fn ac12_empty_review_comes_before_the_terminal_check() {
    let mut s = startup(empty(0, false));
    s.stdin_is_terminal = false;
    s.stdout_is_terminal = false;
    let exit = check_startup(s).expect("ends");
    assert_eq!((exit.code(), exit.line()), (0, "mend: no changes"));
}

#[test]
fn ac12_terminal_check_is_last() {
    let mut s = startup(Ok(ReviewState::Files));
    s.stdin_is_terminal = false;
    assert_eq!(check_startup(s), Some(Exit::needs_terminal()));
}

#[test]
fn ac12_everything_fine_proceeds() {
    assert_eq!(check_startup(startup(Ok(ReviewState::Files))), None);
}

// AC13

#[test]
fn ac13_one_untracked_file_is_singular() {
    assert_eq!(
        Exit::no_changes(1).line(),
        "mend: no changes (1 untracked file; use --untracked)"
    );
}

#[test]
fn ac13_more_untracked_files_are_plural() {
    assert_eq!(
        Exit::no_changes(2).line(),
        "mend: no changes (2 untracked files; use --untracked)"
    );
}

#[test]
fn ac13_the_singular_hint_also_comes_from_the_start_up_check() {
    let exit = check_startup(startup(empty(1, false))).expect("ends");
    assert_eq!(
        exit.line(),
        "mend: no changes (1 untracked file; use --untracked)"
    );
}

// S066 AC2 (D028, D051, D069)

#[test]
fn ac2_band_style_values_override_the_configured_style() {
    assert_eq!(
        run(&["--band-style", "smooth"]).band_style,
        Some(BandStyle::Smooth)
    );
    assert_eq!(
        run(&["--band-style", "blocks"]).band_style,
        Some(BandStyle::Blocks)
    );
    assert_eq!(run(&[]).band_style, None);
}

#[test]
fn ac2_the_option_combines_with_the_others() {
    let options = run(&["--keymap", "vim", "--band-style", "blocks", "--staged"]);
    assert_eq!(options.band_style, Some(BandStyle::Blocks));
    assert_eq!(options.keymap, Some(KeymapName::Vim));
}

#[test]
fn ac2_effective_band_style_prefers_the_option() {
    let mut config = Config {
        band_style: BandStyle::Smooth,
        ..Config::default()
    };
    assert_eq!(effective_band_style(&run(&[]), &config), BandStyle::Smooth);
    assert_eq!(
        effective_band_style(&run(&["--band-style", "blocks"]), &config),
        BandStyle::Blocks
    );
    config.band_style = BandStyle::Blocks;
    assert_eq!(effective_band_style(&run(&[]), &config), BandStyle::Blocks);
    assert_eq!(
        effective_band_style(&run(&["--band-style", "smooth"]), &config),
        BandStyle::Smooth
    );
}

#[test]
fn ac2_other_band_style_values_are_usage_errors() {
    // The option exists: only its value is wrong below.
    run(&["--band-style", "smooth"]);
    let exit = usage_error(&["--band-style", "wedge"]);
    assert!(
        exit.line().contains("wedge"),
        "{:?} names the value",
        exit.line()
    );
    assert!(
        !exit.line().contains("unexpected argument"),
        "{:?} is about the value",
        exit.line()
    );
    usage_error(&["--band-style", ""]);
    usage_error(&["--band-style", "Smooth"]);
    usage_error(&["--band-style", "BLOCKS"]);
    usage_error(&["--band-style"]);
}

#[test]
fn ac2_the_usage_error_for_a_value_with_a_line_end_stays_one_line() {
    run(&["--band-style", "blocks"]);
    usage_error(&["--band-style", "wed\nge"]);
}

#[test]
fn ac2_help_lists_the_option_with_its_two_values() {
    for flag in ["--help", "-h"] {
        let Ok(Parsed::Help(text)) = parse([flag]) else {
            panic!("{flag} should print help");
        };
        let line = text
            .lines()
            .find(|line| line.contains("--band-style"))
            .unwrap_or_else(|| panic!("help for {flag} lists --band-style:\n{text}"));
        assert!(line.contains("--band-style <"), "{line:?} shows a value");
        assert!(
            text.contains("[possible values: smooth, blocks]"),
            "help for {flag} lists both values:\n{text}"
        );
    }
}

#[test]
fn ac2_the_loaded_configuration_carries_the_band_style_option() {
    let dir = ScratchDir::new("ac2-band-style-loaded");
    let smooth = dir.file("smooth.toml", "band_style = \"smooth\"\n");
    let blocks = dir.file("blocks.toml", "band_style = \"blocks\"\n");
    let loaded = |args: &[&str], file: &Path| {
        load_configuration(&run(args), file)
            .expect("valid file")
            .band_style
    };
    assert_eq!(loaded(&[], &smooth), BandStyle::Smooth);
    assert_eq!(loaded(&[], &blocks), BandStyle::Blocks);
    assert_eq!(
        loaded(&["--band-style", "blocks"], &smooth),
        BandStyle::Blocks
    );
    assert_eq!(
        loaded(&["--band-style", "smooth"], &blocks),
        BandStyle::Smooth
    );
}

#[test]
fn ac2_the_loaded_configuration_carries_the_keymap_option_too() {
    let dir = ScratchDir::new("ac2-keymap-loaded");
    let vim = dir.file("vim.toml", "keymap = \"vim\"\n");
    let config = load_configuration(&run(&["--keymap", "meld"]), &vim).expect("valid file");
    assert_eq!(config.keymap, KeymapName::Meld);
}

// S070 AC2 (D028, D051, D073)

#[test]
fn ac2_clipboard_values_override_the_configured_mode() {
    assert_eq!(
        run(&["--clipboard", "auto"]).clipboard,
        Some(ClipboardMode::Auto)
    );
    assert_eq!(
        run(&["--clipboard", "terminal"]).clipboard,
        Some(ClipboardMode::Terminal)
    );
    assert_eq!(run(&[]).clipboard, None);
}

#[test]
fn ac2_the_clipboard_option_combines_with_the_others() {
    let options = run(&["--keymap", "vim", "--clipboard", "terminal", "--staged"]);
    assert_eq!(options.clipboard, Some(ClipboardMode::Terminal));
    assert_eq!(options.keymap, Some(KeymapName::Vim));
}

#[test]
fn ac2_effective_clipboard_prefers_the_option() {
    let mut config = Config {
        clipboard: ClipboardMode::Auto,
        ..Config::default()
    };
    assert_eq!(effective_clipboard(&run(&[]), &config), ClipboardMode::Auto);
    assert_eq!(
        effective_clipboard(&run(&["--clipboard", "terminal"]), &config),
        ClipboardMode::Terminal
    );
    config.clipboard = ClipboardMode::Terminal;
    assert_eq!(
        effective_clipboard(&run(&[]), &config),
        ClipboardMode::Terminal
    );
    assert_eq!(
        effective_clipboard(&run(&["--clipboard", "auto"]), &config),
        ClipboardMode::Auto
    );
}

#[test]
fn ac2_other_clipboard_values_are_usage_errors() {
    // The option exists: only its value is wrong below.
    run(&["--clipboard", "terminal"]);
    let exit = usage_error(&["--clipboard", "system"]);
    assert!(
        exit.line().contains("system"),
        "{:?} names the value",
        exit.line()
    );
    assert!(
        !exit.line().contains("unexpected argument"),
        "{:?} is about the value",
        exit.line()
    );
    usage_error(&["--clipboard", ""]);
    usage_error(&["--clipboard", "Auto"]);
    usage_error(&["--clipboard", "TERMINAL"]);
    usage_error(&["--clipboard"]);
}

#[test]
fn ac2_the_clipboard_usage_error_for_a_value_with_a_line_end_stays_one_line() {
    run(&["--clipboard", "auto"]);
    usage_error(&["--clipboard", "ter\nminal"]);
}

#[test]
fn ac2_help_lists_the_clipboard_option_with_its_two_values() {
    for flag in ["--help", "-h"] {
        let Ok(Parsed::Help(text)) = parse([flag]) else {
            panic!("{flag} should print help");
        };
        let line = text
            .lines()
            .find(|line| line.contains("--clipboard"))
            .unwrap_or_else(|| panic!("help for {flag} lists --clipboard:\n{text}"));
        assert!(line.contains("--clipboard <"), "{line:?} shows a value");
        assert!(
            text.contains("[possible values: auto, terminal]"),
            "help for {flag} lists both values:\n{text}"
        );
    }
}

#[test]
fn ac2_the_loaded_configuration_carries_the_clipboard_option() {
    let dir = ScratchDir::new("ac2-clipboard-loaded");
    let auto = dir.file("auto.toml", "clipboard = \"auto\"\n");
    let terminal = dir.file("terminal.toml", "clipboard = \"terminal\"\n");
    let loaded = |args: &[&str], file: &Path| {
        load_configuration(&run(args), file)
            .expect("valid file")
            .clipboard
    };
    assert_eq!(loaded(&[], &auto), ClipboardMode::Auto);
    assert_eq!(loaded(&[], &terminal), ClipboardMode::Terminal);
    assert_eq!(
        loaded(&["--clipboard", "terminal"], &auto),
        ClipboardMode::Terminal
    );
    assert_eq!(
        loaded(&["--clipboard", "auto"], &terminal),
        ClipboardMode::Auto
    );
}

/// S087: the status line shows an exit's message without the `mend: ` of its line.
#[test]
fn an_exits_message_is_its_line_without_the_mend_prefix() {
    let exit = Exit::runtime("not a git repository\n(or any parent)");
    assert_eq!(exit.message(), "not a git repository (or any parent)");
    assert_eq!(exit.line(), "mend: not a git repository (or any parent)");
    assert_eq!(Exit::no_commits().message(), "no commits");
}
