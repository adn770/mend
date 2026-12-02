//! S054 tests of mend's clipboard module (D049, D063): the register, the system clipboard
//! through a fake, the OSC 52 sequence and its size limit. The terminal is a fake that records
//! what is written to it.
//!
//! The expected base64 texts were produced with the system's `base64` tool, from the bytes
//! stated beside each: `printf 'hi' | base64` is `aGk=`.

use std::cell::RefCell;
use std::rc::Rc;

use edtui::clipboard::ClipboardTrait;
use std::path::Path;

use mend_core::config::{ClipboardMode, Config};

use crate::cli::{Parsed, load_configuration, parse};

use super::{Clipboard, OSC52_LIMIT, SystemClipboard, TerminalOutput, osc52_sequence};

/// What the fake system clipboard holds and was given.
#[derive(Default)]
pub(crate) struct System {
    /// Whether there is a system clipboard at all.
    pub(crate) available: bool,
    pub(crate) text: String,
    /// Every text it was given, in order.
    pub(crate) sets: Vec<String>,
}

/// A system clipboard the test holds on to, shared with the clipboard under test.
#[derive(Clone)]
pub(crate) struct FakeSystem(pub(crate) Rc<RefCell<System>>);

impl FakeSystem {
    /// A fake that is available and holds nothing, or one that is not available.
    pub(crate) fn new(available: bool) -> FakeSystem {
        FakeSystem(Rc::new(RefCell::new(System {
            available,
            ..System::default()
        })))
    }
}

impl SystemClipboard for FakeSystem {
    fn get_text(&mut self) -> Option<String> {
        let system = self.0.borrow();
        system.available.then(|| system.text.clone())
    }

    fn set_text(&mut self, text: &str) {
        let mut system = self.0.borrow_mut();
        if system.available {
            system.text = text.to_string();
            system.sets.push(text.to_string());
        }
    }
}

/// A terminal that records every byte written to it.
#[derive(Clone, Default)]
pub(crate) struct FakeTerminal(pub(crate) Rc<RefCell<Vec<u8>>>);

impl TerminalOutput for FakeTerminal {
    fn write(&mut self, bytes: &[u8]) {
        self.0.borrow_mut().extend_from_slice(bytes);
    }
}

/// The OSC 52 sequence around an already encoded `base64`: `ESC ] 52 ; c ; <base64> BEL`.
pub(crate) fn sequence(base64: &str) -> Vec<u8> {
    format!("\x1b]52;c;{base64}\x07").into_bytes()
}

fn clipboard(available: bool) -> (Clipboard, FakeSystem, FakeTerminal) {
    let system = FakeSystem::new(available);
    let terminal = FakeTerminal::default();
    let clipboard = Clipboard::new(Box::new(system.clone()), Box::new(terminal.clone()));
    (clipboard, system, terminal)
}

// ---- AC2: the register holds every copy ----

#[test]
fn ac2_copy_stores_the_text_in_the_register_with_a_system_clipboard() {
    let (mut clipboard, _system, _terminal) = clipboard(true);
    clipboard.set_text("copied".to_string());
    assert_eq!(clipboard.register(), "copied");
}

#[test]
fn ac2_copy_stores_the_text_in_the_register_without_a_system_clipboard() {
    let (mut clipboard, _system, _terminal) = clipboard(false);
    clipboard.set_text("copied".to_string());
    assert_eq!(clipboard.register(), "copied");
}

#[test]
fn ac2_copy_stores_a_text_too_large_for_osc_52_in_the_register() {
    let (mut clipboard, _system, _terminal) = clipboard(false);
    let text = "a".repeat(OSC52_LIMIT + 1);
    clipboard.set_text(text.clone());
    assert_eq!(clipboard.register(), text);
}

#[test]
fn ac2_a_second_copy_replaces_the_register() {
    let (mut clipboard, _system, _terminal) = clipboard(false);
    clipboard.set_text("first".to_string());
    clipboard.set_text("second".to_string());
    assert_eq!(clipboard.register(), "second");
}

#[test]
fn ac1_clones_of_the_clipboard_share_one_register() {
    let (clipboard, _system, _terminal) = clipboard(false);
    let mut left = clipboard.clone();
    let mut right = clipboard.clone();
    left.set_text("from the left".to_string());
    assert_eq!(right.get_text(), "from the left");
    assert_eq!(clipboard.register(), "from the left");
}

