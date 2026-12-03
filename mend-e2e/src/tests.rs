//! The harness's own tests where mend cannot show what the harness does: the environment a
//! program really gets, a large input against a program that echoes it, the choice of key
//! encoding, the decisions of a wait, and the run's folders.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

use alacritty_terminal::Term as Emulator;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::Config as EmulatorConfig;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::vte::ansi::Processor;
use mend_core::keymap::{KeyCode, KeyEvent, Modifiers};

use super::*;

/// A run's folders with an empty `repo`, where a program other than mend starts.
fn folders_with_repo() -> Folders {
    let folders = Folders::create();
    std::fs::create_dir(&folders.repo).unwrap();
    folders
}

/// Starts `program` through the harness's own start-up, as mend would start as `term`.
fn launch(program: &str, term: &Term) -> (Mend, BTreeMap<String, String>) {
    let folders = folders_with_repo();
    let env = folders::environment(&folders, term);
    let run = Mend::launch(Path::new(program), folders, term, Vec::new(), env.clone());
    (run, env)
}

#[test]
fn ac3_the_process_gets_exactly_the_harness_environment() {
    // Wide enough that no variable wraps onto a second row.
    let term = Term::iterm2().size(4000, 60);
    let (mut probe, env) = launch("/usr/bin/env", &term);
    let exit = probe.wait_exit();
    assert_eq!(exit.code, 0, "{}", exit.stderr);
    let text = probe.screen().text();
    let got: BTreeMap<String, String> = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    assert_eq!(got, env, "{text}");
    assert_eq!(got["HOME"], probe.home().to_str().unwrap());
    assert_eq!(
        got["XDG_CONFIG_HOME"],
        probe.config_home().to_str().unwrap()
    );
    assert_eq!(got["XDG_STATE_HOME"], probe.state_home().to_str().unwrap());
    assert_eq!(got["TMPDIR"], probe.tmpdir().to_str().unwrap());
    assert_eq!(got["TZ"], "UTC");
    assert_eq!(got["TERM"], "xterm-256color");
}

#[test]
fn ac3_the_test_environment_does_not_reach_the_process() {
    // cargo sets this variable for every test it runs.
    assert!(std::env::var_os("CARGO_PKG_NAME").is_some());
    let term = Term::iterm2().size(4000, 60);
    let (mut probe, _) = launch("/usr/bin/env", &term);
    probe.wait_exit();
    let text = probe.screen().text();
    assert!(!text.contains("CARGO_PKG_NAME="), "{text}");
    assert!(!text.contains("SHELL="), "{text}");
}

#[test]
fn ac6_a_large_input_is_written_while_the_output_keeps_draining() {
    // `cat` echoes what it reads, so its output fills the pseudo-terminal while the input is
    // still being written: the harness must keep reading meanwhile.
    let (mut cat, _) = launch("/bin/cat", &Term::iterm2().size(80, 24));
    let (done, finished) = mpsc::channel();
    std::thread::spawn(move || {
        cat.type_text(&"a line the program echoes back\n".repeat(8192));
        let _ = done.send(());
    });
    assert!(
        finished.recv_timeout(Duration::from_secs(30)).is_ok(),
        "writing the input blocked"
    );
}

fn ctrl(c: char) -> KeyEvent {
    let modifiers = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    KeyEvent::new(KeyCode::Char(c), modifiers)
}

#[test]
fn ac6_keys_go_back_to_the_legacy_encoding_once_the_kitty_flags_are_popped() {
    let config = EmulatorConfig {
        kitty_keyboard: true,
        ..EmulatorConfig::default()
    };
    let mut emulator = Emulator::new(config, &TermSize::new(80, 24), VoidListener);
    let mut parser: Processor = Processor::new();
    let encode = |emulator: &Emulator<VoidListener>| {
        keys::encode(&ctrl('i'), keys::Encoding::of(*emulator.mode()))
    };
    assert_eq!(encode(&emulator), b"\t");
    parser.advance(&mut emulator, b"\x1b[>1u");
    assert_eq!(encode(&emulator), b"\x1b[105;5u");
    parser.advance(&mut emulator, b"\x1b[<u");
    assert_eq!(encode(&emulator), b"\t");
}

#[test]
#[should_panic(expected = "F13")]
fn ac6_a_function_key_beyond_f12_is_refused() {
    let key = KeyEvent::new(KeyCode::F(13), Modifiers::default());
    let legacy = keys::Encoding {
        kitty: false,
        app_cursor: false,
    };
    keys::encode(&key, legacy);
}

