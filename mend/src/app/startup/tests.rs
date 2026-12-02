//! S046 tests of the start-up steps between the command line and the screen (D008, D030, D051,
//! D053, D060).

use std::path::{Path, PathBuf};

use mend_core::config::{ColorSetting, Config};
use mend_core::git::{ChangeStatus, ChangedFile, ReviewList};

use super::{SideRequest, env_from, look, review_entries, side_request};
use crate::app::Capabilities;
use crate::app::state::SideNames;
use crate::cli::{LeftSide, ReviewState, RightSide};
use crate::ui::colors::{Background, Depth, Env, check_themes};

fn entry(path: &str, status: ChangeStatus) -> ChangedFile {
    ChangedFile {
        status,
        path: PathBuf::from(path),
        old_path: None,
        old_mode: None,
        new_mode: None,
        old_id: None,
        binary: false,
    }
}

fn listing() -> ReviewList {
    ReviewList {
        entries: vec![
            entry("a.rs", ChangeStatus::Modified),
            entry("new1", ChangeStatus::Untracked),
            entry("new2", ChangeStatus::Untracked),
        ],
    }
}

fn paths(entries: &[ChangedFile]) -> Vec<&Path> {
    entries.iter().map(|e| e.path.as_path()).collect()
}

#[test]
fn ac1_without_untracked_only_tracked_files_are_reviewed() {
    let (entries, state) = review_entries(listing(), false, false);
    assert_eq!(paths(&entries), [Path::new("a.rs")]);
    assert_eq!(state, ReviewState::Files);
}

#[test]
fn ac1_with_untracked_every_file_is_reviewed() {
    let (entries, state) = review_entries(listing(), true, false);
    assert_eq!(
        paths(&entries),
        [Path::new("a.rs"), Path::new("new1"), Path::new("new2")]
    );
    assert_eq!(state, ReviewState::Files);
}

#[test]
fn ac1_only_untracked_files_make_an_empty_review_that_counts_them() {
    let mut list = listing();
    list.entries.remove(0);
    let (entries, state) = review_entries(list, false, false);
    assert!(entries.is_empty());
    assert_eq!(
        state,
        ReviewState::Empty {
            untracked: 2,
            recovery_copies: false,
        }
    );
}

#[test]
fn ac1_nothing_listed_is_an_empty_review() {
    let (entries, state) = review_entries(ReviewList { entries: vec![] }, true, false);
    assert!(entries.is_empty());
    assert_eq!(
        state,
        ReviewState::Empty {
            untracked: 0,
            recovery_copies: false,
        }
    );
}

#[test]
fn ac1_env_reads_each_colour_variable() {
    let env = env_from(|name| Some(format!("<{name}>")));
    assert_eq!(env.colorterm.as_deref(), Some("<COLORTERM>"));
    assert_eq!(env.term.as_deref(), Some("<TERM>"));
    assert_eq!(env.term_program.as_deref(), Some("<TERM_PROGRAM>"));
    assert_eq!(env.no_color.as_deref(), Some("<NO_COLOR>"));
    assert_eq!(env.colorfgbg.as_deref(), Some("<COLORFGBG>"));
    assert_eq!(env.tmux.as_deref(), Some("<TMUX>"));
    assert_eq!(env.vte_version.as_deref(), Some("<VTE_VERSION>"));
}

#[test]
fn ac10_env_reads_lc_terminal() {
    let env = env_from(|name| Some(format!("<{name}>")));
    assert_eq!(env.lc_terminal.as_deref(), Some("<LC_TERMINAL>"));
}

#[test]
fn ac10_the_look_carries_what_auto_reads_of_the_system() {
    let env = Env {
        term_program: Some("iTerm.app".to_string()),
        lc_terminal: Some("iTerm2".to_string()),
        ..Env::default()
    };
    let got = look(
        &Config::default(),
        Path::new("c.toml"),
        &env,
        &Capabilities::default(),
        names(),
    )
    .expect("valid themes");
    assert_eq!(got.keyboard.term_program.as_deref(), Some("iTerm.app"));
    assert_eq!(got.keyboard.lc_terminal.as_deref(), Some("iTerm2"));
    assert_eq!(got.keyboard.macos, cfg!(target_os = "macos"));
}

fn names() -> SideNames {
    SideNames::new("HEAD", false)
}

#[test]
fn ac1_the_look_follows_the_terminal_background() {
    let env = Env {
        colorterm: Some("truecolor".to_string()),
        ..Env::default()
    };
    let light = Capabilities {
        background: Some(Background::Light),
        ..Capabilities::default()
    };
    let config = Config::default();
    let got = look(&config, Path::new("c.toml"), &env, &light, names()).expect("valid themes");
    assert_eq!(got.depth, Depth::Truecolor);
    assert_eq!(got.syntax_theme, config.theme_light.name);
    assert_eq!(got.sides, names());
    let dark = Capabilities {
        background: Some(Background::Dark),
        ..Capabilities::default()
    };
    let got = look(&config, Path::new("c.toml"), &env, &dark, names()).expect("valid themes");
    assert_eq!(got.syntax_theme, config.theme_dark.name);
}

#[test]
fn ac1_the_look_has_no_colour_when_colour_is_off() {
    let config = Config {
        color: ColorSetting::None,
        ..Config::default()
    };
    let got = look(
        &config,
        Path::new("c.toml"),
        &Env::default(),
        &Capabilities::default(),
        names(),
    )
    .expect("valid themes");
    assert_eq!(got.depth, Depth::None);
    assert!(!got.styles.coloured());
}

#[test]
fn ac1_an_unknown_theme_is_an_error_naming_the_file() {
    let mut config = Config::default();
    config.theme_dark.name = "No Such Theme".to_string();
    let error = look(
        &config,
        Path::new("c.toml"),
        &Env::default(),
        &Capabilities::default(),
        names(),
    )
    .expect_err("unknown theme");
    assert!(error.to_string().starts_with("c.toml"), "{error}");
}

#[test]
fn ac1_an_unknown_theme_is_found_without_the_terminal() {
    let mut config = Config::default();
    assert!(check_themes(&config, Path::new("c.toml")).is_ok());
    config.theme_light.name = "No Such Theme".to_string();
    let error = check_themes(&config, Path::new("c.toml")).expect_err("unknown theme");
    assert!(error.to_string().starts_with("c.toml"), "{error}");
}

#[test]
fn ac1_the_sides_asked_of_git_follow_the_command_line() {
    assert_eq!(
        side_request(&LeftSide::Head, RightSide::WorkingTree),
        SideRequest {
            base: None,
            merge_base: false,
            staged: false,
        }
    );
    let rev = LeftSide::Rev("main".to_string());
    assert_eq!(
        side_request(&rev, RightSide::Index),
        SideRequest {
            base: Some("main"),
            merge_base: false,
            staged: true,
        }
    );
    let merge_base = LeftSide::MergeBase("main".to_string());
    assert_eq!(
        side_request(&merge_base, RightSide::WorkingTree),
        SideRequest {
            base: Some("main"),
            merge_base: true,
            staged: false,
        }
    );
}