// ---- AC3: the system clipboard ----

#[test]
fn ac3_copy_sends_the_text_to_the_system_clipboard() {
    let (mut clipboard, system, _terminal) = clipboard(true);
    clipboard.set_text("copied".to_string());
    assert_eq!(system.0.borrow().sets, vec!["copied".to_string()]);
}

#[test]
fn ac3_copy_without_a_system_clipboard_does_not_fail() {
    let (mut clipboard, system, terminal) = clipboard(false);
    clipboard.set_text("copied".to_string());
    assert!(system.0.borrow().sets.is_empty());
    // The rest of the copy still happens.
    assert_eq!(clipboard.register(), "copied");
    assert_eq!(*terminal.0.borrow(), sequence("Y29waWVk"));
}

// ---- AC4, AC10: OSC 52 up to 100,000 bytes ----

#[test]
fn ac4_copy_writes_the_osc_52_sequence_to_the_terminal() {
    let (mut clipboard, _system, terminal) = clipboard(true);
    // printf 'hi' | base64
    clipboard.set_text("hi".to_string());
    assert_eq!(*terminal.0.borrow(), sequence("aGk="));
}

#[test]
fn ac10_a_text_of_exactly_100_000_bytes_is_written() {
    let (mut clipboard, _system, terminal) = clipboard(true);
    clipboard.set_text("a".repeat(100_000));
    // 100,000 bytes are 33,334 groups of three (the last one padded): 133,336 base64 characters.
    let written = terminal.0.borrow();
    assert!(written.starts_with(b"\x1b]52;c;YWFh"));
    assert!(written.ends_with(b"\x07"));
    assert_eq!(written.len(), "\x1b]52;c;".len() + 133_336 + 1);
}

#[test]
fn ac10_a_text_of_100_001_bytes_writes_nothing() {
    let (mut clipboard, system, terminal) = clipboard(true);
    let text = "a".repeat(100_001);
    clipboard.set_text(text.clone());
    assert!(terminal.0.borrow().is_empty());
    // The register and the system clipboard still hold it (AC2, AC3).
    assert_eq!(clipboard.register(), text);
    assert_eq!(system.0.borrow().text, text);
}

#[test]
fn ac10_the_limit_counts_bytes_not_characters() {
    // 'é' is two bytes: 50,000 of them are 100,000 bytes, 50,001 are 100,002.
    let (mut clipboard, _system, terminal) = clipboard(true);
    clipboard.set_text("é".repeat(50_000));
    assert!(!terminal.0.borrow().is_empty());
    terminal.0.borrow_mut().clear();
    clipboard.set_text("é".repeat(50_001));
    assert!(terminal.0.borrow().is_empty());
}

#[test]
fn ac4_a_large_copy_reaches_the_system_clipboard_but_not_the_terminal() {
    let (mut clipboard, system, terminal) = clipboard(true);
    let text = "line of text\n".repeat(20_000);
    assert!(text.len() > 200_000);
    clipboard.set_text(text.clone());
    assert!(terminal.0.borrow().is_empty());
    assert_eq!(system.0.borrow().text, text);
    assert_eq!(clipboard.register(), text);
}

// ---- AC5, AC11: the sequence ----

#[test]
fn ac11_the_sequence_is_esc_osc_52_c_base64_bel() {
    // printf 'hi' | base64 -> aGk=
    assert_eq!(osc52_sequence("hi"), b"\x1b]52;c;aGk=\x07".to_vec());
}

#[test]
fn ac11_the_sequence_names_the_clipboard_c_and_ends_with_bel() {
    let bytes = osc52_sequence("anything at all");
    assert!(bytes.starts_with(b"\x1b]52;c;"));
    assert_eq!(bytes.last(), Some(&0x07));
    // No ST (ESC \) terminator.
    assert!(!bytes.ends_with(b"\x1b\\"));
}

#[test]
fn ac5_multi_line_text_is_base64_encoded() {
    // printf 'line1\nline2\n' | base64 -> bGluZTEKbGluZTIK
    assert_eq!(
        osc52_sequence("line1\nline2\n"),
        sequence("bGluZTEKbGluZTIK")
    );
}