#[test]
#[should_panic(expected = "F0")]
fn ac6_function_key_zero_is_refused() {
    let key = KeyEvent::new(KeyCode::F(0), Modifiers::default());
    let legacy = keys::Encoding {
        kitty: false,
        app_cursor: false,
    };
    keys::encode(&key, legacy);
}

fn seen(held: bool, last_activity: Instant) -> Seen {
    Seen {
        held,
        ended: false,
        pending: false,
        last_activity,
    }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn ac7_a_wait_does_not_return_while_output_keeps_coming_in_short_gaps() {
    let start = Instant::now();
    let deadline = start + Mend::TIMEOUT;
    // Output every 30 ms: each look, 20 ms after the last output, waits for the quiet.
    for burst in 0..5 {
        let last = start + ms(30 * burst);
        match quiet_step(&seen(true, last), last + ms(20), deadline) {
            Watch::Until(until) => assert_eq!(until, last + Mend::QUIET),
            Watch::Done(result) => panic!("returned mid-burst {burst}: {result:?}"),
        }
    }
    let last = start + ms(120);
    assert!(matches!(
        quiet_step(&seen(true, last), last + Mend::QUIET, deadline),
        Watch::Done(Ok(()))
    ));
}

#[test]
fn ac7_a_wait_does_not_return_while_input_is_still_being_written() {
    let start = Instant::now();
    let deadline = start + Mend::TIMEOUT;
    let pending = Seen {
        pending: true,
        ..seen(true, start)
    };
    match quiet_step(&pending, start + ms(500), deadline) {
        Watch::Until(until) => assert_eq!(until, deadline),
        Watch::Done(result) => panic!("returned with input pending: {result:?}"),
    }
}

#[test]
fn ac7_a_wait_whose_condition_does_not_hold_looks_again_until_the_deadline() {
    let start = Instant::now();
    let deadline = start + Mend::TIMEOUT;
    match quiet_step(&seen(false, start), start + ms(500), deadline) {
        Watch::Until(until) => assert_eq!(until, deadline),
        Watch::Done(result) => panic!("{result:?}"),
    }
    assert!(matches!(
        quiet_step(&seen(false, start), deadline, deadline),
        Watch::Done(Err(WaitFailure::TimedOut))
    ));
}

#[test]
fn ac7_a_wait_fails_at_once_when_the_output_ends_without_the_condition() {
    let start = Instant::now();
    let ended = Seen {
        ended: true,
        ..seen(false, start)
    };
    assert!(matches!(
        quiet_step(&ended, start, start + Mend::TIMEOUT),
        Watch::Done(Err(WaitFailure::Ended))
    ));
}

#[test]
fn ac2_the_runs_folder_is_removed_even_when_the_run_never_starts() {
    let folders = Folders::create();
    let root = folders.root.clone();
    assert!(root.is_dir());
    drop(folders);
    assert!(!root.exists(), "{root:?} is left behind");
}

/// Sets the modification time of `path` to `age` before now.
fn age(path: &Path, age: Duration) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - age).unwrap();
}

/// A scratch folder with a `mend` binary and a `src/main.rs` source.
fn binary_and_source() -> (Folders, PathBuf, PathBuf) {
    let folders = Folders::create();
    let binary = folders.root.join("mend");
    let src = folders.root.join("src");
    std::fs::write(&binary, b"binary").unwrap();
    std::fs::create_dir(&src).unwrap();
    std::fs::write(src.join("main.rs"), b"fn main() {}").unwrap();
    (folders, binary, src)
}

#[test]
fn ac2_a_binary_older_than_a_source_is_stale() {
    let (_folders, binary, src) = binary_and_source();
    age(&binary, Duration::from_secs(60));
    assert_eq!(stale(&binary, &src), Some(src.join("main.rs")));
}

#[test]
fn ac2_a_binary_newer_than_its_sources_is_not_stale() {
    let (_folders, binary, src) = binary_and_source();
    age(&src.join("main.rs"), Duration::from_secs(60));
    assert_eq!(stale(&binary, &src), None);
}

#[test]
fn ac2_a_missing_source_folder_makes_nothing_stale() {
    let (folders, binary, _) = binary_and_source();
    assert_eq!(stale(&binary, &folders.root.join("nowhere")), None);
}

fn stale(binary: &Path, source: &Path) -> Option<PathBuf> {
    folders::stale_source(binary, &[source.to_path_buf()])
}

/// Whether this machine runs `tmux`; the tests through tmux return early otherwise.
fn has_tmux() -> bool {
    std::process::Command::new("tmux")
        .arg("-V")
        .output()
        .is_ok()
}

#[test]
fn ac2_through_tmux_the_process_gets_the_harness_environment() {
    // S077: the program tmux runs in its pane gets the variables of D072; tmux adds its own.
    if !has_tmux() {
        return;
    }
    let term = Term::iterm2().size(1000, 60).through_tmux();
    let folders = folders_with_repo();
    let env = folders::environment(&folders, &term);
    let args = ["-c", "/usr/bin/env; echo END-OF-ENV; exec cat"].map(String::from);
    let mut probe = Mend::launch(
        Path::new("/bin/sh"),
        folders,
        &term,
        args.to_vec(),
        env.clone(),
    );
    probe.wait_for_text("END-OF-ENV");
    let text = probe.screen().text();
    let got: BTreeMap<String, String> = text
        .lines()
        .take_while(|line| *line != "END-OF-ENV")
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    for name in [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "TMPDIR",
        "TZ",
        "PATH",
    ] {
        assert_eq!(got.get(name), env.get(name), "{name} in\n{text}");
    }
    assert_eq!(got["HOME"], probe.home().to_str().unwrap());
    assert_eq!(got["TZ"], "UTC");
    // Inside tmux, the terminal is tmux's.
    assert!(got.contains_key("TMUX"), "{text}");
}

#[test]
fn ac2_ending_a_tmux_whose_server_was_not_looked_up_still_waits_for_its_end() {
    // A start that times out before its first screen never looks the server up; the end of the
    // run must still leave no server behind.
    if !has_tmux() {
        return;
    }
    let folders = Folders::create();
    let tmux = Tmux::new("tmux", &folders.root);
    let socket = tmux.socket().to_path_buf();
    let conf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmux/readme.conf");
    let started = std::process::Command::new("tmux")
        .arg("-S")
        .arg(&socket)
        .arg("-f")
        .arg(&conf)
        .args(["new-session", "-d", "exec cat"])
        .status()
        .unwrap();
    assert!(started.success());
    let pid = std::process::Command::new("tmux")
        .arg("-S")
        .arg(&socket)
        .args(["display-message", "-p", "#{pid}"])
        .output()
        .unwrap();
    let pid: u32 = String::from_utf8_lossy(&pid.stdout).trim().parse().unwrap();
    tmux.end(Mend::TIMEOUT);
    assert!(!tmux::alive(pid), "the server {pid} outlives the run");
}

/// The screen an emulator of `columns` x 2 shows once it has read `bytes`.
fn screen_after(columns: usize, bytes: &[u8]) -> Screen {
    let mut emulator = Emulator::new(
        EmulatorConfig::default(),
        &TermSize::new(columns, 2),
        VoidListener,
    );
    let mut parser: Processor = Processor::new();
    parser.advance(&mut emulator, bytes);
    grid::snapshot(&emulator)
}

#[test]
fn ac5_the_underline_colour_of_a_cell_is_read_from_sgr_58() {
    // `a` underlined in 24-bit red, `b` underlined in the text colour, `c` plain.
    let screen = screen_after(4, b"\x1b[4;58:2::255:0:0ma\x1b[59mb\x1b[0mc");
    assert_eq!(screen.underline_color(0, 0), Some(Color::Rgb(255, 0, 0)));
    assert!(screen.cell(1, 0).unwrap().attrs.underline);
    assert_eq!(screen.underline_color(1, 0), None);
    assert_eq!(screen.underline_color(2, 0), None);
}

#[test]
fn ac5_the_underline_colour_outside_the_screen_is_none() {
    let screen = screen_after(4, b"\x1b[4;58:2::255:0:0mabcd");
    assert_eq!(screen.underline_color(3, 0), Some(Color::Rgb(255, 0, 0)));
    assert_eq!(screen.underline_color(4, 0), None);
    assert_eq!(screen.underline_color(0, 2), None);
    assert_eq!(screen.underline_color(u16::MAX, u16::MAX), None);
}

#[test]
fn ac5_a_screen_built_by_hand_has_no_underline_colour() {
    let screen = Screen::new(
        1,
        1,
        vec![Cell {
            ch: 'a',
            fg: Color::Default,
            bg: Color::Default,
            attrs: Attrs {
                underline: true,
                ..Attrs::default()
            },
            wide_continuation: false,
        }],
        screen_after(1, b"").cursor(),
        screen_after(1, b"").modes(),
    );
    assert_eq!(screen.underline_color(0, 0), None);
}