#[test]
fn ac5_non_ascii_text_is_base64_encoded_as_utf8() {
    // printf 'h\xc3\xa9llo\nw\xc3\xb6rld \xe2\x9c\x93' | base64
    assert_eq!(
        osc52_sequence("h\u{e9}llo\nw\u{f6}rld \u{2713}"),
        sequence("aMOpbGxvCnfDtnJsZCDinJM=")
    );
}

#[test]
fn ac5_padding_follows_the_text_length() {
    // printf 'a' | base64 -> YQ==; 'ab' -> YWI=; 'abc' -> YWJj
    assert_eq!(osc52_sequence("a"), sequence("YQ=="));
    assert_eq!(osc52_sequence("ab"), sequence("YWI="));
    assert_eq!(osc52_sequence("abc"), sequence("YWJj"));
}

// ---- AC6: paste reads the system clipboard, else the register ----

#[test]
fn ac6_paste_reads_the_system_clipboard_when_there_is_one() {
    let (mut clipboard, system, _terminal) = clipboard(true);
    clipboard.set_text("register".to_string());
    system.0.borrow_mut().text = "from elsewhere".to_string();
    assert_eq!(clipboard.get_text(), "from elsewhere");
}

#[test]
fn ac6_paste_reads_the_register_when_there_is_no_system_clipboard() {
    let (mut clipboard, _system, _terminal) = clipboard(false);
    clipboard.set_text("register".to_string());
    assert_eq!(clipboard.get_text(), "register");
}

#[test]
fn ac6_paste_never_reads_through_the_terminal() {
    let (mut clipboard, _system, terminal) = clipboard(false);
    clipboard.set_text("a".to_string());
    terminal.0.borrow_mut().clear();
    let _ = clipboard.get_text();
    // OSC 52 has a query form (`?`); nothing is written to ask the terminal.
    assert!(terminal.0.borrow().is_empty());
}

// ---- S070: the clipboard mode (D073) ----

/// A clipboard of `mode` whose system clipboard factory counts its calls; the fake system
/// clipboard holds `x`.
fn moded(mode: ClipboardMode) -> (Clipboard, FakeSystem, FakeTerminal, Rc<RefCell<u32>>) {
    let system = FakeSystem::new(true);
    system.0.borrow_mut().text = "x".to_string();
    let terminal = FakeTerminal::default();
    let opened = Rc::new(RefCell::new(0));
    let (made, counter) = (system.clone(), opened.clone());
    let clipboard = Clipboard::for_mode(
        mode,
        move || {
            *counter.borrow_mut() += 1;
            Box::new(made)
        },
        Box::new(terminal.clone()),
    );
    (clipboard, system, terminal, opened)
}

#[test]
fn ac3_auto_copies_to_the_system_clipboard_and_the_terminal() {
    let (mut clipboard, system, terminal, opened) = moded(ClipboardMode::Auto);
    clipboard.set_text("abc".to_string());
    assert_eq!(*opened.borrow(), 1);
    assert_eq!(clipboard.register(), "abc");
    assert_eq!(system.0.borrow().sets, vec!["abc".to_string()]);
    // printf 'abc' | base64 -> YWJj
    assert_eq!(*terminal.0.borrow(), sequence("YWJj"));
}

#[test]
fn ac3_auto_pastes_from_the_system_clipboard() {
    let (mut clipboard, _system, _terminal, _opened) = moded(ClipboardMode::Auto);
    assert_eq!(clipboard.get_text(), "x");
}

#[test]
fn ac4_terminal_opens_no_system_clipboard() {
    let (mut clipboard, _system, _terminal, opened) = moded(ClipboardMode::Terminal);
    clipboard.set_text("abc".to_string());
    let _ = clipboard.get_text();
    assert_eq!(*opened.borrow(), 0);
}

#[test]
fn ac4_terminal_copy_stores_the_register_and_sends_osc_52() {
    let (mut clipboard, system, terminal, _opened) = moded(ClipboardMode::Terminal);
    clipboard.set_text("abc".to_string());
    assert_eq!(clipboard.register(), "abc");
    assert_eq!(*terminal.0.borrow(), sequence("YWJj"));
    assert!(
        system.0.borrow().sets.is_empty(),
        "system clipboard written"
    );
    assert_eq!(system.0.borrow().text, "x");
}