/// A scratch folder holding a `mend` file in each of `with` (paths relative to it), and the
/// test executable's path `exe` below it.
fn target_with_binaries(with: &[&str], exe: &str) -> (Folders, PathBuf) {
    let folders = Folders::create();
    for dir in with {
        let dir = folders.root.join(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mend"), b"binary").unwrap();
    }
    let exe = folders.root.join(exe);
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"test").unwrap();
    // Cargo marks the root of every build folder with this file, whatever its name (Q286).
    let target = folders.root.join(
        exe.strip_prefix(&folders.root)
            .unwrap()
            .iter()
            .next()
            .unwrap(),
    );
    std::fs::write(
        target.join("CACHEDIR.TAG"),
        b"Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .unwrap();
    (folders, exe)
}

#[test]
fn ac1_the_binary_is_found_above_the_deps_folder() {
    let (folders, exe) = target_with_binaries(&["target/debug"], "target/debug/deps/e2e-1a2b");
    assert_eq!(
        folders::locate_binary(&exe),
        folders.root.join("target/debug/mend")
    );
}

#[test]
fn ac1_the_binary_is_found_above_the_build_script_out_folder() {
    let (folders, exe) = target_with_binaries(
        &["target/debug"],
        "target/debug/build/mend-e2e-0f0f/3c4d5e/out/e2e-1a2b",
    );
    assert_eq!(
        folders::locate_binary(&exe),
        folders.root.join("target/debug/mend")
    );
}

#[test]
fn ac1_the_first_folder_holding_a_binary_wins() {
    let (folders, exe) = target_with_binaries(
        &["target/debug", "target/debug/build/mend-e2e-0f0f/3c4d5e"],
        "target/debug/build/mend-e2e-0f0f/3c4d5e/out/e2e-1a2b",
    );
    assert_eq!(
        folders::locate_binary(&exe),
        folders
            .root
            .join("target/debug/build/mend-e2e-0f0f/3c4d5e/mend")
    );
}

#[test]
fn ac1_a_binary_beside_the_executable_is_found() {
    let (folders, exe) = target_with_binaries(&["target/debug/deps"], "target/debug/deps/e2e-1a2b");
    assert_eq!(
        folders::locate_binary(&exe),
        folders.root.join("target/debug/deps/mend")
    );
}

/// The text of a panic of `locate_binary`.
fn locate_failure(exe: &Path) -> String {
    let failure = std::panic::catch_unwind(|| folders::locate_binary(exe)).unwrap_err();
    failure
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| failure.downcast_ref::<&str>().map(|s| (*s).to_string()))
        .unwrap_or_default()
}

#[test]
fn ac1_a_binary_above_the_build_folder_is_not_taken() {
    // Q286: the search stops at Cargo's build folder, the one holding CACHEDIR.TAG.
    let (folders, exe) = target_with_binaries(&["."], "target/debug/deps/e2e-1a2b");
    assert!(folders.root.join("mend").is_file());
    let message = locate_failure(&exe);
    assert!(
        message.contains("is missing: build it with `cargo build -p mend`"),
        "{message}"
    );
}

#[test]
fn ac1_a_build_folder_of_another_name_is_searched_too() {
    // CARGO_TARGET_DIR may name the build folder anything; CACHEDIR.TAG marks it.
    let (folders, exe) = target_with_binaries(&["builds/debug"], "builds/debug/deps/e2e-1a2b");
    assert_eq!(
        folders::locate_binary(&exe),
        folders.root.join("builds/debug/mend")
    );
}

#[test]
fn ac1_without_a_build_folder_the_binary_counts_as_missing() {
    let (folders, exe) = target_with_binaries(&["target/debug"], "target/debug/deps/e2e-1a2b");
    std::fs::remove_file(folders.root.join("target/CACHEDIR.TAG")).unwrap();
    let message = locate_failure(&exe);
    assert!(
        message.contains("is missing: build it with `cargo build -p mend`"),
        "{message}"
    );
}

#[test]
fn ac1_without_a_binary_it_fails_with_the_message_of_today() {
    let (_folders, exe) = target_with_binaries(&[], "target/debug/deps/e2e-1a2b");
    let failure = std::panic::catch_unwind(|| folders::locate_binary(&exe)).unwrap_err();
    let message = failure
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| failure.downcast_ref::<&str>().map(|s| (*s).to_string()))
        .unwrap_or_default();
    assert!(
        message.contains("is missing: build it with `cargo build -p mend`"),
        "{message}"
    );
}