#[test]
fn ac4_terminal_copy_sends_up_to_100_000_bytes_and_nothing_above() {
    let (mut clipboard, _system, terminal, _opened) = moded(ClipboardMode::Terminal);
    clipboard.set_text("a".repeat(OSC52_LIMIT));
    assert_eq!(terminal.0.borrow().len(), "\x1b]52;c;".len() + 133_336 + 1);
    terminal.0.borrow_mut().clear();
    let text = "a".repeat(OSC52_LIMIT + 1);
    clipboard.set_text(text.clone());
    assert!(terminal.0.borrow().is_empty());
    assert_eq!(clipboard.register(), text);
}

#[test]
fn ac5_terminal_paste_inside_mend_reads_the_register_not_the_system_clipboard() {
    let (mut clipboard, system, terminal, _opened) = moded(ClipboardMode::Terminal);
    assert_eq!(clipboard.get_text(), "");
    clipboard.set_text("abc".to_string());
    terminal.0.borrow_mut().clear();
    assert_eq!(clipboard.get_text(), "abc");
    // Never asks the terminal, never touches the system clipboard.
    assert!(terminal.0.borrow().is_empty());
    assert_eq!(system.0.borrow().text, "x");
}

// ---- S070: the clipboard built from the configuration (D073) ----

/// A clipboard built from `config` through `for_config`, with the counting factory of `moded`.
fn configured(config: &Config) -> (Clipboard, FakeSystem, FakeTerminal, Rc<RefCell<u32>>) {
    let system = FakeSystem::new(true);
    system.0.borrow_mut().text = "x".to_string();
    let terminal = FakeTerminal::default();
    let opened = Rc::new(RefCell::new(0));
    let (made, counter) = (system.clone(), opened.clone());
    let clipboard = Clipboard::for_config(
        config,
        move || {
            *counter.borrow_mut() += 1;
            Box::new(made)
        },
        Box::new(terminal.clone()),
    );
    (clipboard, system, terminal, opened)
}

/// The configuration of a run started with `args`, from an absent configuration file.
fn loaded(args: &[&str]) -> Config {
    let options = match parse(args.iter().copied()) {
        Ok(Parsed::Run(options)) => options,
        other => panic!("{args:?} should parse to a run, got {other:?}"),
    };
    load_configuration(&options, Path::new("/nonexistent/mend/config.toml")).unwrap()
}

#[test]
fn ac3_config_auto_opens_the_system_clipboard() {
    let config = Config {
        clipboard: ClipboardMode::Auto,
        ..Config::default()
    };
    let (mut clipboard, system, _terminal, opened) = configured(&config);
    clipboard.set_text("abc".to_string());
    assert_eq!(*opened.borrow(), 1);
    assert_eq!(system.0.borrow().sets, vec!["abc".to_string()]);
}

#[test]
fn ac4_config_terminal_never_opens_the_system_clipboard() {
    let config = Config {
        clipboard: ClipboardMode::Terminal,
        ..Config::default()
    };
    let (mut clipboard, system, terminal, opened) = configured(&config);
    clipboard.set_text("abc".to_string());
    let _ = clipboard.get_text();
    assert_eq!(*opened.borrow(), 0);
    assert_eq!(clipboard.register(), "abc");
    assert_eq!(*terminal.0.borrow(), sequence("YWJj"));
    assert!(system.0.borrow().sets.is_empty());
}

#[test]
fn ac2_the_clipboard_option_reaches_the_clipboard() {
    let config = loaded(&["--clipboard", "terminal"]);
    let (mut clipboard, system, terminal, opened) = configured(&config);
    clipboard.set_text("abc".to_string());
    assert_eq!(*opened.borrow(), 0);
    assert_eq!(clipboard.register(), "abc");
    assert_eq!(*terminal.0.borrow(), sequence("YWJj"));
    assert!(system.0.borrow().sets.is_empty());
}

#[test]
fn ac2_without_the_option_the_default_mode_opens_the_system_clipboard() {
    let (mut clipboard, _system, _terminal, opened) = configured(&loaded(&[]));
    clipboard.set_text("abc".to_string());
    assert_eq!(*opened.borrow(), 1);
}