#[test]
fn ac2_the_iterm2_profiles_set_lc_terminal_besides_term_program() {
    for term in [Term::iterm2(), Term::iterm2_light()] {
        let folders = Folders::create();
        let env = folders::environment(&folders, &term);
        assert_eq!(env.get("LC_TERMINAL").map(String::as_str), Some("iTerm2"));
        assert_eq!(
            env.get("TERM_PROGRAM").map(String::as_str),
            Some("iTerm.app")
        );
    }
}

#[test]
fn ac2_the_other_profiles_do_not_claim_iterm2_through_a_new_variable() {
    for term in [
        Term::apple_terminal(),
        Term::tmux(),
        Term::kitty(),
        Term::basic16(),
        Term::mono(),
    ] {
        assert_eq!(term.var("LC_TERMINAL"), None, "{}", term.name());
    }
}

/// The `key_symbols` a run of `term` with the test's `config` ends up with, `None` when the run
/// has no configuration file.
fn key_symbols_of(term: &Term, config: Option<&str>) -> Option<mend_core::config::KeySymbols> {
    let text = folders::run_config(term, config)?;
    let parsed = mend_core::config::parse_config(Path::new("config.toml"), Some(&text));
    Some(parsed.unwrap_or_else(|e| panic!("{e}\n{text}")).key_symbols)
}

#[test]
fn ac3_the_profiles_that_are_not_mac_terminals_pin_plain_keys() {
    use mend_core::config::KeySymbols::Plain;
    for term in [Term::tmux(), Term::kitty(), Term::basic16(), Term::mono()] {
        assert_eq!(key_symbols_of(&term, None), Some(Plain), "{}", term.name());
    }
}

#[test]
fn ac3_a_profile_made_from_them_pins_plain_keys_too() {
    use mend_core::config::KeySymbols::Plain;
    for term in [
        Term::mono().size(80, 24),
        Term::kitty().through_tmux(),
        Term::tmux().with_var("COLORFGBG", "0;15"),
    ] {
        assert_eq!(key_symbols_of(&term, None), Some(Plain), "{}", term.name());
    }
}

#[test]
fn ac3_the_mac_profiles_write_no_key_symbols() {
    for term in [
        Term::iterm2(),
        Term::iterm2_light(),
        Term::apple_terminal(),
        Term::ssh_linux(),
        Term::iterm2().through_tmux(),
    ] {
        assert_eq!(folders::run_config(&term, None), None, "{}", term.name());
        let config = "tab_width = 3\n";
        assert_eq!(
            folders::run_config(&term, Some(config)).as_deref(),
            Some(config),
            "{}",
            term.name()
        );
    }
}

#[test]
fn ac3_the_tests_own_configuration_is_kept() {
    use mend_core::config::parse_config;
    let config = "tab_width = 3\n\n[keys.meld]\n\"ctrl+s\" = \"none\"\n";
    let text = folders::run_config(&Term::mono(), Some(config)).unwrap();
    let parsed = parse_config(Path::new("config.toml"), Some(&text)).unwrap();
    let own = parse_config(Path::new("config.toml"), Some(config)).unwrap();
    assert_eq!(parsed.key_symbols, mend_core::config::KeySymbols::Plain);
    assert_eq!(parsed.tab_width, 3);
    // By section, keys and action: the pinned first line moves every line down by one (Q285).
    let overrides = |config: &mend_core::config::Config| {
        config
            .key_overrides
            .iter()
            .map(|o| (o.section, o.keys.clone(), o.action.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(overrides(&parsed), overrides(&own));
    assert!(!own.key_overrides.is_empty());
}

#[test]
fn ac3_a_key_symbols_of_the_test_wins() {
    use mend_core::config::KeySymbols::{Auto, Mac, Plain};
    for (value, expected) in [("mac", Mac), ("auto", Auto), ("plain", Plain)] {
        let config = format!("key_symbols = \"{value}\"\n");
        assert_eq!(
            key_symbols_of(&Term::mono(), Some(&config)),
            Some(expected),
            "{value}"
        );
    }
    let in_front = "tab_width = 3\nkey_symbols = \"mac\"\n[keys.meld]\n\"ctrl+s\" = \"none\"\n";
    assert_eq!(key_symbols_of(&Term::kitty(), Some(in_front)), Some(Mac));
}

#[test]
fn ac3_a_configuration_broken_on_purpose_is_kept_as_written() {
    // Unpinned, so the error mend reports names the line the test wrote.
    for broken in ["tab_width = \n", "tab_width = \"wide\"\n", "[keys.meld\n"] {
        assert_eq!(
            folders::run_config(&Term::mono(), Some(broken)).as_deref(),
            Some(broken),
            "{broken}"
        );
    }
}
